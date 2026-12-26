#![allow(unused_imports)]
use super::{connect_pair, poll_event, start_test_node, start_test_pair, wait_for};
use crate::self_cluster;
use crate::signing::{
    group_key_sync_req_signing_bytes, self_upgrade_req_bytes, self_upgrade_resp_bytes,
    PEER_TIMEOUT_MS,
};
use crate::transfer::part_path_for;
use crate::{
    BlinkClient, BlinkConfig, BlinkEventListener, MemoryAdapters, PlatformAdapters,
    DEFAULT_MANAGED_BLOB_QUOTA_BYTES,
};
use blink_core::{
    current_wall_ms, BlinkEvent, BlobFrame, BlobRecord, ControlFrame, ConversationId,
    ClipboardContentType, ConversationSummary, ConversationType, DeliveryState, DeviceId,
    MemberRole,
    DeviceInfo, HlcTimestamp, MessageBody, MessageId, MessageView, MsgType, PairingQrPayload,
    PlatformOs, SelfClusterRosterEntry, TotpAlgorithm, TrustLevel, CLIPBOARD_PREVIEW_MAX_BYTES,
    DEFAULT_AUTO_DOWNLOAD_LIMIT, DEFAULT_CHUNK_SIZE,
};
use blink_crypto::{DeviceIdentity, GroupKeyProvider};
use blink_net::NetInbound;
use blink_store::BlinkStore;
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

    #[test]
    fn two_clients_e2ee_chat_search_and_clipboard_sync() {
        let (client_a, client_b, adapt_a, adapt_b) = start_test_pair();
        adapt_a.set_clipboard("cargo test --workspace");
        adapt_b.set_clipboard("keep local clipboard");

        let bob_id = client_b.self_device_id();
        let mut rx_b = client_b.subscribe_channel();
        let chat = client_a.open_direct_chat(bob_id).unwrap();
        let sent = client_a
            .send_text(chat.conv_id, "Hello over QUIC E2EE!".into(), None, vec![])
            .unwrap();

        let received = client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Ok(BlinkEvent::MessageReceived(m)) = rx_b.recv().await {
                        if m.msg_id == sent.msg_id {
                            return m;
                        }
                    }
                }
            })
            .await
            .expect("did not receive encrypted message")
        });
        assert_eq!(received.body.plain_text(), "Hello over QUIC E2EE!");
        assert_eq!(client_b.search_messages("QUIC", 10).unwrap().len(), 1);

        client_a.push_clipboard(chat.conv_id).unwrap();
        client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Ok(BlinkEvent::MessageReceived(m)) = rx_b.recv().await {
                        if matches!(m.body, MessageBody::Clipboard { .. }) {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("did not receive clipboard sync");
        });
        assert_eq!(
            adapt_b.read_clipboard_text().unwrap(),
            "keep local clipboard"
        );

        client_a.shutdown();
        client_b.shutdown();
    }
    #[test]
    fn rediscovery_at_unchanged_address_retries_and_duplicate_is_idempotent() {
        let (a, _) = start_test_node("Sender");
        let (b, _) = start_test_node("Receiver");
        let id = b.self_device_id();
        let chat = a.open_direct_chat(id).unwrap().conv_id;
        let msg = a
            .send_text(chat, "lost receipt".into(), None, vec![])
            .unwrap();
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, b.local_addr().port()));
        let mut info = b.store.get_device(id).unwrap().unwrap();
        info.is_self = false;
        info.trust_level = TrustLevel::Unverified;
        info.last_ip = Some(addr.ip().to_string());
        info.port = addr.port();
        a.discovered.write().insert(id, info.clone());
        a.net.register_peer_addr(id, addr);
        a.runtime
            .block_on(a.handle_net_inbound(NetInbound::PeerDiscovered(info.clone())));
        wait_for(&a, || !a.store.has_pending_for(id).unwrap());
        let duplicate = a.encrypt_envelope_for_peer(&msg, &info.x25519_pub).unwrap();
        let mut events = b.subscribe_channel();
        b.runtime
            .block_on(b.ingest_encrypted_envelope(duplicate, None));
        assert!(events.try_recv().is_err());
        assert_eq!(b.list_messages(chat, None, 10).unwrap().len(), 1);
        let summary = b
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == chat)
            .unwrap();
        assert_eq!(summary.unread_count, 1);
        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn regression_reconnect_delivers_older_messages_once() {
        let (alice, _) = start_test_node("Alice");
        let (bob, _) = start_test_node("Bob");
        let chat = alice.open_direct_chat(bob.self_device_id()).unwrap();
        let first = alice
            .send_text(chat.conv_id, "offline".into(), None, vec![])
            .unwrap();
        bob.open_direct_chat(alice.self_device_id()).unwrap();
        bob.send_text(chat.conv_id, "newer".into(), None, vec![])
            .unwrap();
        connect_pair(&alice, &bob);
        alice.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(4), async {
                loop {
                    let msgs = alice.list_messages(chat.conv_id, None, 10).unwrap();
                    if msgs.len() == 2
                        && msgs.iter().any(|m| {
                            m.msg_id == first.msg_id && m.state == DeliveryState::Delivered
                        })
                    {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .expect("reconnect did not deliver and acknowledge both directions");
        });
        assert_eq!(bob.list_messages(chat.conv_id, None, 10).unwrap().len(), 2);
        assert_eq!(bob.search_messages("offline", 10).unwrap().len(), 1);
        assert_eq!(
            bob.list_conversations()
                .unwrap()
                .iter()
                .find(|c| c.conv_id == chat.conv_id)
                .unwrap()
                .unread_count,
            1
        );
        alice.shutdown();
        bob.shutdown();
    }

    #[test]
    fn direct_chat_delivers_only_to_conversation_members() {
        let (alice, _) = start_test_node("Alice");
        let (bob, _) = start_test_node("Bob");
        let (charlie, _) = start_test_node("Charlie");
        connect_pair(&alice, &bob);
        connect_pair(&alice, &charlie);

        let mut rx_b = bob.subscribe_channel();
        let mut rx_c = charlie.subscribe_channel();

        let chat = alice.open_direct_chat(bob.self_device_id()).unwrap();
        let sent = alice
            .send_text(chat.conv_id, "Private for Bob only".into(), None, vec![])
            .unwrap();

        // Bob receives the message
        bob.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Ok(BlinkEvent::MessageReceived(m)) = rx_b.recv().await {
                        if m.msg_id == sent.msg_id {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("Bob should receive the 1v1 message");
        });

        // Charlie must NOT receive it
        let charlie_got_msg = charlie.runtime.block_on(async {
            tokio::time::timeout(Duration::from_millis(350), async {
                loop {
                    if let Ok(BlinkEvent::MessageReceived(m)) = rx_c.recv().await {
                        if m.msg_id == sent.msg_id {
                            return true;
                        }
                    }
                }
            })
            .await
            .unwrap_or(false)
        });
        assert!(
            !charlie_got_msg,
            "Unrelated peer Charlie received 1v1 message!"
        );

        // Bob cannot recall Alice's message
        assert!(bob.recall_message(sent.msg_id).is_err());

        alice.shutdown();
        bob.shutdown();
        charlie.shutdown();
    }

    #[test]
    fn clipboard_text_preview_preserves_long_cjk_and_truncates_utf8_safely() {
        let long_cjk = "生日: 1/1 测试角色\n".repeat(40); // > 120 chars, < 64 KiB
        assert!(long_cjk.chars().count() > 120);
        assert_eq!(BlinkClient::clipboard_text_preview(&long_cjk), long_cjk);

        let huge_cjk = "测".repeat(BlinkClient::CLIPBOARD_PREVIEW_MAX_BYTES); // 3 bytes/char
        let truncated = BlinkClient::clipboard_text_preview(&huge_cjk);
        assert!(truncated.len() <= BlinkClient::CLIPBOARD_PREVIEW_MAX_BYTES);
        assert!(truncated.is_char_boundary(truncated.len()));
        assert!(!truncated.is_empty());
    }

    #[test]
    fn e2e_clipboard_image_push_and_blob_transfer() {
        let (client_a, client_b, adapt_a, adapt_b) = start_test_pair();
        let bob_id = client_b.self_device_id();

        let fake_png: Vec<u8> = b"\x89PNG\r\n\x1a\nFAKE_IMAGE_PAYLOAD_FOR_TEST".to_vec();
        let expected_hash = *blake3::hash(&fake_png).as_bytes();
        adapt_a.set_clipboard_image(fake_png.clone());

        let mut rx_b = client_b.subscribe_channel();
        let chat = client_a.open_direct_chat(bob_id).unwrap();
        let sent = client_a.push_clipboard(chat.conv_id).unwrap();
        assert!(matches!(
            sent.body,
            MessageBody::Clipboard {
                content_type: ClipboardContentType::Image,
                blob_hash: Some(h),
                ..
            } if h == expected_hash
        ));

        client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if let Ok(BlinkEvent::TransferProgress {
                        blake3_hash,
                        received_chunks,
                        total_chunks,
                    }) = rx_b.recv().await
                    {
                        if blake3_hash == expected_hash && received_chunks >= total_chunks {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("clipboard image blob transfer timed out");
        });

        let blob = client_b.find_blob(&expected_hash).unwrap().expect("blob should exist on B");
        assert_eq!(blob.mime_type, "image/png");
        let local_path = blob.local_path.expect("local_path should be set");
        assert_eq!(std::fs::read(&local_path).unwrap(), fake_png);
        assert!(adapt_b.get_clipboard_image().is_none());

        client_a.shutdown();
        client_b.shutdown();
    }

    #[test]
    fn subscribe_events_survives_broadcast_lag() {
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

        let (client, _) = start_test_node("LagNode");
        let gate = Arc::new(AtomicBool::new(true));
        let received = Arc::new(AtomicUsize::new(0));
        struct SlowListener {
            gate: Arc<AtomicBool>,
            received: Arc<AtomicUsize>,
        }
        impl BlinkEventListener for SlowListener {
            fn on_event(&self, _event: BlinkEvent) {
                while self.gate.load(Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                self.received.fetch_add(1, Ordering::AcqRel);
            }
        }
        client.subscribe_events(Box::new(SlowListener {
            gate: gate.clone(),
            received: received.clone(),
        }));
        std::thread::sleep(Duration::from_millis(20));
        // Overflow the 1024-slot broadcast channel while the first event blocks the listener.
        let dummy = DeviceId([9u8; 32]);
        for _ in 0..1300 {
            let _ = client.events_tx.send(BlinkEvent::DeviceOffline(dummy));
        }
        gate.store(false, Ordering::Release);
        std::thread::sleep(Duration::from_millis(50));
        let before = received.load(Ordering::Acquire);
        let _ = client.events_tx.send(BlinkEvent::DeviceOffline(dummy));
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while received.load(Ordering::Acquire) <= before && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            received.load(Ordering::Acquire) > before,
            "subscribe_events must keep delivering events after broadcast lag"
        );
        client.shutdown();
    }

    #[test]
    fn remote_read_receipt_keeps_local_unread_count() {
        let (client, _) = start_test_node("ReaderNode");
        let peer_id = DeviceId([7u8; 32]);
        let conv_id = ConversationId([4u8; 32]);
        let hlc = HlcTimestamp(1_750_000_000_000u64 << 16);
        client
            .store
            .upsert_conversation(&ConversationSummary {
                conv_id,
                conv_type: ConversationType::Chat,
                title: "Peer".into(),
                current_epoch: 0,
                pinned: false,
                muted: false,
                unread_count: 0,
                last_msg_hlc: hlc,
                last_preview: None,
                updated_at: 1,
            })
            .unwrap();
        client
            .store
            .add_conversation_member(conv_id, peer_id, MemberRole::Member, 0)
            .unwrap();
        let incoming = MessageView {
            msg_id: MessageId([5u8; 16]),
            conv_id,
            sender_id: peer_id,
            hlc_ts: hlc,
            epoch: 0,
            msg_type: blink_core::MsgType::Text,
            reply_to_id: None,
            body: MessageBody::Text {
                text: "hi".into(),
                mentions: vec![],
            },
            state: DeliveryState::Delivered,
            edited_at: None,
            deleted_at: None,
            reactions: std::collections::BTreeMap::new(),
        };
        client.store.insert_message(&incoming, true).unwrap();
        client.store.record_peer_read(conv_id, peer_id, hlc).unwrap();
        let summary = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == conv_id)
            .unwrap();
        assert_eq!(summary.unread_count, 1);
        client.mark_read(conv_id, hlc).unwrap();
        let cleared = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == conv_id)
            .unwrap();
        assert_eq!(cleared.unread_count, 0);
        client.shutdown();
    }

    #[test]
    fn pin_unpin_and_upsert_preserve_state() {
        let (client, _) = start_test_node("PinNode");
        let self_conv = client.self_conversation_id();
        // SelfCluster stays pinned even if unpin is requested.
        let _ = client.set_conversation_pinned(self_conv, false);
        let self_sum = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == self_conv)
            .unwrap();
        assert!(self_sum.pinned);

        let g = client.create_group("Team".into(), vec![]).unwrap();
        assert!(!g.pinned);
        client.set_conversation_pinned(g.conv_id, true).unwrap();
        let pinned = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == g.conv_id)
            .unwrap();
        assert!(pinned.pinned);

        // Even when another pinned conversation receives a newer message and timestamp,
        // SelfCluster ("我的设备") must remain first in the chat list.
        client
            .send_text(g.conv_id, "pinned group newer msg".into(), None, vec![])
            .unwrap();
        let mut newer_pinned = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == g.conv_id)
            .unwrap();
        newer_pinned.updated_at = current_wall_ms() + 60_000;
        client.store.upsert_conversation(&newer_pinned).unwrap();

        let other = client.create_group("Unpinned".into(), vec![]).unwrap();
        client
            .send_text(other.conv_id, "unpinned newer msg".into(), None, vec![])
            .unwrap();

        let ordered = client.list_conversations().unwrap();
        assert_eq!(ordered[0].conv_id, self_conv);
        assert_eq!(ordered[0].conv_type, ConversationType::SelfCluster);
        assert_eq!(ordered[1].conv_id, g.conv_id);
        assert_eq!(ordered[2].conv_id, other.conv_id);

        // Upserting with pinned=false preserves persisted pin state.
        let mut updated = pinned.clone();
        updated.pinned = false;
        updated.title = "Team Renamed".into();
        client.store.upsert_conversation(&updated).unwrap();
        let preserved = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == g.conv_id)
            .unwrap();
        assert!(preserved.pinned);
        assert_eq!(preserved.title, "Team Renamed");

        client.set_conversation_pinned(g.conv_id, false).unwrap();
        let unpinned = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == g.conv_id)
            .unwrap();
        assert!(!unpinned.pinned);
        client.shutdown();
    }

