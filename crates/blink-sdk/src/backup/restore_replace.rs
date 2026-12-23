use super::blob_io::{
    append_staged_blob_slice, finalize_and_verify_staged_blobs, sniff_backup_magic,
    BackupBlobSlice,
};
use super::{storage_key_for_stored, MAX_V1_FILE_BYTES};
use crate::PlatformAdapters;
use blink_core::{
    current_wall_ms, AppRestoreMode, AppRestoreReport, BlinkError, BlinkResult, HlcTimestamp,
    TotpEntry,
};
use blink_crypto::backup::{open_backup, BACKUP_MAGIC as BACKUP_V1_MAGIC};
use blink_crypto::backup_v2::{BackupRecordTag, BackupV2Reader, BACKUP_V2_MAGIC};
use blink_crypto::{DeviceIdentity, StoredIdentitySecret};
use blink_store::{BackupBlobMeta, BackupCoreTables, BackupMessageBatch, BlinkStore};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Offline atomic full-identity restore (`ReplaceIdentity`).
///
/// Must be called **after** `BlinkClient::shutdown()` and **before** `BlinkClient::start()`.
/// Any verification error, missing identity, or `adapters.save_identity_secret()` failure
/// leaves the existing `data_dir` and Keychain/KeyStore completely intact.
pub fn restore_app_backup_replace_identity(
    data_dir: &Path,
    archive_path: &Path,
    passphrase: &str,
    adapters: Arc<dyn PlatformAdapters>,
) -> BlinkResult<AppRestoreReport> {
    let magic = sniff_backup_magic(archive_path)?;
    let is_v1 = &magic == BACKUP_V1_MAGIC;
    if !is_v1 && &magic != BACKUP_V2_MAGIC {
        return Err(BlinkError::InvalidArgument(
            "invalid backup file: unrecognized magic header".into(),
        ));
    }

    let op_id = uuid::Uuid::now_v7();
    let staging_dir = data_dir.join(format!(".restore_staging_{op_id}"));
    let backup_dir = data_dir.join(format!(".pre_restore_bak_{op_id}"));

    let staged_result = if is_v1 {
        stage_v1_replace(data_dir, &staging_dir, archive_path, passphrase)
    } else {
        stage_v2_replace(data_dir, &staging_dir, archive_path, passphrase)
    };

    let (identity_raw, report) = match staged_result {
        Ok(v) => v,
        Err(e) => {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(e);
        }
    };

    // Atomic directory swap with rollback if saving the restored identity fails.
    if let Err(e) = swap_staged_into_data_dir(data_dir, &staging_dir, &backup_dir, &identity_raw, adapters)
    {
        let _ = fs::remove_dir_all(&staging_dir);
        let _ = fs::remove_dir_all(&backup_dir);
        return Err(e);
    }

    let _ = fs::remove_dir_all(&staging_dir);
    let _ = fs::remove_dir_all(&backup_dir);
    Ok(report)
}

fn stage_v2_replace(
    data_dir: &Path,
    staging_dir: &Path,
    archive_path: &Path,
    passphrase: &str,
) -> BlinkResult<(Vec<u8>, AppRestoreReport)> {
    let file = File::open(archive_path)
        .map_err(|e| BlinkError::Storage(format!("open backup archive failed: {e}")))?;
    let mut reader = BackupV2Reader::open(file, passphrase)?;

    if !reader.manifest().includes_identity {
        return Err(BlinkError::InvalidArgument(
            "backup does not include device identity; cannot perform ReplaceIdentity restore"
                .into(),
        ));
    }

    let staged_blobs_dir = staging_dir.join("blobs");
    fs::create_dir_all(&staged_blobs_dir)
        .map_err(|e| BlinkError::Storage(format!("create staging blobs dir failed: {e}")))?;

    let mut identity_opt: Option<StoredIdentitySecret> = None;
    let mut core_opt: Option<BackupCoreTables> = None;
    let mut message_batches: Vec<BackupMessageBatch> = Vec::new();
    let mut blob_metas: Vec<BackupBlobMeta> = Vec::new();
    let mut staged_blobs = HashMap::new();

    while let Some((tag, payload)) = reader.read_next_record()? {
        match tag {
            BackupRecordTag::Identity => {
                let id: StoredIdentitySecret = serde_json::from_slice(&payload)
                    .map_err(|e| BlinkError::Crypto(format!("invalid identity record: {e}")))?;
                identity_opt = Some(id);
            }
            BackupRecordTag::CoreTables => {
                let core: BackupCoreTables = serde_json::from_slice(&payload)
                    .map_err(|e| BlinkError::Crypto(format!("invalid core tables: {e}")))?;
                core_opt = Some(core);
            }
            BackupRecordTag::MessageBatch => {
                let batch: BackupMessageBatch = serde_json::from_slice(&payload)
                    .map_err(|e| BlinkError::Crypto(format!("invalid message batch: {e}")))?;
                message_batches.push(batch);
            }
            BackupRecordTag::BlobMetaBatch => {
                let metas: Vec<BackupBlobMeta> = serde_json::from_slice(&payload)
                    .map_err(|e| BlinkError::Crypto(format!("invalid blob meta: {e}")))?;
                blob_metas.extend(metas);
            }
            BackupRecordTag::BlobFileSlice => {
                let slice: BackupBlobSlice = serde_json::from_slice(&payload)
                    .map_err(|e| BlinkError::Crypto(format!("invalid blob slice: {e}")))?;
                append_staged_blob_slice(&staged_blobs_dir, &mut staged_blobs, &slice)?;
            }
            BackupRecordTag::EndOfStream => break,
        }
    }

    let identity = identity_opt.ok_or_else(|| {
        BlinkError::InvalidArgument(
            "backup stream missing device identity; cannot perform ReplaceIdentity restore".into(),
        )
    })?;
    let identity_raw = serde_json::to_vec(&identity)
        .map_err(|e| BlinkError::Crypto(format!("serialize restored identity failed: {e}")))?;

    let verified_tmp = finalize_and_verify_staged_blobs(staged_blobs)?;
    let final_blobs_dir = data_dir.join("blobs");
    let mut blob_imports = Vec::with_capacity(blob_metas.len());
    let mut blobs_restored = 0u32;

    for meta in blob_metas {
        let final_path = if let Some(tmp_path) = verified_tmp.get(&meta.blake3_hash) {
            let hex_name = hex::encode(meta.blake3_hash);
            let staged_final = staged_blobs_dir.join(&hex_name);
            fs::rename(tmp_path, &staged_final)
                .map_err(|e| BlinkError::Storage(format!("finalize staged blob failed: {e}")))?;
            blobs_restored = blobs_restored.saturating_add(1);
            Some(final_blobs_dir.join(hex_name).to_string_lossy().to_string())
        } else {
            None
        };
        blob_imports.push((meta, final_path));
    }

    let storage_key = storage_key_for_stored(&identity);
    let staging_db_path = staging_dir.join("blinkim.db");
    let store = BlinkStore::open_with_key(&staging_db_path, storage_key)?;
    let core = core_opt.unwrap_or_default();
    let counts = store.import_backup_core_tables(&core, AppRestoreMode::ReplaceIdentity)?;
    let mut messages_imported = 0u64;
    for batch in &message_batches {
        messages_imported +=
            store.import_backup_message_batch(batch, AppRestoreMode::ReplaceIdentity)?;
    }
    let _ = store.import_backup_blob_meta(&blob_imports, AppRestoreMode::ReplaceIdentity)?;
    store.checkpoint_wal_truncate()?;
    drop(store);

    Ok((
        identity_raw,
        AppRestoreReport {
            mode: AppRestoreMode::ReplaceIdentity,
            identity_replaced: true,
            devices_imported: counts.devices_imported as u32,
            conversations_imported: counts.conversations_imported as u32,
            messages_imported: messages_imported as u32,
            totp_imported: counts.totp_entries_imported as u32,
            totp_skipped_duplicates: 0,
            clipboard_imported: counts.clipboard_items_imported as u32,
            blobs_restored,
            restart_required: true,
        },
    ))
}

fn stage_v1_replace(
    _data_dir: &Path,
    staging_dir: &Path,
    archive_path: &Path,
    passphrase: &str,
) -> BlinkResult<(Vec<u8>, AppRestoreReport)> {
    let mut file = File::open(archive_path)
        .map_err(|e| BlinkError::Storage(format!("open backup archive failed: {e}")))?;
    let meta = file
        .metadata()
        .map_err(|e| BlinkError::Storage(format!("stat backup archive failed: {e}")))?;
    if meta.len() > MAX_V1_FILE_BYTES {
        return Err(BlinkError::InvalidArgument(
            "backup v1 archive exceeds maximum size".into(),
        ));
    }
    let mut raw = Vec::with_capacity(meta.len() as usize);
    file.read_to_end(&mut raw)
        .map_err(|e| BlinkError::Storage(format!("read backup archive failed: {e}")))?;
    let v1 = open_backup(&raw, passphrase)?;
    let identity = v1.identity.ok_or_else(|| {
        BlinkError::InvalidArgument(
            "backup v1 does not include device identity; cannot perform ReplaceIdentity restore"
                .into(),
        )
    })?;
    let identity_raw = serde_json::to_vec(&identity)
        .map_err(|e| BlinkError::Crypto(format!("serialize restored identity failed: {e}")))?;
    let dev_id = DeviceIdentity::from_stored(&identity).device_id();

    fs::create_dir_all(staging_dir.join("blobs"))
        .map_err(|e| BlinkError::Storage(format!("create staging blobs dir failed: {e}")))?;
    let store = BlinkStore::open_with_key(
        staging_dir.join("blinkim.db"),
        storage_key_for_stored(&identity),
    )?;
    let now_hlc = HlcTimestamp::new(current_wall_ms(), 0);
    let mut core = BackupCoreTables::default();
    for payload in v1.totp_entries {
        core.totp_entries.push(TotpEntry {
            id: *uuid::Uuid::now_v7().as_bytes(),
            payload,
            updated_at: now_hlc,
            updated_by: dev_id,
            deleted: false,
        });
    }
    let counts = store.import_backup_core_tables(&core, AppRestoreMode::ReplaceIdentity)?;
    store.checkpoint_wal_truncate()?;
    drop(store);

    Ok((
        identity_raw,
        AppRestoreReport {
            mode: AppRestoreMode::ReplaceIdentity,
            identity_replaced: true,
            devices_imported: 0,
            conversations_imported: 0,
            messages_imported: 0,
            totp_imported: counts.totp_entries_imported as u32,
            totp_skipped_duplicates: 0,
            clipboard_imported: 0,
            blobs_restored: 0,
            restart_required: true,
        },
    ))
}

fn swap_staged_into_data_dir(
    data_dir: &Path,
    staging_dir: &Path,
    backup_dir: &Path,
    identity_raw: &[u8],
    adapters: Arc<dyn PlatformAdapters>,
) -> BlinkResult<()> {
    fs::create_dir_all(data_dir)
        .map_err(|e| BlinkError::Storage(format!("create data dir failed: {e}")))?;
    fs::create_dir_all(backup_dir)
        .map_err(|e| BlinkError::Storage(format!("create backup dir failed: {e}")))?;

    let items = ["blinkim.db", "blinkim.db-wal", "blinkim.db-shm", "blobs"];
    let mut moved_old: Vec<&str> = Vec::new();
    for name in items {
        let src = data_dir.join(name);
        if src.exists() {
            let dst = backup_dir.join(name);
            fs::rename(&src, &dst).map_err(|e| {
                // Roll back previously moved items before returning.
                for prev in moved_old.iter().rev() {
                    let _ = fs::rename(backup_dir.join(prev), data_dir.join(prev));
                }
                BlinkError::Storage(format!("backup existing {name} failed: {e}"))
            })?;
            moved_old.push(name);
        }
    }

    let prev_identity = adapters.load_identity_secret();
    if let Err(e) = adapters.save_identity_secret(identity_raw) {
        for prev in moved_old.iter().rev() {
            let _ = fs::rename(backup_dir.join(prev), data_dir.join(prev));
        }
        return Err(e);
    }

    let mut moved_new: Vec<&str> = Vec::new();
    for name in ["blinkim.db", "blobs"] {
        let src: PathBuf = staging_dir.join(name);
        if src.exists() {
            let dst = data_dir.join(name);
            if let Err(e) = fs::rename(&src, &dst) {
                for n in moved_new.iter().rev() {
                    let _ = fs::remove_dir_all(data_dir.join(n));
                    let _ = fs::remove_file(data_dir.join(n));
                }
                for prev in moved_old.iter().rev() {
                    let _ = fs::rename(backup_dir.join(prev), data_dir.join(prev));
                }
                if let Some(prev_id) = prev_identity.as_deref() {
                    let _ = adapters.save_identity_secret(prev_id);
                }
                return Err(BlinkError::Storage(format!(
                    "install restored {name} failed: {e}"
                )));
            }
            moved_new.push(name);
        }
    }
    Ok(())
}
