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
    fn on_network_changed_probes_persisted_trusted_peer_direct_address() {
        let (a, _) = start_test_node("NetProbeA");
        let (b, _) = start_test_node("NetProbeB");
        let a_loopback = format!("127.0.0.1:{}", a.local_addr().port());

        // Pair A and B via QR so both persist last_ip:port + SelfCluster trust in SQLite.
        let qr_uri = a
            .create_pairing_qr(Some(a_loopback), true)
            .unwrap();
        b.connect_and_pair_via_uri(&qr_uri, true).unwrap();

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

        // Clear in-memory discovery caches on both sides to simulate a subnet/network switch.
        a.discovered.write().clear();
        b.discovered.write().clear();

        // on_network_changed on A must probe B using persisted last_ip:port from SQLite.
        a.on_network_changed();
        wait_for(&b, || b.discovered.read().contains_key(&aid));

        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn select_best_lan_ip_skips_vpn_tun_fake_ip_and_prefers_peer_subnet() {
        let interfaces = vec![
            ("lo0".to_string(), IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1))),
            ("utun7".to_string(), IpAddr::V4(Ipv4Addr::new(198, 18, 0, 1))),
            ("utun4".to_string(), IpAddr::V4(Ipv4Addr::new(192, 168, 0, 23))),
            ("bridge100".to_string(), IpAddr::V4(Ipv4Addr::new(192, 168, 128, 1))),
            ("en0".to_string(), IpAddr::V4(Ipv4Addr::new(192, 168, 31, 40))),
        ];
        assert_eq!(
            BlinkClient::select_best_lan_ip(&interfaces, &[]),
            Some(IpAddr::V4(Ipv4Addr::new(192, 168, 31, 40)))
        );

        // When two physical NICs exist, prefer the one on the same /24 as an online peer.
        let dual_nic = vec![
            ("en0".to_string(), IpAddr::V4(Ipv4Addr::new(192, 168, 31, 40))),
            ("en5".to_string(), IpAddr::V4(Ipv4Addr::new(10, 0, 8, 12))),
        ];
        assert_eq!(
            BlinkClient::select_best_lan_ip(&dual_nic, &[IpAddr::V4(Ipv4Addr::new(10, 0, 8, 99))]),
            Some(IpAddr::V4(Ipv4Addr::new(10, 0, 8, 12)))
        );

        // Purely virtual/fake-IP/CGNAT interfaces yield None.
        let virtual_only = vec![
            ("utun7".to_string(), IpAddr::V4(Ipv4Addr::new(198, 18, 0, 1))),
            ("tailscale0".to_string(), IpAddr::V4(Ipv4Addr::new(100, 100, 1, 2))),
            ("docker0".to_string(), IpAddr::V4(Ipv4Addr::new(172, 17, 0, 1))),
        ];
        assert_eq!(BlinkClient::select_best_lan_ip(&virtual_only, &[]), None);
    }

    #[test]
    fn collect_known_probe_addrs_prioritizes_trusted_and_skips_fake_ip() {
        let (node, _) = start_test_node("ProbeFilter");
        let mk_peer = |seed: u8, trust: TrustLevel, ip: &str, port: u16, seen: u64| DeviceInfo {
            device_id: DeviceId::from_ed25519_pub(&[seed; 32]),
            nickname: format!("Peer-{seed}"),
            ed25519_pub: [seed; 32],
            x25519_pub: [seed; 32],
            trust_level: trust,
            is_self: false,
            os: PlatformOs::Linux,
            last_ip: Some(ip.into()),
            port,
            last_seen_at: seen,
            online: false,
        };
        node.store
            .upsert_device(&mk_peer(1, TrustLevel::Unverified, "192.168.1.20", 51001, 200))
            .unwrap();
        node.store
            .upsert_device(&mk_peer(2, TrustLevel::Verified, "192.168.1.30", 51002, 100))
            .unwrap();
        node.store
            .upsert_device(&mk_peer(3, TrustLevel::SelfCluster, "198.18.0.5", 51003, 999))
            .unwrap();
        node.store
            .upsert_device(&mk_peer(4, TrustLevel::Verified, "192.168.1.40", 0, 999))
            .unwrap();
        node.store
            .upsert_device(&mk_peer(5, TrustLevel::Verified, "169.254.10.20", 51005, 999))
            .unwrap();
        node.store
            .upsert_device(&mk_peer(6, TrustLevel::Verified, "fe80::1", 51006, 999))
            .unwrap();

        let addrs = node.collect_known_probe_addrs();
        assert_eq!(
            addrs,
            vec![
                SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 30)), 51002),
                SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)), 51001),
            ]
        );
        node.shutdown();
    }

    #[test]
    fn network_changed_inbound_triggers_direct_probe_of_persisted_peer() {
        let (a, _) = start_test_node("NetEventA");
        let (b, _) = start_test_node("NetEventB");
        let a_loopback = format!("127.0.0.1:{}", a.local_addr().port());
        let qr_uri = a.create_pairing_qr(Some(a_loopback), true).unwrap();
        b.connect_and_pair_via_uri(&qr_uri, true).unwrap();

        let aid = a.self_device_id();
        let bid = b.self_device_id();
        wait_for(&a, || {
            a.store
                .get_device(bid)
                .ok()
                .flatten()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        a.discovered.write().clear();
        b.discovered.write().clear();

        a.runtime.block_on(a.handle_net_inbound(NetInbound::NetworkChanged));
        wait_for(&b, || b.discovered.read().contains_key(&aid));

        a.shutdown();
        b.shutdown();
    }
