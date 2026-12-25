use super::{inspect_app_backup_file, restore_app_backup_replace_identity};
use crate::{BlinkClient, BlinkConfig, MemoryAdapters, PlatformAdapters};
use blink_core::{
    AppBackupScope, AppRestoreMode, BlobRecord, BlinkError, BlinkResult, ConversationId,
    ConversationSummary, ConversationType, DeliveryState, DeviceId, DeviceInfo, HlcTimestamp,
    MemberRole, MessageBody, MessageId, MessageView, MsgType, PlatformOs, TotpAlgorithm,
    TotpEntry, TotpEntryPayload, TrustLevel,
};
use blink_crypto::backup_v2::MIN_PBKDF2_ITERATIONS;
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

struct FailSaveAdapters {
    inner: MemoryAdapters,
    fail_save: AtomicBool,
}

impl FailSaveAdapters {
    fn new(fail_save: bool) -> Self {
        Self {
            inner: MemoryAdapters::default(),
            fail_save: AtomicBool::new(fail_save),
        }
    }
}

impl PlatformAdapters for FailSaveAdapters {
    fn load_identity_secret(&self) -> Option<Vec<u8>> {
        self.inner.load_identity_secret()
    }

    fn save_identity_secret(&self, bytes: &[u8]) -> BlinkResult<()> {
        if self.fail_save.load(Ordering::Relaxed) {
            return Err(BlinkError::Storage("simulated keychain failure".into()));
        }
        self.inner.save_identity_secret(bytes)
    }

    fn read_clipboard_text(&self) -> BlinkResult<String> {
        self.inner.read_clipboard_text()
    }

    fn write_clipboard_text(&self, text: &str) -> BlinkResult<()> {
        self.inner.write_clipboard_text(text)
    }
}

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("blink_sdk_bkp_{label}_{}", uuid::Uuid::now_v7()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn test_config(data_dir: &std::path::Path, name: &str) -> BlinkConfig {
    BlinkConfig {
        data_dir: data_dir.to_string_lossy().to_string(),
        device_name: name.into(),
        listen_port: 0,
        auto_download_limit: 0,
        enable_lan_discovery: false,
    }
}

fn make_totp(id_seed: u8, issuer: &str, secret: &[u8], hlc: u64, by: DeviceId) -> TotpEntry {
    TotpEntry {
        id: [id_seed; 16],
        payload: TotpEntryPayload {
            issuer: issuer.into(),
            account: "user@blink.im".into(),
            secret: secret.to_vec(),
            algorithm: TotpAlgorithm::Sha1,
            digits: 6,
            period: 30,
            note: String::new(),
            pinned: false,
            sort_order: 0,
            created_at_ms: 1_700_000_000_000,
        },
        updated_at: HlcTimestamp(hlc),
        updated_by: by,
        deleted: false,
    }
}

/// T5: Full export with managed blob -> offline `ReplaceIdentity` into fresh dir -> restart client.
#[test]
fn t5_end_to_end_export_and_replace_identity_with_blobs() {
    let src_dir = TempDirGuard::new("t5_src");
    let dst_dir = TempDirGuard::new("t5_dst");
    let archive_path = src_dir.0.join("full.blinkbackup");

    let src_adapters = Arc::new(MemoryAdapters::default());
    let src = BlinkClient::start(test_config(&src_dir.0, "SourceMac"), src_adapters).unwrap();
    let orig_id = src.self_device_id();

    let conv_id = ConversationId([0x42; 32]);
    src.store
        .upsert_conversation(&ConversationSummary {
            conv_id,
            conv_type: ConversationType::Group,
            title: "Core Team".into(),
            current_epoch: 2,
            pinned: false,
            muted: false,
            unread_count: 0,
            last_msg_hlc: HlcTimestamp(10),
            last_preview: None,
            updated_at: 10,
        })
        .unwrap();
    src.store
        .add_conversation_member(conv_id, orig_id, MemberRole::Owner, 1)
        .unwrap();
    src.store.save_group_key(conv_id, 2, &[0x77; 32]).unwrap();
    src.store
        .insert_outgoing(&MessageView {
            msg_id: MessageId([0x0A; 16]),
            conv_id,
            sender_id: orig_id,
            hlc_ts: HlcTimestamp(10),
            epoch: 2,
            msg_type: MsgType::Text,
            reply_to_id: None,
            body: MessageBody::Text {
                text: "Backup migration payload".into(),
                mentions: vec![],
            },
            state: DeliveryState::Sent,
            edited_at: None,
            deleted_at: None,
            reactions: BTreeMap::new(),
        })
        .unwrap();
    src.store
        .upsert_totp_entry(&make_totp(1, "GitHub", b"SECRETKEY1234567", 100, orig_id))
        .unwrap();

    // Write a managed blob file.
    let blob_bytes = b"managed-attachment-bytes-for-t5";
    let blob_hash = *blake3::hash(blob_bytes).as_bytes();
    let blob_path = src_dir.0.join("blobs").join(hex::encode(blob_hash));
    fs::write(&blob_path, blob_bytes).unwrap();
    src.store
        .upsert_blob_with_managed(
            &BlobRecord {
                blake3_hash: blob_hash,
                file_name: "note.txt".into(),
                size_bytes: blob_bytes.len() as u64,
                mime_type: "text/plain".into(),
                local_path: Some(blob_path.to_string_lossy().to_string()),
                received_chunks: 1,
                total_chunks: 1,
            },
            true,
        )
        .unwrap();

    let scope = AppBackupScope {
        include_identity: true,
        include_blobs: true,
        include_clipboard: true,
    };
    let summary = src
        .export_app_backup_to_file_with_iterations(&archive_path, "strong-pass-1", &scope, MIN_PBKDF2_ITERATIONS)
        .unwrap();
    assert!(summary.includes_identity);
    assert!(summary.includes_blobs);
    assert_eq!(summary.blob_count, 1);

    let inspected = inspect_app_backup_file(&archive_path, "strong-pass-1").unwrap();
    assert_eq!(inspected.format_version, 2);
    assert_eq!(inspected.totp_count, 1);
    assert_eq!(inspected.message_count, 1);
    src.shutdown();
    drop(src);

    let dst_adapters = Arc::new(MemoryAdapters::default());
    let report = restore_app_backup_replace_identity(
        &dst_dir.0,
        &archive_path,
        "strong-pass-1",
        dst_adapters.clone(),
    )
    .unwrap();
    assert_eq!(report.mode, AppRestoreMode::ReplaceIdentity);
    assert!(report.identity_replaced);
    assert!(report.restart_required);
    assert_eq!(report.blobs_restored, 1);

    let restored = BlinkClient::start(test_config(&dst_dir.0, "NewMac"), dst_adapters).unwrap();
    assert_eq!(restored.self_device_id(), orig_id);
    assert_eq!(restored.store.load_group_keys().unwrap().len(), 1);
    assert_eq!(restored.store.list_totp_entries(false).unwrap().len(), 1);
    assert_eq!(
        restored.store.search_messages("migration", 10).unwrap().len(),
        1
    );
    let restored_blob = restored.store.find_blob(&blob_hash).unwrap().unwrap();
    let restored_bytes = fs::read(restored_blob.local_path.unwrap()).unwrap();
    assert_eq!(restored_bytes, blob_bytes);
    restored.shutdown();
}

/// T6: `MergeIntoCurrent` preserves current identity, deduplicates TOTP, and avoids trust elevation.
#[test]
fn t6_merge_into_current_preserves_identity_and_dedups() {
    let a_dir = TempDirGuard::new("t6_a");
    let b_dir = TempDirGuard::new("t6_b");
    let archive_path = a_dir.0.join("a.blinkbackup");

    let a = BlinkClient::start(test_config(&a_dir.0, "DevA"), Arc::new(MemoryAdapters::default()))
        .unwrap();
    let b = BlinkClient::start(test_config(&b_dir.0, "DevB"), Arc::new(MemoryAdapters::default()))
        .unwrap();
    let a_id = a.self_device_id();
    let b_id = b.self_device_id();

    let shared_peer = DeviceId([0x88; 32]);
    a.store
        .upsert_device(&DeviceInfo {
            device_id: shared_peer,
            nickname: "PeerFromA".into(),
            ed25519_pub: [1; 32],
            x25519_pub: [2; 32],
            trust_level: TrustLevel::Verified,
            is_self: false,
            os: PlatformOs::Ios,
            last_ip: None,
            port: 0,
            last_seen_at: 100,
            online: false,
        })
        .unwrap();
    b.store
        .upsert_device(&DeviceInfo {
            device_id: shared_peer,
            nickname: "PeerLocalB".into(),
            ed25519_pub: [1; 32],
            x25519_pub: [2; 32],
            trust_level: TrustLevel::Unverified,
            is_self: false,
            os: PlatformOs::Ios,
            last_ip: None,
            port: 0,
            last_seen_at: 50,
            online: false,
        })
        .unwrap();

    // Shared TOTP secret (should be skipped as duplicate) + new TOTP secret (should import).
    a.store
        .upsert_totp_entry(&make_totp(1, "Dup", b"SHAREDSECRET1234", 200, a_id))
        .unwrap();
    a.store
        .upsert_totp_entry(&make_totp(2, "NewFromA", b"UNIQUESECRET5678", 200, a_id))
        .unwrap();
    b.store
        .upsert_totp_entry(&make_totp(9, "Dup", b"SHAREDSECRET1234", 100, b_id))
        .unwrap();
    *b.totp_cache.write() = b
        .store
        .list_totp_entries(true)
        .unwrap()
        .into_iter()
        .map(|e| (e.id, e))
        .collect();

    a.export_app_backup_to_file_with_iterations(
        &archive_path,
        "merge-pass-1",
        &AppBackupScope::default(),
        MIN_PBKDF2_ITERATIONS,
    )
    .unwrap();

    let report = b.merge_app_backup_file(&archive_path, "merge-pass-1").unwrap();
    assert_eq!(report.mode, AppRestoreMode::MergeIntoCurrent);
    assert!(!report.identity_replaced);
    assert_eq!(b.self_device_id(), b_id);
    assert_eq!(report.totp_imported, 1);
    assert_eq!(report.totp_skipped_duplicates, 1);

    let peer_after = b.store.get_device(shared_peer).unwrap().unwrap();
    assert_eq!(peer_after.trust_level, TrustLevel::Unverified);
    let a_in_b = b.store.get_device(a_id).unwrap().unwrap();
    assert!(!a_in_b.is_self);
    assert_eq!(a_in_b.trust_level, TrustLevel::Unverified);

    a.shutdown();
    b.shutdown();
}

/// T7: If `adapters.save_identity_secret` fails during `ReplaceIdentity`, existing data rolls back cleanly.
#[test]
fn t7_replace_identity_rolls_back_on_keychain_failure() {
    let src_dir = TempDirGuard::new("t7_src");
    let dst_dir = TempDirGuard::new("t7_dst");
    let archive_path = src_dir.0.join("src.blinkbackup");

    let src = BlinkClient::start(
        test_config(&src_dir.0, "Src"),
        Arc::new(MemoryAdapters::default()),
    )
    .unwrap();
    src.export_app_backup_to_file_with_iterations(
        &archive_path,
        "rollback-pass",
        &AppBackupScope::default(),
        MIN_PBKDF2_ITERATIONS,
    )
    .unwrap();
    src.shutdown();

    let dst_adapters = Arc::new(FailSaveAdapters::new(false));
    let dst = BlinkClient::start(test_config(&dst_dir.0, "Dst"), dst_adapters.clone()).unwrap();
    let original_dst_id = dst.self_device_id();
    dst.shutdown();
    drop(dst);

    dst_adapters.fail_save.store(true, Ordering::Relaxed);
    let err = restore_app_backup_replace_identity(
        &dst_dir.0,
        &archive_path,
        "rollback-pass",
        dst_adapters.clone(),
    );
    assert!(err.is_err());

    // No leftover staging or backup directories.
    let names: Vec<String> = fs::read_dir(&dst_dir.0)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    assert!(!names.iter().any(|n| n.starts_with(".restore_staging_")));
    assert!(!names.iter().any(|n| n.starts_with(".pre_restore_bak_")));

    dst_adapters.fail_save.store(false, Ordering::Relaxed);
    let reopened = BlinkClient::start(test_config(&dst_dir.0, "Dst"), dst_adapters).unwrap();
    assert_eq!(reopened.self_device_id(), original_dst_id);
    reopened.shutdown();
    let _ = Mutex::new(());
}

/// T8: Backup without identity must reject `ReplaceIdentity` without touching `data_dir`.
#[test]
fn t8_replace_identity_rejects_backup_without_identity() {
    let src_dir = TempDirGuard::new("t8_src");
    let dst_dir = TempDirGuard::new("t8_dst");
    let archive_path = src_dir.0.join("no_id.blinkbackup");

    let src = BlinkClient::start(
        test_config(&src_dir.0, "Src"),
        Arc::new(MemoryAdapters::default()),
    )
    .unwrap();
    let scope = AppBackupScope {
        include_identity: false,
        include_blobs: false,
        include_clipboard: true,
    };
    src.export_app_backup_to_file_with_iterations(
        &archive_path,
        "noid-pass-1",
        &scope,
        MIN_PBKDF2_ITERATIONS,
    )
    .unwrap();
    src.shutdown();

    let err = restore_app_backup_replace_identity(
        &dst_dir.0,
        &archive_path,
        "noid-pass-1",
        Arc::new(MemoryAdapters::default()),
    );
    assert!(matches!(err, Err(BlinkError::InvalidArgument(_))));
    assert!(fs::read_dir(&dst_dir.0).unwrap().next().is_none());
}

/// T9: Merging a backup from another device remaps its SelfCluster conversation
/// into the current device's canonical SelfCluster so no duplicate "My Devices" row appears.
#[test]
fn t9_merge_remaps_foreign_self_cluster_without_duplicate() {
    let src_dir = TempDirGuard::new("t9_src");
    let dst_dir = TempDirGuard::new("t9_dst");
    let archive_path = src_dir.0.join("src_self.blinkbackup");

    let src = BlinkClient::start(
        test_config(&src_dir.0, "Src"),
        Arc::new(MemoryAdapters::default()),
    )
    .unwrap();
    src.send_text(src.self_conversation_id(), "from-src-self".into(), None, vec![])
        .unwrap();
    src.export_app_backup_to_file_with_iterations(
        &archive_path,
        "merge-self-pass",
        &AppBackupScope::default(),
        MIN_PBKDF2_ITERATIONS,
    )
    .unwrap();
    src.shutdown();

    let dst = BlinkClient::start(
        test_config(&dst_dir.0, "Dst"),
        Arc::new(MemoryAdapters::default()),
    )
    .unwrap();
    dst.send_text(dst.self_conversation_id(), "from-dst-self".into(), None, vec![])
        .unwrap();
    dst.merge_app_backup_file(&archive_path, "merge-self-pass")
        .unwrap();

    let self_convs: Vec<_> = dst
        .list_conversations()
        .unwrap()
        .into_iter()
        .filter(|c| c.conv_type == ConversationType::SelfCluster)
        .collect();
    assert_eq!(self_convs.len(), 1, "must not duplicate SelfCluster conversation");
    let msgs = dst
        .list_messages(dst.self_conversation_id(), None, 50)
        .unwrap();
    let texts: Vec<&str> = msgs
        .iter()
        .filter_map(|m| match &m.body {
            MessageBody::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"from-src-self"));
    assert!(texts.contains(&"from-dst-self"));
    dst.shutdown();
}
