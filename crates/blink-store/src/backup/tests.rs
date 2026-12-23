use crate::BlinkStore;
use blink_core::{
    AppRestoreMode, BlobRecord, ClipboardContentType, ClipboardItemRecord, ConversationId,
    ConversationSummary, ConversationType, DeliveryState, DeviceId, DeviceInfo, HlcTimestamp,
    MemberRole, MessageBody, MessageId, MessageView, MsgType, PlatformOs, SelfClusterRosterEntry,
    TotpAlgorithm, TotpEntry, TotpEntryPayload, TrustLevel,
};
use std::collections::BTreeMap;

fn make_device(seed: u8, name: &str, trust: TrustLevel, is_self: bool) -> DeviceInfo {
    DeviceInfo {
        device_id: DeviceId([seed; 32]),
        nickname: name.into(),
        ed25519_pub: [seed.wrapping_add(1); 32],
        x25519_pub: [seed.wrapping_add(2); 32],
        trust_level: trust,
        is_self,
        os: PlatformOs::MacOs,
        last_ip: Some("192.168.1.10".into()),
        port: 49312,
        last_seen_at: 1_700_000_000_000,
        online: false,
    }
}

fn make_totp(id_seed: u8, issuer: &str, hlc: u64, by: DeviceId) -> TotpEntry {
    TotpEntry {
        id: [id_seed; 16],
        payload: TotpEntryPayload {
            issuer: issuer.into(),
            account: "alice@example.com".into(),
            secret: vec![0x11, 0x22, 0x33, 0x44, 0x55],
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

/// T4: Export from store encrypted with Key A, import into fresh store encrypted with Key B
/// (`ReplaceIdentity`), verify all encrypted columns re-seal cleanly, FTS5 indexes both
/// ASCII and CJK messages, and transient outbox queues remain empty.
#[test]
fn t4_export_and_reseal_replace_identity_with_fts_rebuild() {
    let key_a = [0xAA; 32];
    let key_b = [0xBB; 32];
    let src = BlinkStore::open_in_memory_with_key(key_a).unwrap();

    let self_dev = make_device(1, "MacBook", TrustLevel::SelfCluster, true);
    let peer_dev = make_device(2, "iPhone", TrustLevel::Verified, false);
    src.upsert_device(&self_dev).unwrap();
    src.upsert_device(&peer_dev).unwrap();
    src.set_local_name(self_dev.device_id, "My Mac", true)
        .unwrap();

    let conv_id = ConversationId([0x10; 32]);
    let conv = ConversationSummary {
        conv_id,
        conv_type: ConversationType::Group,
        title: "Family Group".into(),
        current_epoch: 3,
        pinned: true,
        muted: false,
        unread_count: 1,
        last_msg_hlc: HlcTimestamp(200),
        last_preview: None,
        updated_at: 200,
    };
    src.upsert_conversation(&conv).unwrap();
    src.add_conversation_member(conv_id, self_dev.device_id, MemberRole::Owner, 1)
        .unwrap();
    src.add_conversation_member(conv_id, peer_dev.device_id, MemberRole::Member, 1)
        .unwrap();
    src.save_group_key(conv_id, 3, &[0x33; 32]).unwrap();
    src.queue_group_key_sync(conv_id, 3, &[peer_dev.device_id])
        .unwrap();

    let msg1 = MessageView {
        msg_id: MessageId([1; 16]),
        conv_id,
        sender_id: self_dev.device_id,
        hlc_ts: HlcTimestamp(100),
        epoch: 3,
        msg_type: MsgType::Text,
        reply_to_id: None,
        body: MessageBody::Text {
            text: "Hello BlinkIM backup encryption".into(),
            mentions: vec![],
        },
        state: DeliveryState::Sent,
        edited_at: None,
        deleted_at: None,
        reactions: BTreeMap::new(),
    };
    let msg2 = MessageView {
        msg_id: MessageId([2; 16]),
        conv_id,
        sender_id: peer_dev.device_id,
        hlc_ts: HlcTimestamp(200),
        epoch: 3,
        msg_type: MsgType::Text,
        reply_to_id: Some(msg1.msg_id),
        body: MessageBody::Text {
            text: "全量加密备份恢复测试".into(),
            mentions: vec![],
        },
        state: DeliveryState::Delivered,
        edited_at: None,
        deleted_at: None,
        reactions: BTreeMap::new(),
    };
    // Outgoing message inserts a transient pending_deliveries row.
    src.insert_outgoing(&msg1).unwrap();
    src.insert_message(&msg2, true).unwrap();
    src.add_reaction(msg1.msg_id, peer_dev.device_id, "👍")
        .unwrap();

    let clip = ClipboardItemRecord {
        item_id: [9; 16],
        blake3_hash: [8; 32],
        source_device: self_dev.device_id,
        content_type: ClipboardContentType::Text,
        preview_text: "secret clipboard snippet".into(),
        blob_hash: None,
        created_at: 500,
    };
    src.insert_clipboard_item(&clip).unwrap();

    let totp = make_totp(7, "GitHub", 300, self_dev.device_id);
    src.upsert_totp_entry(&totp).unwrap();

    let roster = SelfClusterRosterEntry {
        device_id: peer_dev.device_id,
        nickname: "iPhone".into(),
        ed25519_pub: peer_dev.ed25519_pub,
        x25519_pub: peer_dev.x25519_pub,
        os: PlatformOs::Ios,
        last_ip: None,
        port: 49312,
        updated_hlc: HlcTimestamp(400),
        revoked: false,
        actor_device_id: self_dev.device_id,
    };
    src.upsert_self_cluster_roster_entry(&roster).unwrap();

    let blob = BlobRecord {
        blake3_hash: [0x55; 32],
        file_name: "photo.png".into(),
        size_bytes: 1234,
        mime_type: "image/png".into(),
        local_path: Some("/tmp/photo.png".into()),
        received_chunks: 1,
        total_chunks: 1,
    };
    src.upsert_blob_with_managed(&blob, true).unwrap();

    // Export from Key-A store (paginated with limit=1 to exercise keyset cursor).
    let core = src.export_backup_core_tables().unwrap();
    let (page1, cursor1) = src.export_backup_messages_page(0, 1).unwrap();
    assert_eq!(page1.messages.len(), 1);
    assert!(cursor1.is_some());
    let (page2, cursor2) = src.export_backup_messages_page(cursor1.unwrap(), 1).unwrap();
    assert_eq!(page2.messages.len(), 1);
    assert!(cursor2.is_some());
    let (page3, cursor3) = src.export_backup_messages_page(cursor2.unwrap(), 1).unwrap();
    assert!(page3.messages.is_empty());
    assert!(cursor3.is_none());
    let exported_blobs = src.export_backup_blobs().unwrap();
    assert_eq!(exported_blobs.len(), 1);

    // Import into fresh Key-B store.
    let dst = BlinkStore::open_in_memory_with_key(key_b).unwrap();
    let counts = dst
        .import_backup_core_tables(&core, AppRestoreMode::ReplaceIdentity)
        .unwrap();
    assert_eq!(counts.devices_imported, 2);
    assert_eq!(counts.conversations_imported, 1);
    assert_eq!(counts.group_keys_imported, 1);
    assert_eq!(counts.totp_entries_imported, 1);
    assert_eq!(counts.clipboard_items_imported, 1);

    assert_eq!(
        dst.import_backup_message_batch(&page1, AppRestoreMode::ReplaceIdentity)
            .unwrap(),
        1
    );
    assert_eq!(
        dst.import_backup_message_batch(&page2, AppRestoreMode::ReplaceIdentity)
            .unwrap(),
        1
    );
    let blob_imports: Vec<_> = exported_blobs
        .into_iter()
        .map(|b| (b.meta, Some("/restored/photo.png".to_string())))
        .collect();
    assert_eq!(
        dst.import_backup_blob_meta(&blob_imports, AppRestoreMode::ReplaceIdentity)
            .unwrap(),
        1
    );
    dst.rebuild_fts_index().unwrap();
    dst.checkpoint_wal_truncate().unwrap();

    // Verify all re-sealed records decrypt cleanly under Key B.
    assert_eq!(
        dst.device_name_override(self_dev.device_id).unwrap(),
        Some("My Mac".into())
    );
    assert_eq!(dst.load_group_keys().unwrap(), vec![(conv_id, 3, [0x33; 32])]);
    assert_eq!(dst.list_totp_entries(false).unwrap().len(), 1);
    assert_eq!(
        dst.list_clipboard_items(10).unwrap()[0].preview_text,
        "secret clipboard snippet"
    );
    assert_eq!(dst.list_self_cluster_roster().unwrap().len(), 1);

    let restored_msgs = dst.list_messages(conv_id, None, 10).unwrap();
    assert_eq!(restored_msgs.len(), 2);
    assert_eq!(
        restored_msgs[0].reactions.get("👍"),
        Some(&vec![peer_dev.device_id])
    );
    assert_eq!(
        dst.get_conversation(conv_id)
            .unwrap()
            .unwrap()
            .last_preview
            .as_deref(),
        Some("全量加密备份恢复测试")
    );

    // Verify FTS5 rebuilt for both ASCII and CJK queries.
    let ascii_hits = dst.search_messages("encryption", 10).unwrap();
    assert_eq!(ascii_hits.len(), 1);
    let cjk_hits = dst.search_messages("备份恢复", 10).unwrap();
    assert_eq!(cjk_hits.len(), 1);

    // Verify transient outbox tables were NOT copied.
    assert!(dst.pending_group_keys_for(peer_dev.device_id).unwrap().is_empty());
    assert!(dst.pending_for(peer_dev.device_id, 0, 100).unwrap().is_empty());
}

/// T4b: `MergeIntoCurrent` deduplicates TOTP by `(updated_hlc, updated_by)` LWW,
/// never silently elevates `trust_level` or `is_self`, and never merges a foreign
/// `self_cluster_roster`.
#[test]
fn t4b_merge_into_current_security_and_lww_dedup() {
    let src = BlinkStore::open_in_memory_with_key([0x11; 32]).unwrap();
    let dst = BlinkStore::open_in_memory_with_key([0x22; 32]).unwrap();

    let dst_self = make_device(10, "CurrentSelf", TrustLevel::SelfCluster, true);
    let shared_peer_local = make_device(20, "PeerLocal", TrustLevel::Unverified, false);
    dst.upsert_device(&dst_self).unwrap();
    dst.upsert_device(&shared_peer_local).unwrap();

    // Foreign backup has its own self device, tries to mark shared_peer as Verified,
    // adds a brand-new Verified device, and carries its own self_cluster_roster.
    let foreign_self = make_device(30, "ForeignSelf", TrustLevel::SelfCluster, true);
    let shared_peer_backup = make_device(20, "PeerBackup", TrustLevel::Verified, false);
    let foreign_trusted = make_device(40, "ForeignTrusted", TrustLevel::Verified, false);
    src.upsert_device(&foreign_self).unwrap();
    src.upsert_device(&shared_peer_backup).unwrap();
    src.upsert_device(&foreign_trusted).unwrap();

    src.upsert_self_cluster_roster_entry(&SelfClusterRosterEntry {
        device_id: foreign_self.device_id,
        nickname: "ForeignSelf".into(),
        ed25519_pub: foreign_self.ed25519_pub,
        x25519_pub: foreign_self.x25519_pub,
        os: PlatformOs::MacOs,
        last_ip: None,
        port: 49312,
        updated_hlc: HlcTimestamp(999),
        revoked: false,
        actor_device_id: foreign_self.device_id,
    })
    .unwrap();

    // TOTP entry 1: local is newer (hlc 500 > backup 300) -> local must win.
    dst.upsert_totp_entry(&make_totp(1, "LocalNewer", 500, dst_self.device_id))
        .unwrap();
    src.upsert_totp_entry(&make_totp(1, "BackupOlder", 300, foreign_self.device_id))
        .unwrap();

    // TOTP entry 2: backup is newer (hlc 700 > local 400) -> backup must win.
    dst.upsert_totp_entry(&make_totp(2, "LocalOlder", 400, dst_self.device_id))
        .unwrap();
    src.upsert_totp_entry(&make_totp(2, "BackupNewer", 700, foreign_self.device_id))
        .unwrap();

    // TOTP entry 3: only in backup -> must be imported.
    src.upsert_totp_entry(&make_totp(3, "BackupOnly", 100, foreign_self.device_id))
        .unwrap();

    let core = src.export_backup_core_tables().unwrap();
    let counts = dst
        .import_backup_core_tables(&core, AppRestoreMode::MergeIntoCurrent)
        .unwrap();

    // Only 2 of the 3 TOTP entries applied (entry 2 updated + entry 3 inserted).
    assert_eq!(counts.totp_entries_imported, 2);
    assert_eq!(
        dst.get_totp_entry([1; 16]).unwrap().unwrap().payload.issuer,
        "LocalNewer"
    );
    assert_eq!(
        dst.get_totp_entry([2; 16]).unwrap().unwrap().payload.issuer,
        "BackupNewer"
    );
    assert_eq!(
        dst.get_totp_entry([3; 16]).unwrap().unwrap().payload.issuer,
        "BackupOnly"
    );

    // No silent trust elevation or is_self hijacking.
    let peer_after = dst.get_device(shared_peer_local.device_id).unwrap().unwrap();
    assert_eq!(peer_after.trust_level, TrustLevel::Unverified);
    assert!(!peer_after.is_self);

    let foreign_self_after = dst.get_device(foreign_self.device_id).unwrap().unwrap();
    assert_eq!(foreign_self_after.trust_level, TrustLevel::Unverified);
    assert!(!foreign_self_after.is_self);

    let foreign_trusted_after = dst.get_device(foreign_trusted.device_id).unwrap().unwrap();
    assert_eq!(foreign_trusted_after.trust_level, TrustLevel::Unverified);
    assert!(!foreign_trusted_after.is_self);

    // Foreign self_cluster_roster must NOT be merged.
    assert!(dst.list_self_cluster_roster().unwrap().is_empty());
}
