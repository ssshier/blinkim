use crate::crypto_seal::LEGACY_ENC_PREFIX;
use crate::{BlinkStore, SCHEMA_VERSION};
use blink_core::{
    current_wall_ms, BlobRecord, ConversationId, ConversationSummary, ConversationType,
    DeliveryState, DeviceId, HlcTimestamp, MessageBody, MessageId, MessageView, MsgType,
    TotpEntryPayload,
};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use rusqlite::{params, Connection};
use std::collections::BTreeMap;

#[test]
    fn batched_reactions_blobs_bitmap_and_concurrent_fts() {
        let store = std::sync::Arc::new(BlinkStore::open_in_memory().unwrap());
        let dev_a = DeviceId::from_ed25519_pub(&[21u8; 32]);
        let dev_b = DeviceId::from_ed25519_pub(&[22u8; 32]);
        let conv_id = ConversationId::new_group();
        store
            .upsert_conversation(&ConversationSummary {
                conv_id,
                conv_type: ConversationType::Group,
                title: "BatchTest".into(),
                current_epoch: 1,
                pinned: false,
                muted: false,
                unread_count: 0,
                last_msg_hlc: HlcTimestamp::new(1, 0),
                last_preview: None,
                updated_at: 1,
            })
            .unwrap();

        let m1 = MessageId::new();
        let m2 = MessageId::new();
        for (idx, mid) in [(10u64, m1), (20u64, m2)] {
            store
                .insert_message(
                    &MessageView {
                        msg_id: mid,
                        conv_id,
                        sender_id: dev_a,
                        hlc_ts: HlcTimestamp::new(idx, 1),
                        epoch: 1,
                        msg_type: MsgType::Text,
                        reply_to_id: None,
                        body: MessageBody::Text {
                            text: format!("alpha-beta:msg {idx}"),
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
        store.add_reaction(m1, dev_a, "👍").unwrap();
        store.add_reaction(m1, dev_b, "👍").unwrap();
        store.add_reaction(m2, dev_b, "🔥").unwrap();

        let listed = store.list_messages(conv_id, None, 10).unwrap();
        let r1 = listed.iter().find(|m| m.msg_id == m1).unwrap();
        let r2 = listed.iter().find(|m| m.msg_id == m2).unwrap();
        assert_eq!(r1.reactions.get("👍").map(Vec::len), Some(2));
        assert_eq!(r2.reactions.get("🔥").map(Vec::len), Some(1));

        // Punctuation-heavy FTS5 query falls back safely without syntax error.
        assert!(store.search_messages("foo-bar: \"baz", 10).is_ok());

        // Batch blob lookup and chunk_bitmap roundtrip.
        let h1 = [1u8; 32];
        let h2 = [2u8; 32];
        let h_missing = [3u8; 32];
        for (h, name) in [(h1, "a.bin"), (h2, "b.bin")] {
            store
                .upsert_blob(&BlobRecord {
                    blake3_hash: h,
                    file_name: name.into(),
                    size_bytes: 128,
                    mime_type: "application/octet-stream".into(),
                    local_path: None,
                    received_chunks: 0,
                    total_chunks: 4,
                })
                .unwrap();
        }
        let batch = store.find_blobs_batch(&[h1, h_missing, h2, h1]).unwrap();
        assert_eq!(batch.len(), 2);
        assert!(batch.contains_key(&h1) && batch.contains_key(&h2));
        assert_eq!(store.get_blob_chunk_bitmap(&h1).unwrap(), None);
        store.update_blob_chunk_bitmap(&h1, Some(&[0b0101])).unwrap();
        assert_eq!(store.get_blob_chunk_bitmap(&h1).unwrap(), Some(vec![0b0101]));
        store.update_blob_chunk_bitmap(&h1, None).unwrap();
        assert_eq!(store.get_blob_chunk_bitmap(&h1).unwrap(), None);

        // Concurrent insert/search/recall completes without lock-order deadlock.
        let s_writer = store.clone();
        let s_reader = store.clone();
        let w = std::thread::spawn(move || {
            for i in 0..80u64 {
                let mid = MessageId::new();
                s_writer
                    .insert_message(
                        &MessageView {
                            msg_id: mid,
                            conv_id,
                            sender_id: dev_a,
                            hlc_ts: HlcTimestamp::new(100 + i, 1),
                            epoch: 1,
                            msg_type: MsgType::Text,
                            reply_to_id: None,
                            body: MessageBody::Text {
                                text: format!("needle token {i}"),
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
                if i % 10 == 0 {
                    let _ = s_writer.recall_message(mid);
                }
            }
        });
        let r = std::thread::spawn(move || {
            for _ in 0..80 {
                let _ = s_reader.search_messages("needle", 20);
            }
        });
        w.join().unwrap();
        r.join().unwrap();
    }

    #[test]
    fn v1_hex_database_migrates_to_v2_binary_blob_and_backfills_indexes() {
        let tmp = std::env::temp_dir().join(format!(
            "blink_v1_mig_{}_{}.db",
            std::process::id(),
            current_wall_ms()
        ));
        let key = [0x33u8; 32];
        let cipher = ChaCha20Poly1305::new_from_slice(&key).unwrap();
        let legacy_seal = |plain: &str| {
            let nonce = [0x11u8; 12];
            let ct = cipher.encrypt(Nonce::from_slice(&nonce), plain.as_bytes()).unwrap();
            format!("{LEGACY_ENC_PREFIX}{}:{}", hex::encode(nonce), hex::encode(ct))
        };
        let dev = DeviceId::from_ed25519_pub(&[1u8; 32]);
        let conv = ConversationId::new_group();
        let m1 = MessageId::new();
        let m2 = MessageId::new();
        let blob_h = [0x99u8; 32];
        let entry_id = [0x77u8; 16];
        let clip_id = [0x66u8; 16];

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
                    conv_id BLOB NOT NULL, epoch INTEGER NOT NULL, sealed_key TEXT NOT NULL,
                    PRIMARY KEY (conv_id, epoch)
                );
                CREATE TABLE messages (
                    msg_id BLOB PRIMARY KEY, conv_id BLOB NOT NULL, sender_id BLOB NOT NULL,
                    hlc_ts INTEGER NOT NULL, epoch INTEGER NOT NULL DEFAULT 0, msg_type INTEGER NOT NULL,
                    reply_to_id BLOB, body_json TEXT NOT NULL, state INTEGER NOT NULL DEFAULT 0,
                    edited_at INTEGER, deleted_at INTEGER
                );
                CREATE TABLE message_reactions (
                    msg_id BLOB NOT NULL, device_id BLOB NOT NULL, emoji TEXT NOT NULL,
                    PRIMARY KEY (msg_id, device_id, emoji)
                );
                CREATE TABLE blobs (
                    blake3_hash BLOB PRIMARY KEY, file_name TEXT NOT NULL, size_bytes INTEGER NOT NULL,
                    mime_type TEXT NOT NULL, local_path TEXT, received_chunks INTEGER NOT NULL DEFAULT 0,
                    total_chunks INTEGER NOT NULL DEFAULT 1
                );
                CREATE TABLE clipboard_items (
                    item_id BLOB PRIMARY KEY, blake3_hash BLOB NOT NULL, source_device BLOB NOT NULL,
                    content_type INTEGER NOT NULL, preview_text TEXT NOT NULL, blob_hash BLOB,
                    created_at INTEGER NOT NULL
                );
                CREATE TABLE totp_entries (
                    entry_id BLOB PRIMARY KEY, updated_hlc INTEGER NOT NULL, updated_by BLOB NOT NULL,
                    deleted INTEGER NOT NULL DEFAULT 0, sealed_payload TEXT NOT NULL
                );",
            )
            .unwrap();
            conn.execute(
                "INSERT INTO conversations VALUES (?1, 1, 'Legacy', 1, 0, 0, 0, ?2, 100)",
                params![conv.as_bytes().as_slice(), HlcTimestamp::new(200, 0).as_u64() as i64],
            )
            .unwrap();
            let gk_plain = serde_json::to_string(&(conv, 1u64, [0xAAu8; 32])).unwrap();
            conn.execute(
                "INSERT INTO group_keys VALUES (?1, 1, ?2)",
                params![conv.as_bytes().as_slice(), legacy_seal(&gk_plain)],
            )
            .unwrap();
            let b1 = serde_json::to_string(&MessageBody::File {
                file_name: "spec.pdf".into(),
                size_bytes: 1234,
                mime_type: "application/pdf".into(),
                blake3_hash: blob_h,
                total_chunks: 1,
                file_key: [5u8; 32],
            })
            .unwrap();
            let b2 = serde_json::to_string(&MessageBody::Text {
                text: "latest legacy hello".into(),
                mentions: vec![],
            })
            .unwrap();
            conn.execute(
                "INSERT INTO messages VALUES (?1, ?2, ?3, ?4, 1, 2, NULL, ?5, 1, NULL, NULL)",
                params![m1.as_bytes().as_slice(), conv.as_bytes().as_slice(), dev.as_bytes().as_slice(), HlcTimestamp::new(100, 0).as_u64() as i64, legacy_seal(&b1)],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO messages VALUES (?1, ?2, ?3, ?4, 1, 0, NULL, ?5, 1, NULL, NULL)",
                params![m2.as_bytes().as_slice(), conv.as_bytes().as_slice(), dev.as_bytes().as_slice(), HlcTimestamp::new(200, 0).as_u64() as i64, legacy_seal(&b2)],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO message_reactions VALUES (?1, ?2, '👍')",
                params![m1.as_bytes().as_slice(), dev.as_bytes().as_slice()],
            )
            .unwrap();
            // Orphan reaction referencing missing message should be dropped cleanly during FK rebuild.
            conn.execute(
                "INSERT INTO message_reactions VALUES (?1, ?2, '👻')",
                params![[0xFFu8; 16].as_slice(), dev.as_bytes().as_slice()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO clipboard_items VALUES (?1, ?2, ?3, 0, ?4, NULL, 300)",
                params![clip_id.as_slice(), [0x12u8; 32].as_slice(), dev.as_bytes().as_slice(), legacy_seal("clip legacy")],
            )
            .unwrap();
            let totp_plain = serde_json::to_string(&TotpEntryPayload {
                issuer: "Acme".into(),
                account: "u@acme".into(),
                secret: b"123456".to_vec(),
                algorithm: blink_core::TotpAlgorithm::Sha1,
                digits: 6,
                period: 30,
                note: String::new(),
                pinned: false,
                sort_order: 0,
                created_at_ms: 1,
            })
            .unwrap();
            conn.execute(
                "INSERT INTO totp_entries VALUES (?1, 10, ?2, 0, ?3)",
                params![entry_id.as_slice(), dev.as_bytes().as_slice(), legacy_seal(&totp_plain)],
            )
            .unwrap();
        }

        let store = BlinkStore::open_with_key(&tmp, key).unwrap();
        let ver: i32 = store.conn.lock().query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(ver, SCHEMA_VERSION);
        let summary = store.get_conversation(conv).unwrap().unwrap();
        assert_eq!(summary.last_preview.as_deref(), Some("latest legacy hello"));
        let msgs = store.list_messages(conv, None, 10).unwrap();
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].reactions.get("👍").map(Vec::len), Some(1));
        assert_eq!(store.load_group_keys().unwrap().len(), 1);
        assert_eq!(store.list_clipboard_items(10).unwrap()[0].preview_text, "clip legacy");
        assert_eq!(store.get_totp_entry(entry_id).unwrap().unwrap().payload.issuer, "Acme");
        assert_eq!(store.search_messages("legacy", 10).unwrap().len(), 1);

        // blob_hash was backfilled for m1 so a managed blob with blob_h is NOT an orphan.
        store
            .upsert_blob_with_managed(
                &BlobRecord {
                    blake3_hash: blob_h,
                    file_name: "spec.pdf".into(),
                    size_bytes: 1234,
                    mime_type: "application/pdf".into(),
                    local_path: Some("/tmp/spec.pdf".into()),
                    received_chunks: 1,
                    total_chunks: 1,
                },
                true,
            )
            .unwrap();
        assert!(store.list_unreferenced_managed_blobs(u64::MAX / 2).unwrap().is_empty());

        drop(store);
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(tmp.with_extension("db-wal"));
        let _ = std::fs::remove_file(tmp.with_extension("db-shm"));
    }

