//! Application-level encrypted backup export, inspection, merge restore,
//! and offline atomic `ReplaceIdentity` restore.

mod blob_io;
mod restore_replace;
#[cfg(test)]
mod tests;

pub(crate) use blob_io::cleanup_stale_restore_staging;
pub use restore_replace::restore_app_backup_replace_identity;

use crate::BlinkClient;
use blob_io::{
    append_staged_blob_slice, finalize_and_verify_staged_blobs, sniff_backup_magic,
    stream_blob_file, BackupBlobSlice,
};
use blink_core::{
    current_wall_ms, AppBackupScope, AppBackupSummary, AppRestoreMode, AppRestoreReport,
    BlinkError, BlinkEvent, BlinkResult, PlatformOs, TotpEntry,
};
use blink_crypto::backup::{
    open_backup, BACKUP_MAGIC as BACKUP_V1_MAGIC, DEFAULT_PBKDF2_ITERATIONS,
};
use blink_crypto::backup_v2::{
    inspect_backup_reader, AppBackupManifest, BackupRecordTag, BackupV2Reader, BackupV2Writer,
    BACKUP_V2_MAGIC,
};
use blink_crypto::totp::{totp_secret_fingerprint, validate_totp_params};
use blink_crypto::{GroupEpochKey, GroupKeyProvider, StoredIdentitySecret};
use blink_store::{BackupBlobMeta, BackupCoreTables, BackupMessageBatch};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

const BACKUP_MESSAGE_BATCH_SIZE: u32 = 500;
const BACKUP_BLOB_META_BATCH_SIZE: usize = 500;
const MAX_V1_FILE_BYTES: u64 = 64 * 1024 * 1024;

pub(crate) fn storage_key_for_stored(stored: &StoredIdentitySecret) -> [u8; 32] {
    blake3::derive_key("blinkim-local-storage-v1", &stored.ed25519_secret)
}

/// Inspect a `.blinkbackup` v1 (`BLINKBK1`) or v2 (`BLINKBK2`) file without modifying local state.
pub fn inspect_app_backup_file(
    input_path: &Path,
    passphrase: &str,
) -> BlinkResult<AppBackupSummary> {
    let mut file = File::open(input_path)
        .map_err(|e| BlinkError::Storage(format!("open backup file failed: {e}")))?;
    inspect_backup_reader(&mut file, passphrase)
}

impl BlinkClient {
    /// Export a full encrypted `.blinkbackup` v2 archive to `output_path` atomically.
    pub fn export_app_backup_to_file(
        &self,
        output_path: &Path,
        passphrase: &str,
        scope: &AppBackupScope,
    ) -> BlinkResult<AppBackupSummary> {
        self.export_app_backup_to_file_with_iterations(
            output_path,
            passphrase,
            scope,
            DEFAULT_PBKDF2_ITERATIONS,
        )
    }

    pub(crate) fn export_app_backup_to_file_with_iterations(
        &self,
        output_path: &Path,
        passphrase: &str,
        scope: &AppBackupScope,
        kdf_iters: u32,
    ) -> BlinkResult<AppBackupSummary> {
        let _guard = self.backup_op_lock.lock();
        if let Some(parent) = output_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| BlinkError::Storage(format!("create backup dir failed: {e}")))?;
            }
        }
        let tmp_path = PathBuf::from(format!("{}.blinktmp", output_path.to_string_lossy()));
        let res = self.write_backup_to_tmp(&tmp_path, passphrase, scope, kdf_iters);
        match res {
            Ok(summary) => {
                if let Err(e) = fs::rename(&tmp_path, output_path) {
                    let _ = fs::remove_file(&tmp_path);
                    return Err(BlinkError::Storage(format!(
                        "finalize backup file rename failed: {e}"
                    )));
                }
                Ok(summary)
            }
            Err(e) => {
                let _ = fs::remove_file(&tmp_path);
                Err(e)
            }
        }
    }

    fn write_backup_to_tmp(
        &self,
        tmp_path: &Path,
        passphrase: &str,
        scope: &AppBackupScope,
        kdf_iters: u32,
    ) -> BlinkResult<AppBackupSummary> {
        let file = File::create(tmp_path)
            .map_err(|e| BlinkError::Storage(format!("create temp backup file failed: {e}")))?;
        let mut writer =
            BackupV2Writer::with_options(file, passphrase, kdf_iters, blink_crypto::DEFAULT_CHUNK_SIZE)?;

        if scope.include_identity {
            let secret = self.identity.export_secret();
            let raw = serde_json::to_vec(&secret)
                .map_err(|e| BlinkError::Crypto(format!("serialize identity failed: {e}")))?;
            writer.write_record(BackupRecordTag::Identity, &raw)?;
        }

        let mut core = self.store.export_backup_core_tables()?;
        if !scope.include_clipboard {
            core.clipboard_items.clear();
        }
        let device_count = core.devices.len() as u32;
        let conversation_count = core.conversations.len() as u32;
        let totp_count = core.totp_entries.len() as u32;
        let clipboard_count = core.clipboard_items.len() as u32;
        let core_json = serde_json::to_vec(&core)
            .map_err(|e| BlinkError::Storage(format!("serialize core tables failed: {e}")))?;
        writer.write_record(BackupRecordTag::CoreTables, &core_json)?;

        let mut cursor = 0i64;
        let mut message_count = 0u32;
        loop {
            let (batch, next) = self
                .store
                .export_backup_messages_page(cursor, BACKUP_MESSAGE_BATCH_SIZE)?;
            if !batch.messages.is_empty() {
                message_count = message_count.saturating_add(batch.messages.len() as u32);
                let json = serde_json::to_vec(&batch)
                    .map_err(|e| BlinkError::Storage(format!("serialize messages failed: {e}")))?;
                writer.write_record(BackupRecordTag::MessageBatch, &json)?;
            }
            match next {
                Some(c) => cursor = c,
                None => break,
            }
        }

        let mut exported_blobs = self.store.export_backup_blobs()?;
        let mut blobs_to_stream: Vec<(PathBuf, [u8; 32])> = Vec::new();
        for entry in &mut exported_blobs {
            if scope.include_blobs && entry.meta.is_managed {
                if let Some(local) = entry.local_path.as_deref() {
                    let p = Path::new(local);
                    if p.is_file() {
                        entry.meta.included_in_backup = true;
                        blobs_to_stream.push((p.to_path_buf(), entry.meta.blake3_hash));
                    }
                }
            }
        }
        let meta_list: Vec<BackupBlobMeta> = exported_blobs.into_iter().map(|e| e.meta).collect();
        for chunk in meta_list.chunks(BACKUP_BLOB_META_BATCH_SIZE) {
            let json = serde_json::to_vec(chunk)
                .map_err(|e| BlinkError::Storage(format!("serialize blob meta failed: {e}")))?;
            writer.write_record(BackupRecordTag::BlobMetaBatch, &json)?;
        }

        let mut blob_count = 0u32;
        let mut blob_total_bytes = 0u64;
        for (path, hash) in blobs_to_stream {
            let bytes = stream_blob_file(&path, hash, |slice| {
                let json = serde_json::to_vec(slice)
                    .map_err(|e| BlinkError::Storage(format!("serialize blob slice failed: {e}")))?;
                writer.write_record(BackupRecordTag::BlobFileSlice, &json)
            })?;
            blob_count = blob_count.saturating_add(1);
            blob_total_bytes = blob_total_bytes.saturating_add(bytes);
        }

        let manifest = AppBackupManifest {
            version: 2,
            exported_at_ms: current_wall_ms(),
            source_device_id: Some(self.self_device_id()),
            source_nickname: Some(self.device_name()),
            source_os: Some(PlatformOs::current()),
            includes_identity: scope.include_identity,
            includes_blobs: scope.include_blobs,
            device_count,
            conversation_count,
            message_count,
            totp_count,
            clipboard_count,
            blob_count,
            blob_total_bytes,
            chunk_size: 0,
            total_chunks: 0,
            payload_blake3: [0u8; 32],
        };

        let (file, summary) = writer.finish(manifest)?;
        file.sync_all()
            .map_err(|e| BlinkError::Storage(format!("fsync backup file failed: {e}")))?;
        Ok(summary)
    }

    /// Inspect a `.blinkbackup` archive using the client helper.
    pub fn inspect_app_backup(
        &self,
        input_path: &Path,
        passphrase: &str,
    ) -> BlinkResult<AppBackupSummary> {
        inspect_app_backup_file(input_path, passphrase)
    }

    /// Merge a `.blinkbackup` v1 or v2 archive into the active store while preserving
    /// the current device identity.
    pub fn merge_app_backup_file(
        &self,
        input_path: &Path,
        passphrase: &str,
    ) -> BlinkResult<AppRestoreReport> {
        let _guard = self.backup_op_lock.lock();
        let magic = sniff_backup_magic(input_path)?;

        if &magic == BACKUP_V1_MAGIC {
            return self.merge_v1_backup_file(input_path, passphrase);
        }
        if &magic != BACKUP_V2_MAGIC {
            return Err(BlinkError::InvalidArgument(
                "invalid backup file: unrecognized magic header".into(),
            ));
        }

        let file = File::open(input_path)
            .map_err(|e| BlinkError::Storage(format!("open backup archive failed: {e}")))?;
        let mut reader = BackupV2Reader::open(file, passphrase)?;

        let mut core_opt: Option<BackupCoreTables> = None;
        let mut message_batches: Vec<BackupMessageBatch> = Vec::new();
        let mut blob_metas: Vec<BackupBlobMeta> = Vec::new();
        let temp_blob_dir = if self.config.data_dir == ":memory:" {
            std::env::temp_dir().join(format!("blink_merge_{}", uuid::Uuid::now_v7()))
        } else {
            PathBuf::from(&self.config.data_dir)
                .join("blobs")
                .join(format!(".merge_{}", uuid::Uuid::now_v7()))
        };
        let mut staged_blobs = HashMap::new();

        while let Some((tag, payload)) = reader.read_next_record()? {
            match tag {
                BackupRecordTag::Identity => {
                    // Never import a foreign device identity in MergeIntoCurrent mode.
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
                    if let Err(e) = append_staged_blob_slice(&temp_blob_dir, &mut staged_blobs, &slice)
                    {
                        let _ = fs::remove_dir_all(&temp_blob_dir);
                        return Err(e);
                    }
                }
                BackupRecordTag::EndOfStream => break,
            }
        }

        let verified_tmp = match finalize_and_verify_staged_blobs(staged_blobs) {
            Ok(m) => m,
            Err(e) => {
                let _ = fs::remove_dir_all(&temp_blob_dir);
                return Err(e);
            }
        };

        let mut core = core_opt.unwrap_or_default();
        let (dedup_totps, totp_skipped_duplicates) = self.dedup_totp_for_merge(core.totp_entries);
        core.totp_entries = dedup_totps;

        let counts = self
            .store
            .import_backup_core_tables(&core, AppRestoreMode::MergeIntoCurrent)?;
        let mut messages_imported = 0u64;
        for batch in &message_batches {
            messages_imported += self
                .store
                .import_backup_message_batch(batch, AppRestoreMode::MergeIntoCurrent)?;
        }

        let final_blobs_dir = if self.config.data_dir == ":memory:" {
            temp_blob_dir.clone()
        } else {
            PathBuf::from(&self.config.data_dir).join("blobs")
        };
        let mut blob_imports = Vec::with_capacity(blob_metas.len());
        let mut blobs_restored = 0u32;
        for meta in blob_metas {
            let restored_path = if let Some(tmp_file) = verified_tmp.get(&meta.blake3_hash) {
                let dst = final_blobs_dir.join(hex::encode(meta.blake3_hash));
                if !dst.exists() && self.config.data_dir != ":memory:" {
                    let _ = fs::create_dir_all(&final_blobs_dir);
                    if fs::rename(tmp_file, &dst).is_ok() {
                        blobs_restored = blobs_restored.saturating_add(1);
                    }
                } else if dst.exists() {
                    let _ = fs::remove_file(tmp_file);
                }
                if dst.exists() {
                    Some(dst.to_string_lossy().to_string())
                } else {
                    None
                }
            } else {
                None
            };
            blob_imports.push((meta, restored_path));
        }
        if self.config.data_dir != ":memory:" {
            let _ = fs::remove_dir_all(&temp_blob_dir);
        }
        let _ = self
            .store
            .import_backup_blob_meta(&blob_imports, AppRestoreMode::MergeIntoCurrent)?;

        self.store.rebuild_fts_index()?;
        self.refresh_caches_after_merge()?;

        if counts.totp_entries_imported > 0 {
            let _ = self.events_tx.send(BlinkEvent::TotpVaultUpdated);
        }

        let report = AppRestoreReport {
            mode: AppRestoreMode::MergeIntoCurrent,
            identity_replaced: false,
            devices_imported: counts.devices_imported as u32,
            conversations_imported: counts.conversations_imported as u32,
            messages_imported: messages_imported as u32,
            totp_imported: counts.totp_entries_imported as u32,
            totp_skipped_duplicates,
            clipboard_imported: counts.clipboard_items_imported as u32,
            blobs_restored,
            restart_required: false,
        };
        let _ = self.events_tx.send(BlinkEvent::AppBackupRestored {
            report: report.clone(),
        });
        Ok(report)
    }

    fn merge_v1_backup_file(
        &self,
        input_path: &Path,
        passphrase: &str,
    ) -> BlinkResult<AppRestoreReport> {
        let mut file = File::open(input_path)
            .map_err(|e| BlinkError::Storage(format!("open backup file failed: {e}")))?;
        let meta = file
            .metadata()
            .map_err(|e| BlinkError::Storage(format!("stat backup file failed: {e}")))?;
        if meta.len() > MAX_V1_FILE_BYTES {
            return Err(BlinkError::InvalidArgument(
                "backup v1 archive exceeds maximum size".into(),
            ));
        }
        let mut raw = Vec::with_capacity(meta.len() as usize);
        file.read_to_end(&mut raw)
            .map_err(|e| BlinkError::Storage(format!("read backup file failed: {e}")))?;
        let v1 = open_backup(&raw, passphrase)?;
        let report = self.import_totp_payloads_pub(v1.totp_entries, v1.identity.is_some())?;
        let report = AppRestoreReport {
            mode: AppRestoreMode::MergeIntoCurrent,
            identity_replaced: false,
            devices_imported: 0,
            conversations_imported: 0,
            messages_imported: 0,
            totp_imported: report.imported,
            totp_skipped_duplicates: report.skipped_duplicates,
            clipboard_imported: 0,
            blobs_restored: 0,
            restart_required: false,
        };
        let _ = self.events_tx.send(BlinkEvent::AppBackupRestored {
            report: report.clone(),
        });
        Ok(report)
    }

    fn dedup_totp_for_merge(&self, incoming: Vec<TotpEntry>) -> (Vec<TotpEntry>, u32) {
        let mut existing_fps: HashSet<[u8; 32]> = self
            .totp_cache
            .read()
            .values()
            .filter(|e| !e.deleted)
            .map(|e| {
                totp_secret_fingerprint(
                    &e.payload.secret,
                    e.payload.algorithm,
                    e.payload.digits,
                    e.payload.period,
                )
            })
            .collect();
        let mut keep = Vec::with_capacity(incoming.len());
        let mut skipped = 0u32;
        for entry in incoming {
            if entry.deleted {
                keep.push(entry);
                continue;
            }
            if validate_totp_params(&entry.payload.secret, entry.payload.digits, entry.payload.period)
                .is_err()
            {
                skipped = skipped.saturating_add(1);
                continue;
            }
            let fp = totp_secret_fingerprint(
                &entry.payload.secret,
                entry.payload.algorithm,
                entry.payload.digits,
                entry.payload.period,
            );
            if !existing_fps.insert(fp) {
                skipped = skipped.saturating_add(1);
                continue;
            }
            keep.push(entry);
        }
        (keep, skipped)
    }

    fn refresh_caches_after_merge(&self) -> BlinkResult<()> {
        for (conv_id, epoch, key) in self.store.load_group_keys()? {
            self.group_keys.install_epoch_key(GroupEpochKey {
                conv_id,
                epoch,
                key,
            });
        }
        let totp_map: HashMap<[u8; 16], TotpEntry> = self
            .store
            .list_totp_entries(true)?
            .into_iter()
            .map(|e| (e.id, e))
            .collect();
        *self.totp_cache.write() = totp_map;
        Ok(())
    }
}
