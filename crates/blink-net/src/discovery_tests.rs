use super::*;
use crate::discovery::{
    decode_udp_beacon, process_udp_datagram, NetworkSnapshot, UdpBeacon, UDP_DISCOVERY_PORT,
    UDP_REPLY_COOLDOWN,
};
use crate::discovery_net::{
    directed_broadcast_ipv4, is_virtual_or_tun_interface, lan_ipv4, lan_ipv4_for_nics, PhysicalNic,
};
use blink_core::{PlatformOs, PROTOCOL_VERSION};
use std::time::{Duration, Instant};

#[test]
fn mdns_prefers_lan_over_virtual_interfaces() {
    let lan = IpAddr::from([10, 1, 2, 3]);
    let home_lan = IpAddr::from([192, 168, 1, 42]);
    let wsl_virtual = IpAddr::from([172, 24, 160, 1]);
    let vpn = IpAddr::from([198, 18, 0, 1]);
    let v6 = IpAddr::from(std::net::Ipv6Addr::LOCALHOST);
    assert_eq!(lan_ipv4([v6, vpn, lan]), Some(lan));
    assert_eq!(lan_ipv4([lan, vpn, v6]), Some(lan));
    assert_eq!(lan_ipv4([wsl_virtual, lan, home_lan]), Some(home_lan));
    assert_eq!(lan_ipv4([wsl_virtual, home_lan]), Some(home_lan));
    assert_eq!(lan_ipv4([vpn, v6]), None);
    let cgnat = IpAddr::from([100, 100, 1, 2]);
    assert_eq!(lan_ipv4([cgnat, lan]), Some(lan));
    assert_eq!(lan_ipv4([cgnat, vpn, v6]), None);
}

#[test]
fn mdns_prefers_peer_ip_matching_local_physical_subnet() {
    let local_en0 = vec![PhysicalNic {
        name: "en0".into(),
        ip: Ipv4Addr::new(172, 16, 102, 21),
        netmask: Some(Ipv4Addr::new(255, 255, 255, 0)),
        broadcast: Some(Ipv4Addr::new(172, 16, 102, 255)),
    }];
    let peer_addrs = [
        IpAddr::from([198, 18, 0, 1]),
        IpAddr::from([192, 168, 128, 1]),
        IpAddr::from([192, 168, 0, 23]),
        IpAddr::from([172, 16, 102, 55]),
        IpAddr::from([100, 100, 1, 2]),
    ];
    // Even though 192.168.x.x has higher static tier than 172.16.x.x,
    // 172.16.102.55 shares the local en0 /24 subnet and must win.
    assert_eq!(
        lan_ipv4_for_nics(peer_addrs, &local_en0),
        Some(IpAddr::from([172, 16, 102, 55]))
    );
    // Without a matching local subnet, fall back to static RFC1918 priority.
    let other_subnet = [
        IpAddr::from([172, 20, 1, 5]),
        IpAddr::from([192, 168, 31, 10]),
    ];
    assert_eq!(
        lan_ipv4_for_nics(other_subnet, &local_en0),
        Some(IpAddr::from([192, 168, 31, 10]))
    );
}

#[test]
fn directed_subnet_broadcast_calculation() {
    assert_eq!(
        directed_broadcast_ipv4(Ipv4Addr::new(192, 168, 1, 42), Ipv4Addr::new(255, 255, 255, 0)),
        Some(Ipv4Addr::new(192, 168, 1, 255))
    );
    assert_eq!(
        directed_broadcast_ipv4(Ipv4Addr::new(10, 20, 3, 4), Ipv4Addr::new(255, 255, 0, 0)),
        Some(Ipv4Addr::new(10, 20, 255, 255))
    );
    assert_eq!(
        directed_broadcast_ipv4(Ipv4Addr::new(172, 16, 4, 1), Ipv4Addr::new(255, 255, 255, 252)),
        Some(Ipv4Addr::new(172, 16, 4, 3))
    );
    assert_eq!(
        directed_broadcast_ipv4(Ipv4Addr::new(192, 168, 1, 42), Ipv4Addr::new(255, 255, 255, 255)),
        None
    );
    assert_eq!(
        directed_broadcast_ipv4(Ipv4Addr::new(192, 168, 1, 42), Ipv4Addr::new(0, 0, 0, 0)),
        None
    );
    assert_eq!(
        directed_broadcast_ipv4(Ipv4Addr::new(192, 168, 1, 42), Ipv4Addr::new(255, 0, 255, 0)),
        None
    );
}

#[test]
fn virtual_and_tun_interface_classification() {
    let lan_ip = Ipv4Addr::new(192, 168, 1, 50);
    for name in [
        "Ethernet",
        "Ethernet 2",
        "Wi-Fi",
        "WLAN",
        "en0",
        "eth0",
        "wlp2s0",
        "以太网",
        "Intel(R) Wi-Fi 6 AX201",
    ] {
        assert!(
            !is_virtual_or_tun_interface(name, lan_ip),
            "physical interface {name} should not be excluded"
        );
    }

    for name in [
        "Wintun Userspace Tunnel",
        "Clash",
        "Clash Meta",
        "Meta",
        "mihomo",
        "sing-tun",
        "sing-box",
        "utun3",
        "tun0",
        "tap0",
        "wg0",
        "Tailscale",
        "ZeroTier One",
        "zt3j2k4l",
        "vEthernet (WSL)",
        "vEthernet (Default Switch)",
        "Hyper-V Virtual Ethernet Adapter",
        "docker0",
        "VMware Network Adapter VMnet8",
        "bridge0",
        "bridge100",
        "vmenet0",
        "vboxnet0",
        "cni0",
        "lo0",
        "nan0",
        "ham0",
    ] {
        assert!(
            is_virtual_or_tun_interface(name, Ipv4Addr::new(172, 19, 0, 1)),
            "virtual/TUN interface {name} should be excluded"
        );
    }

    assert!(is_virtual_or_tun_interface("Ethernet", Ipv4Addr::new(198, 18, 0, 1)));
    assert!(is_virtual_or_tun_interface("Ethernet", Ipv4Addr::new(198, 19, 255, 1)));
    assert!(is_virtual_or_tun_interface("Ethernet", Ipv4Addr::new(100, 64, 0, 1)));
    assert!(is_virtual_or_tun_interface("Ethernet", Ipv4Addr::new(100, 100, 1, 2)));
    assert!(is_virtual_or_tun_interface("Wi-Fi", Ipv4Addr::new(169, 254, 12, 34)));
}

#[test]
fn network_snapshot_excludes_macos_vm_bridge_and_tun_keeps_real_en0() {
    let macos_ifaces = vec![
        (
            "en0".to_string(),
            IpAddr::V4(Ipv4Addr::new(172, 16, 102, 21)),
            Some(Ipv4Addr::new(255, 255, 255, 0)),
        ),
        (
            "bridge100".to_string(),
            IpAddr::V4(Ipv4Addr::new(192, 168, 128, 1)),
            Some(Ipv4Addr::new(255, 255, 255, 0)),
        ),
        (
            "utun7".to_string(),
            IpAddr::V4(Ipv4Addr::new(198, 18, 0, 1)),
            Some(Ipv4Addr::new(255, 255, 255, 0)),
        ),
        (
            "utun4".to_string(),
            IpAddr::V4(Ipv4Addr::new(192, 168, 0, 23)),
            Some(Ipv4Addr::new(0, 0, 0, 0)),
        ),
    ];
    let snap = NetworkSnapshot::from_entries(macos_ifaces);
    assert_eq!(snap.physical.len(), 1);
    assert_eq!(snap.physical[0].name, "en0");
    assert_eq!(snap.physical[0].ip, Ipv4Addr::new(172, 16, 102, 21));
    assert_eq!(
        snap.physical[0].netmask,
        Some(Ipv4Addr::new(255, 255, 255, 0))
    );
    assert_eq!(
        snap.physical[0].broadcast,
        Some(Ipv4Addr::new(172, 16, 102, 255))
    );
    assert_eq!(snap.excluded.len(), 3);
}

#[test]
fn network_snapshot_separates_physical_and_tun_and_detects_toggle() {
    let base = vec![
        (
            "Wi-Fi".to_string(),
            IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50)),
            Some(Ipv4Addr::new(255, 255, 255, 0)),
        ),
        (
            "Ethernet".to_string(),
            IpAddr::V4(Ipv4Addr::new(10, 0, 0, 20)),
            Some(Ipv4Addr::new(255, 255, 0, 0)),
        ),
        (
            "vEthernet (WSL)".to_string(),
            IpAddr::V4(Ipv4Addr::new(172, 24, 160, 1)),
            Some(Ipv4Addr::new(255, 255, 240, 0)),
        ),
    ];
    let snap_without_tun = NetworkSnapshot::from_entries(base.clone());
    assert_eq!(snap_without_tun.physical.len(), 2);
    assert_eq!(snap_without_tun.physical[0].ip, Ipv4Addr::new(192, 168, 1, 50));
    assert_eq!(
        snap_without_tun.physical[0].broadcast,
        Some(Ipv4Addr::new(192, 168, 1, 255))
    );
    assert_eq!(snap_without_tun.physical[1].ip, Ipv4Addr::new(10, 0, 0, 20));
    assert_eq!(
        snap_without_tun.physical[1].broadcast,
        Some(Ipv4Addr::new(10, 0, 255, 255))
    );
    assert_eq!(snap_without_tun.excluded.len(), 1);

    let mut with_tun = base;
    with_tun.push((
        "Meta".to_string(),
        IpAddr::V4(Ipv4Addr::new(198, 18, 0, 1)),
        Some(Ipv4Addr::new(255, 255, 255, 252)),
    ));
    let snap_with_tun = NetworkSnapshot::from_entries(with_tun);
    assert_eq!(snap_with_tun.physical, snap_without_tun.physical);
    assert_eq!(snap_with_tun.excluded.len(), 2);
    assert_ne!(snap_with_tun, snap_without_tun);
}

#[test]
fn udp_announce_triggers_unicast_reply_without_loop_and_supports_legacy_wire() {
    let pub_a = [31u8; 32];
    let pub_b = [32u8; 32];
    let beacon_a = UdpBeacon {
        did: DeviceId::from_ed25519_pub(&pub_a),
        name: "Peer-A".into(),
        ed25519_pub: pub_a,
        x25519_pub: [41u8; 32],
        os: PlatformOs::Windows,
        quic_port: 50001,
        v: PROTOCOL_VERSION,
        announce: true,
        udp_port: 47901,
    };
    let beacon_b = UdpBeacon {
        did: DeviceId::from_ed25519_pub(&pub_b),
        name: "Peer-B".into(),
        ed25519_pub: pub_b,
        x25519_pub: [42u8; 32],
        os: PlatformOs::MacOs,
        quic_port: 50002,
        v: PROTOCOL_VERSION,
        announce: true,
        udp_port: 47902,
    };

    let (tx_b, mut rx_b) = mpsc::unbounded_channel();
    let sink_b = InboundSink::Unbounded(tx_b);
    let peers_b = RwLock::new(HashMap::new());
    let mut replies_b = HashMap::new();
    let t0 = Instant::now();
    let from_a = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)), 61234);
    let wire_a = bincode::serialize(&beacon_a).unwrap();

    // B receives A's announce -> discovers A and replies unicast to A's declared udp_port.
    let (reply_target, reply_bytes) =
        process_udp_datagram(&wire_a, from_a, &beacon_b, &sink_b, &peers_b, &mut replies_b, t0)
            .expect("announce must produce unicast reply");
    assert_eq!(
        reply_target,
        SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)), 47901)
    );
    assert_eq!(
        peers_b.read().get(&beacon_a.did).copied(),
        Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)), 50001))
    );
    assert!(matches!(rx_b.try_recv(), Ok(NetInbound::PeerDiscovered(_))));

    // Duplicate announce from the same peer within cooldown (e.g. multi-NIC broadcast) is suppressed.
    assert!(
        process_udp_datagram(
            &wire_a,
            from_a,
            &beacon_b,
            &sink_b,
            &peers_b,
            &mut replies_b,
            t0 + Duration::from_millis(500),
        )
        .is_none()
    );
    // After cooldown expires, announce triggers a fresh unicast reply.
    assert!(
        process_udp_datagram(
            &wire_a,
            from_a,
            &beacon_b,
            &sink_b,
            &peers_b,
            &mut replies_b,
            t0 + UDP_REPLY_COOLDOWN + Duration::from_millis(10),
        )
        .is_some()
    );

    let decoded_reply = decode_udp_beacon(&reply_bytes).unwrap();
    assert!(!decoded_reply.announce);
    assert_eq!(decoded_reply.did, beacon_b.did);

    // A receives B's reply (announce: false) -> discovers B and does NOT reply again.
    let (tx_a, mut rx_a) = mpsc::unbounded_channel();
    let peers_a = RwLock::new(HashMap::new());
    let mut replies_a = HashMap::new();
    let from_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)), 47902);
    assert!(
        process_udp_datagram(
            &reply_bytes,
            from_b,
            &beacon_a,
            &InboundSink::Unbounded(tx_a),
            &peers_a,
            &mut replies_a,
            t0,
        )
        .is_none()
    );
    assert!(matches!(rx_a.try_recv(), Ok(NetInbound::PeerDiscovered(_))));

    // Legacy wire payload (missing trailing announce + udp_port) decodes as announce=true.
    let legacy_wire = &wire_a[..wire_a.len() - 3];
    let legacy = decode_udp_beacon(legacy_wire).expect("legacy beacon must decode");
    assert!(legacy.announce);
    assert_eq!(legacy.udp_port, UDP_DISCOVERY_PORT);

    // Fake-IP source must be dropped without poisoning peers or replying.
    let fake_from = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(198, 18, 0, 5)), 47899);
    let (tx_drop, mut rx_drop) = mpsc::unbounded_channel();
    let peers_drop = RwLock::new(HashMap::new());
    let mut replies_drop = HashMap::new();
    assert!(
        process_udp_datagram(
            &wire_a,
            fake_from,
            &beacon_b,
            &InboundSink::Unbounded(tx_drop),
            &peers_drop,
            &mut replies_drop,
            t0,
        )
        .is_none()
    );
    assert!(peers_drop.read().is_empty());
    assert!(rx_drop.try_recv().is_err());
}

#[test]
fn decode_udp_beacon_rejects_oversized_string_length_header() {
    // 32-byte DeviceId followed by a forged u64::MAX length prefix for `name: String`.
    let mut crafted = vec![0x11u8; 32];
    crafted.extend_from_slice(&u64::MAX.to_le_bytes());
    crafted.extend_from_slice(&[0u8; 64]);
    assert!(decode_udp_beacon(&crafted).is_none());
}
