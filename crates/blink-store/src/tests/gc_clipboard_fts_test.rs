use crate::{BlinkStore, MAX_CLIPBOARD_ITEMS};
use blink_core::{
    current_wall_ms, BlobRecord, ClipboardContentType, ClipboardItemRecord, ConversationId,
    ConversationSummary, ConversationType, DeliveryState, DeviceId, HlcTimestamp, MessageBody,
    MessageId, MessageView, MsgType,
};
use std::collections::BTreeMap;

#[test]
    fn denormalized_preview_gc_queries_and_reaction_cascade() {
        let store = BlinkStore::open_in_memory_with_key([9u8; 32]).unwrap();
        let dev = DeviceId::from_ed25519_pub(&[2u8; 32]);
        let conv = ConversationId::new_group();
        store
            .upsert_conversation(&ConversationSummary {
                conv_id: conv,
                conv_type: ConversationType::Group,
                title: "Preview".into(),
                current_epoch: 1,
                pinned: false,
                muted: false,
                unread_count: 0,
                last_msg_hlc: HlcTimestamp(0),
                last_preview: None,
                updated_at: 1,
            })
            .unwrap();
        let mk_msg = |hlc: u64, body: MessageBody| MessageView {
            msg_id: MessageId::new(),
            conv_id: conv,
            sender_id: dev,
            hlc_ts: HlcTimestamp::new(hlc, 0),
            epoch: 1,
            msg_type: body.msg_type(),
            reply_to_id: None,
            body,
            state: DeliveryState::Sent,
            edited_at: None,
            deleted_at: None,
            reactions: BTreeMap::new(),
        };
        let m_new = mk_msg(200, MessageBody::Text { text: "second".into(), mentions: vec![] });
        store.insert_message(&m_new, false).unwrap();
        assert_eq!(store.get_conversation(conv).unwrap().unwrap().last_preview.as_deref(), Some("second"));

        // Out-of-order older message must not overwrite latest preview.
        let m_old = mk_msg(100, MessageBody::Text { text: "first".into(), mentions: vec![] });
        store.insert_message(&m_old, false).unwrap();
        assert_eq!(store.get_conversation(conv).unwrap().unwrap().last_preview.as_deref(), Some("second"));

        // Recalling older keeps preview; recalling latest updates preview.
        store.recall_message(m_old.msg_id).unwrap();
        assert_eq!(store.get_conversation(conv).unwrap().unwrap().last_preview.as_deref(), Some("second"));
        store.recall_message(m_new.msg_id).unwrap();
        assert_eq!(
            store.get_conversation(conv).unwrap().unwrap().last_preview.as_deref(),
            Some(MessageBody::Recalled.plain_text().as_str())
        );

        // Managed vs external & orphan detection.
        let h_ref = [1u8; 32];
        let h_orphan = [2u8; 32];
        let h_ext = [3u8; 32];
        let m_file = mk_msg(
            300,
            MessageBody::File {
                file_name: "a.bin".into(),
                size_bytes: 500,
                mime_type: "application/octet-stream".into(),
                blake3_hash: h_ref,
                total_chunks: 1,
                file_key: [0u8; 32],
            },
        );
        store.insert_message(&m_file, false).unwrap();
        store.add_reaction(m_file.msg_id, dev, "🔥").unwrap();
        for (h, sz, managed) in [(h_ref, 500, true), (h_orphan, 700, true), (h_ext, 900, false)] {
            store
                .upsert_blob_with_managed(
                    &BlobRecord {
                        blake3_hash: h,
                        file_name: "f".into(),
                        size_bytes: sz,
                        mime_type: "application/octet-stream".into(),
                        local_path: Some(format!("/tmp/{}", hex::encode(h))),
                        received_chunks: 1,
                        total_chunks: 1,
                    },
                    managed,
                )
                .unwrap();
        }
        let stats = store.blob_storage_stats().unwrap();
        assert_eq!(stats.managed_blobs, 2);
        assert_eq!(stats.managed_bytes, 1200);
        assert_eq!(stats.external_blobs, 1);
        assert_eq!(stats.orphan_managed_blobs, 1);
        assert_eq!(stats.orphan_managed_bytes, 700);
        let orphans = store.list_unreferenced_managed_blobs(u64::MAX / 2).unwrap();
        assert_eq!(orphans.len(), 1);
        assert_eq!(orphans[0].blake3_hash, h_orphan);

        // Deleting conversation cascades message_reactions and turns h_ref into an orphan.
        store.delete_conversation(conv).unwrap();
        let rx_cnt: i64 = store
            .conn
            .lock()
            .query_row("SELECT COUNT(*) FROM message_reactions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rx_cnt, 0);
        assert_eq!(store.list_unreferenced_managed_blobs(u64::MAX / 2).unwrap().len(), 2);
    }

    #[test]
    fn clipboard_items_auto_prunes_oldest_and_releases_blob_refs() {
        let store = BlinkStore::open_in_memory_with_key([7u8; 32]).unwrap();
        let dev = DeviceId([1u8; 32]);
        let old_blob = [0xAA; 32];
        store
            .upsert_blob_with_managed(
                &BlobRecord {
                    blake3_hash: old_blob,
                    file_name: "old-clip.png".into(),
                    size_bytes: 1024,
                    mime_type: "image/png".into(),
                    local_path: Some("/tmp/old-clip.png".into()),
                    received_chunks: 1,
                    total_chunks: 1,
                },
                true,
            )
            .unwrap();

        // Insert MAX_CLIPBOARD_ITEMS + 5 items; item 0 references old_blob.
        for i in 0..(MAX_CLIPBOARD_ITEMS + 5) {
            let mut item_id = [0u8; 16];
            item_id[..8].copy_from_slice(&(i as u64).to_le_bytes());
            store
                .insert_clipboard_item(&ClipboardItemRecord {
                    item_id,
                    blake3_hash: [i as u8; 32],
                    source_device: dev,
                    content_type: ClipboardContentType::Image,
                    preview_text: format!("clip-{i}"),
                    blob_hash: if i == 0 { Some(old_blob) } else { None },
                    created_at: 1000 + i as u64,
                })
                .unwrap();
        }

        let items = store.list_clipboard_items((MAX_CLIPBOARD_ITEMS + 20) as u32).unwrap();
        assert_eq!(items.len(), MAX_CLIPBOARD_ITEMS);
        assert_eq!(items[0].created_at, 1000 + (MAX_CLIPBOARD_ITEMS + 4) as u64);
        assert_eq!(items.last().unwrap().created_at, 1005);
        // Item 0 was pruned, so old_blob is now unreferenced and eligible for GC.
        let orphans = store.list_unreferenced_managed_blobs(u64::MAX / 2).unwrap();
        assert_eq!(orphans.len(), 1);
        assert_eq!(orphans[0].blake3_hash, old_blob);

        // Manual tighter pruning also works.
        let pruned = store.prune_clipboard_items(10).unwrap();
        assert_eq!(pruned, MAX_CLIPBOARD_ITEMS - 10);
        assert_eq!(store.list_clipboard_items(100).unwrap().len(), 10);
    }

    #[test]
    fn fts5_cjk_bigram_mixed_and_reopen_search() {
        let tmp = std::env::temp_dir().join(format!(
            "blink_cjk_fts_{}_{}.db",
            std::process::id(),
            current_wall_ms()
        ));
        let key = [0x55u8; 32];
        let dev = DeviceId::from_ed25519_pub(&[0x44u8; 32]);
        let conv = ConversationId::new_group();
        let m1 = MessageId::new();
        let m2 = MessageId::new();
        let m3 = MessageId::new();
        let m4 = MessageId::new();

        let mk_msg = |msg_id: MessageId, hlc: u64, text: &str| MessageView {
            msg_id,
            conv_id: conv,
            sender_id: dev,
            hlc_ts: HlcTimestamp::new(hlc, 0),
            epoch: 1,
            msg_type: MsgType::Text,
            reply_to_id: None,
            body: MessageBody::Text {
                text: text.to_string(),
                mentions: vec![],
            },
            state: DeliveryState::Sent,
            edited_at: None,
            deleted_at: None,
            reactions: BTreeMap::new(),
        };

        {
            let store = BlinkStore::open_with_key(&tmp, key).unwrap();
            store
                .upsert_conversation(&ConversationSummary {
                    conv_id: conv,
                    conv_type: ConversationType::Group,
                    title: "中文检索测试".into(),
                    current_epoch: 1,
                    pinned: false,
                    muted: false,
                    unread_count: 0,
                    last_msg_hlc: HlcTimestamp::new(1, 0),
                    last_preview: None,
                    updated_at: 1,
                })
                .unwrap();

            store
                .insert_message(&mk_msg(m1, 10, "局域网即时通讯加密协议说明"), false)
                .unwrap();
            store
                .insert_message(&mk_msg(m2, 20, "BlinkIM局域网文件传输速度极快"), false)
                .unwrap();
            store
                .insert_message(&mk_msg(m3, 30, "通讯即时顺序相反不应误命中"), false)
                .unwrap();
            store
                .insert_message(&mk_msg(m4, 40, "こんにちは世界 테스트"), false)
                .unwrap();

            // 1. Unspaced Chinese substring (4 chars) matches exact order only (m1, not m3).
            let hits = store.search_messages("即时通讯", 10).unwrap();
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].msg_id, m1);

            // 2. 2-char/3-char Chinese substring matches both m1 and m2.
            let hits_lan = store.search_messages("局域网", 10).unwrap();
            assert_eq!(hits_lan.len(), 2);

            // 3. Single-character Chinese query matches.
            let hits_single = store.search_messages("极", 10).unwrap();
            assert_eq!(hits_single.len(), 1);
            assert_eq!(hits_single[0].msg_id, m2);

            // 4. Mixed ASCII + Chinese without spaces matches both spaced and unspaced queries.
            let hits_mixed1 = store.search_messages("BlinkIM 传输", 10).unwrap();
            assert_eq!(hits_mixed1.len(), 1);
            assert_eq!(hits_mixed1[0].msg_id, m2);
            let hits_mixed2 = store.search_messages("BlinkIM局域网", 10).unwrap();
            assert_eq!(hits_mixed2.len(), 1);
            assert_eq!(hits_mixed2[0].msg_id, m2);

            // 5. Japanese Hiragana & Korean Hangul substring queries match.
            assert_eq!(store.search_messages("こんにちは", 10).unwrap().len(), 1);
            assert_eq!(store.search_messages("테스트", 10).unwrap().len(), 1);

            // 6. Recalling removes message from CJK FTS index.
            store.recall_message(m1).unwrap();
            assert!(store.search_messages("即时通讯", 10).unwrap().is_empty());
        }

        // 7. Reopening encrypted DB hydrates CJK tokens cleanly.
        {
            let reopened = BlinkStore::open_with_key(&tmp, key).unwrap();
            let hits = reopened.search_messages("文件传输", 10).unwrap();
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].msg_id, m2);
        }

        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(tmp.with_extension("db-wal"));
        let _ = std::fs::remove_file(tmp.with_extension("db-shm"));
    }
