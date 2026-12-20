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
    fn device_name_override_persists_until_reset() {
        let path = std::env::temp_dir().join(format!("blink-name-{}", uuid::Uuid::now_v7()));
        let mut config = BlinkConfig {
            data_dir: path.to_string_lossy().into_owned(),
            enable_lan_discovery: false,
            ..BlinkConfig::default()
        };
        let adapters = Arc::new(MemoryAdapters::default());
        let client = BlinkClient::start(config.clone(), adapters.clone()).unwrap();
        assert_eq!(client.device_name(), BlinkConfig::system_device_name());
        let id = client.self_device_id();
        assert_eq!(
            client.set_device_name(Some("  工作电脑  ".into())).unwrap(),
            "工作电脑"
        );
        for invalid in [" ".to_owned(), "a\nb".to_owned(), "字".repeat(61)] {
            assert!(client.set_device_name(Some(invalid)).is_err());
        }
        assert_eq!(
            client.store.get_device(id).unwrap().unwrap().nickname,
            "工作电脑"
        );
        client.shutdown();
        drop(client);

        config.device_name = "System B".into();
        let client = BlinkClient::start(config.clone(), adapters.clone()).unwrap();
        assert_eq!(client.device_name(), "工作电脑");
        assert_eq!(client.set_device_name(None).unwrap(), "System B");
        client.shutdown();
        drop(client);

        config.device_name = "System C".into();
        let client = BlinkClient::start(config, adapters).unwrap();
        assert_eq!(client.self_device_id(), id);
        assert_eq!(client.device_name(), "System C");
        client.shutdown();
        drop(client);
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn name_changes_reach_connected_peer_and_direct_chat() {
        let (a, b, _, _) = start_test_pair();
        let id = a.self_device_id();
        wait_for(&b, || {
            b.list_discovered_devices()
                .iter()
                .any(|d| d.device_id == id && d.online)
        });
        let chat = b.open_direct_chat(id).unwrap();
        for (name, expected) in [
            (Some("New name".into()), "New name"),
            (None, "Alice-Desktop"),
        ] {
            a.set_device_name(name).unwrap();
            wait_for(&b, || {
                b.list_discovered_devices()
                    .iter()
                    .any(|d| d.nickname == expected)
            });
            assert!(b
                .list_conversations()
                .unwrap()
                .iter()
                .any(|c| c.conv_id == chat.conv_id && c.title == expected));
        }
        b.expire_peers(current_wall_ms() + PEER_TIMEOUT_MS);
        assert!(b.list_discovered_devices()[0].online);
        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn only_trusted_offline_peers_remain_visible() {
        let (client, _) = start_test_node("local");
        let mut events = client.subscribe_channel();
        let mut peer = client
            .store
            .get_device(client.self_device_id())
            .unwrap()
            .unwrap();
        peer.is_self = false;
        let seen = current_wall_ms();
        peer.last_seen_at = seen;
        for (index, trust) in [
            TrustLevel::Verified,
            TrustLevel::SelfCluster,
            TrustLevel::Unverified,
        ]
        .into_iter()
        .enumerate()
        {
            peer.device_id = DeviceId::from_ed25519_pub(&[index as u8; 32]);
            peer.trust_level = trust;
            client.store.upsert_device(&peer).unwrap();
        }
        let stored = client.list_discovered_devices();
        assert_eq!(stored.len(), 2);
        assert!(stored
            .iter()
            .all(|d| !d.online && d.trust_level != TrustLevel::Unverified));
        peer.online = true;
        client
            .discovered
            .write()
            .insert(peer.device_id, peer.clone());
        client.expire_peers(seen + PEER_TIMEOUT_MS - 1);
        assert_eq!(
            client
                .list_discovered_devices()
                .iter()
                .filter(|d| d.online)
                .count(),
            1
        );
        client.expire_peers(seen + PEER_TIMEOUT_MS);
        assert!(
            matches!(events.try_recv(), Ok(BlinkEvent::DeviceOffline(id)) if id == peer.device_id)
        );
        assert_eq!(client.list_discovered_devices().len(), 2);
        assert!(client.store.get_device(peer.device_id).unwrap().is_some());
        client.expire_peers(seen + PEER_TIMEOUT_MS + 1000);
        assert!(events.try_recv().is_err());
        client.shutdown();
    }

    #[test]
    fn one_way_discovery_restores_the_return_route_for_known_peers() {
        let (desktop, _) = start_test_node("Desktop");
        let (phone, _) = start_test_node("Phone");
        let mut info = desktop
            .store
            .get_device(desktop.self_device_id())
            .unwrap()
            .unwrap();
        info.is_self = false;
        info.trust_level = TrustLevel::Verified;
        phone.store.upsert_device(&info).unwrap();
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, desktop.local_addr().port()));
        phone.net.register_peer_addr(info.device_id, addr);
        info.trust_level = TrustLevel::Unverified;
        info.port = addr.port();
        info.last_ip = Some(addr.ip().to_string());
        info.ed25519_pub = [0; 32];
        info.x25519_pub = [0; 32];
        let mut events = desktop.subscribe_channel();
        desktop.runtime.block_on(async {
            phone
                .handle_net_inbound(NetInbound::PeerDiscovered(info))
                .await;
            tokio::time::timeout(Duration::from_secs(3), async {
                while !matches!(
                    events.recv().await.unwrap(),
                    BlinkEvent::DeviceDiscovered(_)
                ) {}
            })
            .await
            .expect("the known peer did not announce its return route");
        });
        assert_eq!(
            desktop.net.peer_addr(phone.self_device_id()),
            Some(SocketAddr::from((
                Ipv4Addr::LOCALHOST,
                phone.local_addr().port()
            )))
        );
        phone.shutdown();
        desktop.shutdown();
    }

    #[test]
    fn manual_connect_replies_even_if_the_caller_was_already_discovered() {
        let (desktop, _) = start_test_node("Desktop");
        let (phone, _) = start_test_node("Phone");
        let info = phone
            .store
            .get_device(phone.self_device_id())
            .unwrap()
            .unwrap();
        desktop
            .runtime
            .block_on(desktop.handle_net_inbound(NetInbound::PeerDiscovered(info)));

        let mut events = phone.subscribe_channel();
        phone
            .connect_manual_address(&format!("127.0.0.1:{}", desktop.local_addr().port()))
            .unwrap();
        phone.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let BlinkEvent::DeviceDiscovered(peer) = events.recv().await.unwrap() {
                        assert_eq!(peer.device_id, desktop.self_device_id());
                        break;
                    }
                }
            })
            .await
            .expect("no signed heartbeat reply");
        });
        phone.shutdown();
        desktop.shutdown();
    }

    #[test]
    fn wrong_pin_and_cancel_do_not_elevate_either_peer() {
        let (a, b, _, _) = start_test_pair();
        let (aid, bid) = (a.self_device_id(), b.self_device_id());
        let pin = a.start_pairing(bid).unwrap();
        a.confirm_pairing(bid, &pin, true).unwrap();
        wait_for(&b, || b.pending_pairings.lock().contains_key(&aid));
        let wrong = if pin == "000000" { "000001" } else { "000000" };
        b.confirm_pairing(aid, wrong, true).unwrap();
        wait_for(&b, || !b.pending_pairings.lock().contains_key(&aid));
        assert!(a.pending_pairings.lock().is_empty());
        assert_eq!(
            a.store.get_device(bid).unwrap().unwrap().trust_level,
            TrustLevel::Unverified
        );
        assert_eq!(
            b.store.get_device(aid).unwrap().unwrap().trust_level,
            TrustLevel::Unverified
        );
        let pin = a.start_pairing(bid).unwrap();
        wait_for(&b, || b.pending_pairings.lock().contains_key(&aid));
        b.cancel_pairing(aid);
        assert!(b.confirm_pairing(aid, &pin, false).is_err());
        a.cancel_pairing(bid);
        assert!(a.confirm_pairing(bid, &pin, true).is_err());
        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn self_cluster_and_automatic_clipboard_require_consent() {
        let (a, b, aa, bb) = start_test_pair();
        let (aid, bid) = (a.self_device_id(), b.self_device_id());
        for (mutual, trust) in [
            (false, TrustLevel::Verified),
            (true, TrustLevel::SelfCluster),
        ] {
            let pin = a.start_pairing(bid).unwrap();
            if mutual {
                a.confirm_pairing(bid, &pin, true).unwrap();
            }
            wait_for(&b, || b.pending_pairings.lock().contains_key(&aid));
            b.confirm_pairing(aid, &pin, true).unwrap();
            wait_for(&a, || {
                a.store.get_device(bid).unwrap().unwrap().trust_level == trust
                    && b.store.get_device(aid).unwrap().unwrap().trust_level == trust
            });
        }
        aa.set_clipboard("controlled sync");
        b.set_auto_clipboard_sync(true);
        a.push_clipboard(a.self_conversation_id()).unwrap();
        wait_for(&b, || {
            bb.read_clipboard_text().unwrap() == "controlled sync"
        });
        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn regression_no_trust_without_an_active_pairing() {
        let (alice, bob, _, _) = start_test_pair();
        let id = bob.self_device_id();
        assert!(alice.confirm_pairing(id, "123456", true).is_err());
        assert_eq!(
            alice.store.get_device(id).unwrap().unwrap().trust_level,
            TrustLevel::Unverified
        );
    }

    #[test]
    fn spake2_two_way_handshake_verifies_both_peers() {
        let (client_a, client_b, _, _) = start_test_pair();
        let alice_id = client_a.self_device_id();
        let bob_id = client_b.self_device_id();
        let mut rx_a = client_a.subscribe_channel();
        let mut rx_b = client_b.subscribe_channel();

        // Alice initiates pairing -> sends PairingInit to Bob
        let pin = client_a.start_pairing(bob_id).unwrap();

        // Bob receives PairingRequested
        client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Ok(BlinkEvent::PairingRequested { device_id }) = rx_b.recv().await {
                        if device_id == alice_id {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("Bob did not receive PairingInit");
        });

        // Bob confirms with the 6-digit PIN -> sends PairingResponse with confirm_mac
        client_b.confirm_pairing(alice_id, &pin, false).unwrap();

        // Alice verifies confirm_mac and automatically upgrades Bob to Verified
        client_a.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Ok(BlinkEvent::DeviceVerified {
                        device_id,
                        trust_level,
                    }) = rx_a.recv().await
                    {
                        if device_id == bob_id && trust_level == TrustLevel::Verified {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("Alice did not verify Bob via SPAKE2 PairingResponse");
        });

        client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                while !matches!(rx_b.recv().await.unwrap(), BlinkEvent::DeviceVerified { device_id, .. } if device_id == alice_id) {}
            }).await.expect("responder never got the initiator proof");
        });

        assert_eq!(
            client_a
                .store
                .get_device(bob_id)
                .unwrap()
                .unwrap()
                .trust_level,
            TrustLevel::Verified
        );
        assert_eq!(
            client_b
                .store
                .get_device(alice_id)
                .unwrap()
                .unwrap()
                .trust_level,
            TrustLevel::Verified
        );

        client_a.shutdown();
        client_b.shutdown();
    }

    #[test]
    fn qr_one_tap_pairing_connects_undiscovered_peers_and_respects_cancel_or_wrong_pin() {
        let (a, _) = start_test_node("QrHost");
        let (b, _) = start_test_node("QrScanner");
        let (c, _) = start_test_node("QrWrongPin");

        // Confirm neither node knows the other (mDNS is disabled in test_client).
        assert!(a.list_discovered_devices().iter().all(|d| d.device_id != b.self_device_id()));
        assert!(b.list_discovered_devices().iter().all(|d| d.device_id != a.self_device_id()));

        let a_loopback = format!("127.0.0.1:{}", a.local_addr().port());

        // Cancel clears active QR state.
        let cancelled_uri = a
            .create_pairing_qr(Some(a_loopback.clone()), true)
            .unwrap();
        assert!(PairingQrPayload::parse_uri(&cancelled_uri).is_ok());
        a.cancel_pairing_qr();
        assert!(a.active_qr_pairing.lock().is_none());

        // Generate fresh QR URI and one-tap pair from B without manual confirm_pairing.
        let qr_uri = a
            .create_pairing_qr(Some(a_loopback.clone()), true)
            .unwrap();
        let target_id = b.connect_and_pair_via_uri(&qr_uri, true).unwrap();
        assert_eq!(target_id, a.self_device_id());

        let aid = a.self_device_id();
        let bid = b.self_device_id();
        wait_for(&a, || {
            a.store
                .get_device(bid)
                .ok()
                .flatten()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        wait_for(&b, || {
            b.store
                .get_device(aid)
                .ok()
                .flatten()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        // Single-use QR must be cleared once pairing completes.
        assert!(a.active_qr_pairing.lock().is_none());

        // Tampered PIN must fail to elevate trust.
        let fresh_uri = a
            .create_pairing_qr(Some(a_loopback), false)
            .unwrap();
        let mut parsed = PairingQrPayload::parse_uri(&fresh_uri).unwrap();
        parsed.pin = if parsed.pin == "000000" {
            "111111".to_string()
        } else {
            "000000".to_string()
        };
        let bad_uri = parsed.to_uri().unwrap();
        let mut c_rx = c.events_tx.subscribe();
        c.connect_and_pair_via_uri(&bad_uri, false).unwrap();
        c.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if let Ok(BlinkEvent::PairingFailed { device_id }) = c_rx.recv().await {
                        if device_id == aid {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("tampered QR PIN must emit PairingFailed");
        });
        assert!(c
            .store
            .get_device(aid)
            .ok()
            .flatten()
            .is_none_or(|d| d.trust_level == TrustLevel::Unverified));

        a.shutdown();
        b.shutdown();
        c.shutdown();
    }

