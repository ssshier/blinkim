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
    fn group_epoch_survives_restart_and_is_removed_with_the_group() {
        let path = std::env::temp_dir().join(format!("blink-group-{}", uuid::Uuid::now_v7()));
        let config = BlinkConfig {
            data_dir: path.to_string_lossy().into_owned(),
            enable_lan_discovery: false,
            ..BlinkConfig::default()
        };
        let adapters = Arc::new(MemoryAdapters::default());
        let client = BlinkClient::start(config.clone(), adapters.clone()).unwrap();
        let group = client.create_group("restart".into(), vec![]).unwrap();
        let before = client.group_keys.current_epoch(group.conv_id).unwrap();
        client.shutdown();
        drop(client);

        let restored = BlinkClient::start(config, adapters).unwrap();
        assert_eq!(
            restored.group_keys.current_epoch(group.conv_id),
            Some(before)
        );
        restored.delete_conversation(group.conv_id).unwrap();
        assert!(restored.store.load_group_keys().unwrap().is_empty());
        restored.shutdown();
        drop(restored);
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn group_queue_survives_restart_and_tracks_each_recipient() {
        let path = std::env::temp_dir().join(format!("blink-outbox-{}", uuid::Uuid::now_v7()));
        let config = BlinkConfig {
            data_dir: path.to_string_lossy().into_owned(),
            enable_lan_discovery: false,
            ..BlinkConfig::default()
        };
        let adapters = Arc::new(MemoryAdapters::default());
        let a = BlinkClient::start(config.clone(), adapters.clone()).unwrap();
        let (b, _) = start_test_node("B");
        let (c, _) = start_test_node("C");
        connect_pair(&a, &b);
        connect_pair(&a, &c);
        let (bid, cid) = (b.self_device_id(), c.self_device_id());
        let group = a
            .create_group("offline".into(), vec![bid, cid])
            .unwrap()
            .conv_id;
        wait_for(&a, || {
            b.group_keys.current_epoch(group).is_some()
                && c.group_keys.current_epoch(group).is_some()
        });
        a.shutdown();
        drop(a);
        let a = BlinkClient::start(config.clone(), adapters.clone()).unwrap();
        let removed = a.send_text(group, "recalled".into(), None, vec![]).unwrap();
        a.recall_message(removed.msg_id).unwrap();
        adapters.set_clipboard("never replay");
        a.push_clipboard(group).unwrap();
        for i in 0..70 {
            a.send_text(group, format!("batch {i}"), None, vec![])
                .unwrap();
        }
        a.shutdown();
        drop(a);
        let a = BlinkClient::start(config, adapters).unwrap();
        assert_eq!(a.store.pending_for(bid, 0, 100).unwrap().len(), 70);
        connect_pair(&a, &b);
        wait_for(&a, || a.store.pending_for(bid, 0, 1).unwrap().is_empty());
        assert_eq!(a.store.pending_for(cid, 0, 100).unwrap().len(), 70);
        assert_eq!(
            a.list_messages(group, None, 1).unwrap()[0].state,
            DeliveryState::Sent
        );
        connect_pair(&a, &c);
        wait_for(&a, || a.store.pending_for(cid, 0, 1).unwrap().is_empty());
        assert_eq!(
            a.list_messages(group, None, 1).unwrap()[0].state,
            DeliveryState::Delivered
        );
        assert_eq!(b.list_messages(group, None, 100).unwrap().len(), 70);
        assert_eq!(c.list_messages(group, None, 100).unwrap().len(), 70);
        a.shutdown();
        b.shutdown();
        c.shutdown();
        drop(a);
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn group_epoch_distribution_and_gossip_sync() {
        let (client_a, client_b, _, _) = start_test_pair();
        let bob_id = client_b.self_device_id();
        let alice_id = client_a.self_device_id();
        let mut rx_b = client_b.subscribe_channel();

        // Alice creates an encrypted Group and distributes Epoch 1 key to Bob
        let group = client_a
            .create_group("LAN Core Team".into(), vec![bob_id])
            .unwrap();

        // Wait until Bob receives GroupKeyDist
        client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Ok(BlinkEvent::ConversationUpdated(c)) = rx_b.recv().await {
                        if c.conv_id == group.conv_id {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("Bob did not receive GroupKeyDist");
        });

        // Insert a message locally on Alice (simulating offline send while Bob was away)
        let offline_msg = MessageView {
            msg_id: MessageId::new(),
            conv_id: group.conv_id,
            sender_id: alice_id,
            hlc_ts: client_a.clock.now(),
            epoch: 1,
            msg_type: blink_core::MsgType::Text,
            reply_to_id: None,
            body: MessageBody::Text {
                text: "Offline group catchup via Gossip".into(),
                mentions: vec![],
            },
            state: DeliveryState::Sent,
            edited_at: None,
            deleted_at: None,
            reactions: BTreeMap::new(),
        };
        client_a.store.insert_message(&offline_msg, false).unwrap();

        // Bob reconnects and triggers SyncHello -> MissingEvents
        client_b.request_sync(alice_id, group.conv_id).unwrap();
        let synced = client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Ok(BlinkEvent::MessageReceived(m)) = rx_b.recv().await {
                        if m.msg_id == offline_msg.msg_id {
                            return m;
                        }
                    }
                }
            })
            .await
            .expect("Gossip catchup failed")
        });
        assert_eq!(synced.body.plain_text(), "Offline group catchup via Gossip");

        client_a.shutdown();
        client_b.shutdown();
    }

    #[test]
    fn group_member_removal_rotate_and_forward_text() {
        let (client, _) = start_test_node("GroupNode");
        let peer_id = DeviceId([9u8; 32]);
        let g = client.create_group("Ops".into(), vec![]).unwrap();
        client
            .store
            .add_conversation_member(g.conv_id, peer_id, MemberRole::Member, 1)
            .unwrap();
        assert!(client
            .list_conversation_members(g.conv_id)
            .unwrap()
            .contains(&peer_id));

        let remaining = client.remove_group_member(g.conv_id, peer_id).unwrap();
        assert!(!remaining.contains(&peer_id));
        let epoch_after_remove = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == g.conv_id)
            .unwrap()
            .current_epoch;
        assert!(epoch_after_remove > g.current_epoch);
        assert!(!client
            .list_conversation_members(g.conv_id)
            .unwrap()
            .contains(&peer_id));

        let epoch_after_rotate = client.rotate_group_key(g.conv_id).unwrap();
        assert!(epoch_after_rotate > epoch_after_remove);

        let sent = client
            .send_text(g.conv_id, "deploy ok".into(), None, vec![])
            .unwrap();
        let target = client.self_conversation_id();
        client.forward_message(sent.msg_id, target).unwrap();
        let target_msgs = client.list_messages(target, None, 20).unwrap();
        assert!(target_msgs.iter().any(|m| match &m.body {
            MessageBody::Text { text, .. } => text == "deploy ok",
            _ => false,
        }));

        client.leave_group(g.conv_id).unwrap();
        assert!(!client
            .list_conversations()
            .unwrap()
            .iter()
            .any(|c| c.conv_id == g.conv_id));
        client.shutdown();
    }

    #[test]
    fn cross_lan_group_invite_auto_upgrades_offline_peer_and_blocks_removed() {
        let base_dir = std::env::temp_dir().join(format!("blink-cross-lan-{}", uuid::Uuid::now_v7()));
        let pc1_dir = base_dir.join("pc1");
        let app_dir = base_dir.join("app");
        let pc2_dir = base_dir.join("pc2");
        let pc1_adapt = Arc::new(MemoryAdapters::default());
        let app_adapt = Arc::new(MemoryAdapters::default());
        let pc2_adapt = Arc::new(MemoryAdapters::default());

        let pc1_cfg = BlinkConfig {
            data_dir: pc1_dir.to_string_lossy().into_owned(),
            device_name: "PC1".into(),
            listen_port: 0,
            auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
            enable_lan_discovery: false,
        };
        let app_cfg = BlinkConfig {
            data_dir: app_dir.to_string_lossy().into_owned(),
            device_name: "App".into(),
            listen_port: 0,
            auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
            enable_lan_discovery: false,
        };
        let pc2_cfg = BlinkConfig {
            data_dir: pc2_dir.to_string_lossy().into_owned(),
            device_name: "PC2".into(),
            listen_port: 0,
            auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
            enable_lan_discovery: false,
        };

        let pc1 = BlinkClient::start(pc1_cfg.clone(), pc1_adapt.clone()).unwrap();
        let app = BlinkClient::start(app_cfg.clone(), app_adapt.clone()).unwrap();
        connect_pair(&pc1, &app);
        let pc1_id = pc1.self_device_id();
        let app_id = app.self_device_id();

        wait_for(&app, || {
            app.list_discovered_devices()
                .iter()
                .any(|d| d.device_id == pc1_id && d.online)
        });
        wait_for(&pc1, || {
            pc1.list_discovered_devices()
                .iter()
                .any(|d| d.device_id == app_id && d.online)
        });

        // 1. LAN 1: PC1 and App create group at Epoch 1
        let group = pc1.create_group("Cross-LAN Team".into(), vec![app_id]).unwrap();
        wait_for(&app, || {
            app.list_conversations()
                .unwrap()
                .iter()
                .any(|c| c.conv_id == group.conv_id && c.current_epoch == 1)
        });

        // 2. PC1 goes offline (App moves to LAN 2)
        pc1.shutdown();
        drop(pc1);

        let pc2 = BlinkClient::start(pc2_cfg.clone(), pc2_adapt.clone()).unwrap();
        let pc2_id = pc2.self_device_id();
        connect_pair(&app, &pc2);
        wait_for(&app, || {
            app.list_discovered_devices()
                .iter()
                .any(|d| d.device_id == pc2_id && d.online)
        });

        // App invites PC2 in LAN 2 -> rotates to Epoch 2, queues PC1 offline
        app.invite_to_group(group.conv_id, vec![pc2_id]).unwrap();
        wait_for(&pc2, || {
            pc2.list_conversations()
                .unwrap()
                .iter()
                .any(|c| c.conv_id == group.conv_id && c.current_epoch == 2)
        });

        // App sends a message at Epoch 2 while PC1 is offline, then App restarts (e.g. app update)
        let msg_app_ep2 = app
            .send_text(group.conv_id, "Epoch 2 from App".into(), None, vec![])
            .unwrap();
        wait_for(&pc2, || {
            pc2.list_messages(group.conv_id, None, 20)
                .unwrap()
                .iter()
                .any(|m| m.msg_id == msg_app_ep2.msg_id)
        });
        app.shutdown();
        drop(app);

        // 3. Both App and PC1 restart and reconnect on LAN 1
        let app = BlinkClient::start(app_cfg, app_adapt).unwrap();
        let pc1 = BlinkClient::start(pc1_cfg, pc1_adapt).unwrap();
        // PC1 sends a message while still at Epoch 1 before upgrading
        let msg_pc1_ep1 = pc1
            .send_text(group.conv_id, "Epoch 1 from PC1".into(), None, vec![])
            .unwrap();
        connect_pair(&pc1, &app);

        // PC1 must auto-upgrade to Epoch 2 and receive App's Epoch 2 message
        wait_for(&pc1, || {
            pc1.list_conversations()
                .unwrap()
                .iter()
                .any(|c| c.conv_id == group.conv_id && c.current_epoch == 2)
                && pc1
                    .list_messages(group.conv_id, None, 20)
                    .unwrap()
                    .iter()
                    .any(|m| m.msg_id == msg_app_ep2.msg_id)
        });
        // App must still decrypt PC1's queued Epoch 1 message even after restart!
        wait_for(&app, || {
            app.list_messages(group.conv_id, None, 20)
                .unwrap()
                .iter()
                .any(|m| m.msg_id == msg_pc1_ep1.msg_id)
        });

        // PC1 now sends at Epoch 2
        let msg_pc1_ep2 = pc1
            .send_text(group.conv_id, "Epoch 2 from PC1".into(), None, vec![])
            .unwrap();
        assert_eq!(msg_pc1_ep2.epoch, 2);
        wait_for(&app, || {
            app.list_messages(group.conv_id, None, 20)
                .unwrap()
                .iter()
                .any(|m| m.msg_id == msg_pc1_ep2.msg_id)
        });

        // 4. Security: removed member cannot request or receive Epoch 3 keys
        app.remove_group_member(group.conv_id, pc2_id).unwrap();
        connect_pair(&app, &pc2);
        let req_payload = group_key_sync_req_signing_bytes(&group.conv_id, &pc2_id, 2);
        let req_sig = pc2.identity.sign(&req_payload).to_vec();
        let app_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), app.local_addr().port());
        pc2.runtime.block_on(async {
            let _ = pc2
                .net
                .send_control(
                    app_addr,
                    &ControlFrame::GroupKeySyncRequest {
                        conv_id: group.conv_id,
                        sender_id: pc2_id,
                        have_epoch: 2,
                        signature: req_sig,
                    },
                )
                .await;
        });
        std::thread::sleep(Duration::from_millis(250));
        assert_ne!(
            pc2.group_keys.current_epoch(group.conv_id).map(|(e, _)| e),
            Some(3),
            "removed member must never receive rotated Epoch 3 key"
        );

        pc1.shutdown();
        app.shutdown();
        pc2.shutdown();
        let _ = std::fs::remove_dir_all(base_dir);
    }

