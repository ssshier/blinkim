use crate::crypto_seal::SEAL_TAG_CHACHA20;
use crate::BlinkStore;
use blink_core::{
    current_wall_ms, BlobRecord, ConversationId, ConversationSummary, ConversationType,
    DeliveryState, DeviceId, DeviceInfo, HlcTimestamp, MemberRole, MessageBody, MessageId,
    MessageView, MsgType, PlatformOs, TotpEntry, TotpEntryPayload, TrustLevel,
    MAX_RETAINED_GROUP_EPOCHS,
};
use rusqlite::{params, Connection};
use std::collections::BTreeMap;

#[test]
    fn file_offer_preserves_cache_but_new_transfer_resets_progress() {
        let store = BlinkStore::open_in_memory().unwrap();
        let mut record = BlobRecord {
            blake3_hash: [8; 32],
            file_name: "report.pdf".into(),
            size_bytes: 600_000,
            mime_type: "application/pdf".into(),
            local_path: Some("first/report.pdf".into()),
            received_chunks: 2,
            total_chunks: 2,
        };
        store.upsert_blob(&record).unwrap();
        record.local_path = None;
        record.received_chunks = 0;
        store.upsert_blob(&record).unwrap();
        let saved = store.find_blob(&record.blake3_hash).unwrap().unwrap();
        assert_eq!(saved.received_chunks, 2);
        assert_eq!(saved.local_path.as_deref(), Some("first/report.pdf"));

        // The local file was removed. A partial replacement must not be
        // offered to the Android document picker as a completed download.
        record.local_path = Some("second/report.pdf".into());
        store.upsert_blob(&record).unwrap();
        let restarted = store.find_blob(&record.blake3_hash).unwrap().unwrap();
        assert_eq!(restarted.local_path, record.local_path);
        assert_eq!(restarted.received_chunks, 0);
        assert_eq!(restarted.total_chunks, 2);
    }

    #[test]
    fn discovery_placeholder_is_filled_once_and_keeps_the_peer_keys() {
        let store = BlinkStore::open_in_memory().unwrap();
        let mut peer = DeviceInfo {
            device_id: DeviceId::from_ed25519_pub(&[7; 32]),
            nickname: "phone".into(),
            ed25519_pub: [0; 32],
            x25519_pub: [0; 32],
            trust_level: TrustLevel::Unverified,
            is_self: false,
            os: PlatformOs::Android,
            last_ip: None,
            port: 12345,
            last_seen_at: 1,
            online: true,
        };
        store.upsert_device(&peer).unwrap();
        peer.ed25519_pub = [7; 32];
        peer.x25519_pub = [8; 32];
        store.upsert_device(&peer).unwrap();
        peer.ed25519_pub = [0; 32];
        peer.x25519_pub = [0; 32];
        store.upsert_device(&peer).unwrap();
        let saved = store.get_device(peer.device_id).unwrap().unwrap();
        assert_eq!(saved.ed25519_pub, [7; 32]);
        assert_eq!(saved.x25519_pub, [8; 32]);
    }

    #[test]
    fn store_messages_fts_search_and_recall() {
        let store = BlinkStore::open_in_memory().unwrap();
        let dev = DeviceId::from_ed25519_pub(&[9u8; 32]);
        let conv_id = ConversationId::new_group();
        store
            .upsert_conversation(&ConversationSummary {
                conv_id,
                conv_type: ConversationType::Group,
                title: "LAN Dev Group".into(),
                current_epoch: 1,
                pinned: false,
                muted: false,
                unread_count: 0,
                last_msg_hlc: HlcTimestamp::new(100, 0),
                last_preview: None,
                updated_at: 100,
            })
            .unwrap();

        let msg_id = MessageId::new();
        store
            .insert_message(
                &MessageView {
                    msg_id,
                    conv_id,
                    sender_id: dev,
                    hlc_ts: HlcTimestamp::new(200, 1),
                    epoch: 1,
                    msg_type: MsgType::Text,
                    reply_to_id: None,
                    body: MessageBody::Text {
                        text: "BlinkIM QUIC multipath test".into(),
                        mentions: vec![],
                    },
                    state: DeliveryState::Sent,
                    edited_at: None,
                    deleted_at: None,
                    reactions: BTreeMap::new(),
                },
                false,
            )
            .unwrap();

        let hits = store.search_messages("QUIC", 10).unwrap();
        store
            .mark_conversation_read(conv_id, dev, HlcTimestamp::new(201, 0))
            .unwrap();
        assert_eq!(
            store.list_messages(conv_id, None, 1).unwrap()[0].state,
            DeliveryState::Sent
        );
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].msg_id, msg_id);

        store.add_reaction(msg_id, dev, "🔥").unwrap();
        let msgs = store.list_messages(conv_id, None, 20).unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].reactions.get("🔥").unwrap().len(), 1);

        store.recall_message(msg_id).unwrap();
        assert!(store.search_messages("QUIC", 10).unwrap().is_empty());
        let after = store.list_messages(conv_id, None, 20).unwrap();
        assert!(matches!(after[0].body, MessageBody::Recalled));
    }

    #[test]
    fn at_rest_encryption_hides_plaintext_on_disk_while_fts_works() {
        let tmp = std::env::temp_dir().join(format!("blinkim_enc_test_{}.db", current_wall_ms()));
        let key = [42u8; 32];
        let secret = "TOP_SECRET_LAN_PAYLOAD_991827";
        let dev = DeviceId::from_ed25519_pub(&[3u8; 32]);
        let conv_id = ConversationId::new_group();

        {
            let store = BlinkStore::open_with_key(&tmp, key).unwrap();
            assert!(store.is_encrypted());
            store
                .upsert_conversation(&ConversationSummary {
                    conv_id,
                    conv_type: ConversationType::Group,
                    title: "Encrypted Test".into(),
                    current_epoch: 1,
                    pinned: false,
                    muted: false,
                    unread_count: 0,
                    last_msg_hlc: HlcTimestamp::new(100, 0),
                    last_preview: None,
                    updated_at: 100,
                })
                .unwrap();
            store
                .insert_message(
                    &MessageView {
                        msg_id: MessageId::new(),
                        conv_id,
                        sender_id: dev,
                        hlc_ts: HlcTimestamp::new(200, 1),
                        epoch: 1,
                        msg_type: MsgType::Text,
                        reply_to_id: None,
                        body: MessageBody::Text {
                            text: secret.into(),
                            mentions: vec![],
                        },
                        state: DeliveryState::Sent,
                        edited_at: None,
                        deleted_at: None,
                        reactions: BTreeMap::new(),
                    },
                    false,
                )
                .unwrap();
        }

        let raw_db = std::fs::read(&tmp).unwrap();
        let needle = secret.as_bytes();
        assert!(
            !raw_db.windows(needle.len()).any(|w| w == needle),
            "plaintext leaked into sqlite db file!"
        );

        let reopened = BlinkStore::open_with_key(&tmp, key).unwrap();
        let msgs = reopened.list_messages(conv_id, None, 10).unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].body.plain_text(), secret);
        let hits = reopened
            .search_messages("TOP_SECRET_LAN_PAYLOAD_991827", 5)
            .unwrap();
        assert_eq!(hits.len(), 1);

        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(tmp.with_extension("db-wal"));
        let _ = std::fs::remove_file(tmp.with_extension("db-shm"));
    }

    #[test]
    fn group_keys_retain_bounded_epochs_and_migrate_legacy_schema() {
        let tmp = std::env::temp_dir().join(format!("blinkim_gkey_mig_{}.db", current_wall_ms()));
        let storage_key = [11u8; 32];
        let conv_id = ConversationId::new_group();

        // Simulate legacy single-PK group_keys table
        {
            let conn = Connection::open(&tmp).unwrap();
            conn.execute_batch(
                "CREATE TABLE conversations (
                    conv_id BLOB PRIMARY KEY, conv_type INTEGER NOT NULL, title TEXT NOT NULL,
                    current_epoch INTEGER NOT NULL DEFAULT 0, pinned INTEGER NOT NULL DEFAULT 0,
                    muted INTEGER NOT NULL DEFAULT 0, unread_count INTEGER NOT NULL DEFAULT 0,
                    last_msg_hlc INTEGER NOT NULL DEFAULT 0, updated_at INTEGER NOT NULL
                );
                CREATE TABLE group_keys (
                    conv_id BLOB PRIMARY KEY REFERENCES conversations(conv_id) ON DELETE CASCADE,
                    epoch INTEGER NOT NULL,
                    sealed_key TEXT NOT NULL
                );",
            )
            .unwrap();
        }

        let store = BlinkStore::open_with_key(&tmp, storage_key).unwrap();
        store
            .upsert_conversation(&ConversationSummary {
                conv_id,
                conv_type: ConversationType::Group,
                title: "Migrated Group".into(),
                current_epoch: 1,
                pinned: false,
                muted: false,
                unread_count: 0,
                last_msg_hlc: HlcTimestamp::default(),
                last_preview: None,
                updated_at: 1,
            })
            .unwrap();

        let total = (MAX_RETAINED_GROUP_EPOCHS as u64) + 3;
        for ep in 1..=total {
            store.save_group_key(conv_id, ep, &[ep as u8; 32]).unwrap();
        }
        let loaded = store.load_group_keys().unwrap();
        assert_eq!(loaded.len(), MAX_RETAINED_GROUP_EPOCHS);
        assert_eq!(loaded.first().unwrap().1, 4);
        assert_eq!(loaded.last().unwrap().1, total);

        let peer = DeviceId::from_ed25519_pub(&[5u8; 32]);
        store
            .add_conversation_member(conv_id, peer, MemberRole::Member, total)
            .unwrap();
        store.queue_group_key_sync(conv_id, total, &[peer]).unwrap();
        assert!(store.has_pending_for(peer).unwrap());
        assert_eq!(store.pending_group_keys_for(peer).unwrap(), vec![(conv_id, total)]);

        // Removing the member automatically cancels pending group key sync via trigger.
        store.remove_conversation_member(conv_id, peer).unwrap();
        assert!(!store.has_pending_for(peer).unwrap());
        assert!(store.pending_group_keys_for(peer).unwrap().is_empty());

        drop(store);
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(tmp.with_extension("db-wal"));
        let _ = std::fs::remove_file(tmp.with_extension("db-shm"));
    }

    #[test]
    fn totp_store_fail_closed_encrypted_and_lww() {
        let dev_a = DeviceId::from_ed25519_pub(&[1u8; 32]);
        let dev_b = DeviceId::from_ed25519_pub(&[2u8; 32]);
        let entry_id = [0x42u8; 16];
        let entry_v1 = TotpEntry {
            id: entry_id,
            payload: TotpEntryPayload {
                issuer: "SecretIssuer".into(),
                account: "alice@acme.test".into(),
                secret: b"SUPER_SECRET_BYTES".to_vec(),
                algorithm: blink_core::TotpAlgorithm::Sha1,
                digits: 6,
                period: 30,
                note: "work".into(),
                pinned: false,
                sort_order: 0,
                created_at_ms: 1000,
            },
            updated_at: HlcTimestamp::new(1000, 0),
            updated_by: dev_a,
            deleted: false,
        };

        // Unencrypted store refuses all TOTP operations.
        let plain_store = BlinkStore::open_in_memory().unwrap();
        assert!(plain_store.upsert_totp_entry(&entry_v1).is_err());
        assert!(plain_store.list_totp_entries(true).is_err());
        assert!(plain_store.list_totp_versions().is_err());

        // Encrypted store seals payload (secret & issuer not stored in plaintext).
        let store = BlinkStore::open_in_memory_with_key([7u8; 32]).unwrap();
        assert!(store.upsert_totp_entry(&entry_v1).unwrap());
        let raw_sealed: Vec<u8> = store
            .conn
            .lock()
            .query_row(
                "SELECT sealed_payload FROM totp_entries WHERE entry_id = ?1",
                params![entry_id.as_slice()],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(raw_sealed.first().copied(), Some(SEAL_TAG_CHACHA20));
        assert!(!raw_sealed.windows(b"SecretIssuer".len()).any(|w| w == b"SecretIssuer"));
        assert!(!raw_sealed.windows(b"alice@acme.test".len()).any(|w| w == b"alice@acme.test"));

        // Older or equal version is ignored; strictly newer version wins (including DeviceId tie-break).
        assert!(!store.upsert_totp_entry(&entry_v1).unwrap());
        let mut stale = entry_v1.clone();
        stale.updated_at = HlcTimestamp::new(999, 0);
        assert!(!store.upsert_totp_entry(&stale).unwrap());

        let mut tie_winner = entry_v1.clone();
        tie_winner.updated_by = dev_a.max(dev_b);
        if tie_winner.updated_by != entry_v1.updated_by {
            tie_winner.payload.issuer = "TieWinner".into();
            assert!(store.upsert_totp_entry(&tie_winner).unwrap());
        }

        // Tombstone hides entry when include_deleted = false, remains visible for sync digests.
        let mut tomb = entry_v1.clone();
        tomb.updated_at = HlcTimestamp::new(2000, 0);
        tomb.deleted = true;
        tomb.payload.secret.clear();
        assert!(store.upsert_totp_entry(&tomb).unwrap());
        assert!(store.list_totp_entries(false).unwrap().is_empty());
        assert_eq!(store.list_totp_entries(true).unwrap().len(), 1);
        assert_eq!(store.list_totp_versions().unwrap().len(), 1);

        // Wrong key cannot read existing file-backed TOTP entry.
        let tmp = std::env::temp_dir().join(format!("blink_totp_{}_{}.db", std::process::id(), current_wall_ms()));
        {
            let s1 = BlinkStore::open_with_key(&tmp, [9u8; 32]).unwrap();
            s1.upsert_totp_entry(&entry_v1).unwrap();
        }
        {
            let s2 = BlinkStore::open_with_key(&tmp, [10u8; 32]).unwrap();
            assert!(s2.get_totp_entry(entry_id).is_err());
        }
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(tmp.with_extension("db-wal"));
        let _ = std::fs::remove_file(tmp.with_extension("db-shm"));
    }

    #[test]
    fn wrong_key_marks_decrypt_failed_not_recalled() {
        let tmp = std::env::temp_dir().join(format!(
            "blink_wrong_key_{}_{}.db",
            std::process::id(),
            current_wall_ms()
        ));
        let dev = DeviceId::from_ed25519_pub(&[11u8; 32]);
        let conv_id = ConversationId::new_group();
        {
            let s1 = BlinkStore::open_with_key(&tmp, [1u8; 32]).unwrap();
            s1.upsert_conversation(&ConversationSummary {
                conv_id,
                conv_type: ConversationType::Group,
                title: "KeyTest".into(),
                current_epoch: 1,
                pinned: false,
                muted: false,
                unread_count: 0,
                last_msg_hlc: HlcTimestamp::new(10, 0),
                last_preview: None,
                updated_at: 10,
            })
            .unwrap();
            s1.insert_message(
                &MessageView {
                    msg_id: MessageId::new(),
                    conv_id,
                    sender_id: dev,
                    hlc_ts: HlcTimestamp::new(10, 1),
                    epoch: 1,
                    msg_type: MsgType::Text,
                    reply_to_id: None,
                    body: MessageBody::Text {
                        text: "secret payload".into(),
                        mentions: vec![],
                    },
                    state: DeliveryState::Sent,
                    edited_at: None,
                    deleted_at: None,
                    reactions: BTreeMap::new(),
                },
                false,
            )
            .unwrap();
        }
        {
            let s2 = BlinkStore::open_with_key(&tmp, [2u8; 32]).unwrap();
            let msgs = s2.list_messages(conv_id, None, 10).unwrap();
            assert_eq!(msgs.len(), 1);
            match &msgs[0].body {
                MessageBody::System { action, .. } => assert_eq!(action, "decrypt_failed"),
                other => panic!("expected decrypt_failed system body, got {other:?}"),
            }
        }
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(tmp.with_extension("db-wal"));
        let _ = std::fs::remove_file(tmp.with_extension("db-shm"));
    }

