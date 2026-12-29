//! mDNS (`_blinkim._udp.local.`) and UDP broadcast LAN discovery.

use blink_core::{
    current_wall_ms, BlinkError, BlinkResult, DeviceId, DeviceInfo, PlatformOs, MDNS_SERVICE_TYPE,
    PROTOCOL_VERSION,
};
use if_addrs::IfAddr;
use mdns_sd::{IfKind, ServiceDaemon, ServiceEvent, ServiceInfo};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use crate::{InboundSink, NetInbound};

const UDP_DISCOVERY_PORT: u16 = 47899;

/// Substrings (lowercased) that unambiguously identify TUN, VPN, container, or virtual adapters.
const VIRTUAL_IFACE_SUBSTRINGS: &[&str] = &[
    "wintun", "clash", "mihomo", "sing-box", "singbox", "sing_box", "utun", "tunnel",
    "tailscale", "zerotier", "vethernet", "veth", "wsl", "hyper-v", "hyperv", "docker",
    "vbox", "virtualbox", "vmware", "vmnet", "wireguard", "openvpn", "nordlynx", "mullvad",
    "hamachi", "radmin", "flclash", "v2ray", "xray", "nekobox", "nekoray", "hiddify",
    "npcap", "loopback", "teredo", "isatap", "awdl", "llw", "feth", "anpi", "virbr",
    "podman", "flannel",
];

/// Whole-token or `<prefix><digits>` names (lowercased) for TUN/virtual adapters.
/// Matched on token boundaries so real names like "Ethernet" are never false-positived.
const VIRTUAL_IFACE_TOKENS: &[&str] = &[
    "tun", "tap", "wg", "meta", "sing", "vpn", "bridge", "ppp", "gif", "stf", "lo",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
struct UdpBeacon {
    did: DeviceId,
    name: String,
    ed25519_pub: [u8; 32],
    x25519_pub: [u8; 32],
    os: PlatformOs,
    quic_port: u16,
    v: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PhysicalNic {
    pub(crate) name: String,
    pub(crate) ip: Ipv4Addr,
    pub(crate) broadcast: Option<Ipv4Addr>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ExcludedIface {
    pub(crate) name: String,
    pub(crate) ip: IpAddr,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NetworkSnapshot {
    pub(crate) physical: Vec<PhysicalNic>,
    pub(crate) excluded: Vec<ExcludedIface>,
}

impl NetworkSnapshot {
    pub(crate) fn capture() -> Self {
        let raw = if_addrs::get_if_addrs().unwrap_or_default();
        let entries = raw.into_iter().filter_map(|iface| {
            if iface.is_loopback() {
                return None;
            }
            match iface.addr {
                IfAddr::V4(v4) => Some((iface.name, IpAddr::V4(v4.ip), Some(v4.netmask))),
                IfAddr::V6(v6) => Some((iface.name, IpAddr::V6(v6.ip), None)),
            }
        });
        Self::from_entries(entries)
    }

    pub(crate) fn from_entries(
        entries: impl IntoIterator<Item = (String, IpAddr, Option<Ipv4Addr>)>,
    ) -> Self {
        let mut physical_by_ip: BTreeMap<Ipv4Addr, PhysicalNic> = BTreeMap::new();
        let mut excluded: Vec<ExcludedIface> = Vec::new();

        for (name, ip, netmask) in entries {
            match ip {
                IpAddr::V4(v4) => {
                    if is_virtual_or_tun_interface(&name, v4) {
                        excluded.push(ExcludedIface { name, ip });
                    } else {
                        let broadcast = netmask.and_then(|mask| directed_broadcast_ipv4(v4, mask));
                        physical_by_ip.entry(v4).or_insert(PhysicalNic {
                            name,
                            ip: v4,
                            broadcast,
                        });
                    }
                }
                IpAddr::V6(_) => {
                    excluded.push(ExcludedIface { name, ip });
                }
            }
        }

        let mut physical: Vec<PhysicalNic> = physical_by_ip.into_values().collect();
        physical.sort_by_key(|nic| (ipv4_priority(nic.ip), nic.name.clone()));
        excluded.sort();
        excluded.dedup();
        Self { physical, excluded }
    }

    pub(crate) fn physical_ips(&self) -> Vec<IpAddr> {
        self.physical.iter().map(|n| IpAddr::V4(n.ip)).collect()
    }
}

/// Returns true if the IPv4 address belongs to a non-LAN or proxy TUN range (`198.18.0.0/15`).
pub(crate) fn is_excluded_ipv4(ip: Ipv4Addr) -> bool {
    ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || matches!(ip.octets(), [198, 18 | 19, _, _])
}

/// Returns true if an adapter name looks like a TUN, VPN, or virtual switch interface.
pub(crate) fn is_virtual_or_tun_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if VIRTUAL_IFACE_SUBSTRINGS
        .iter()
        .any(|needle| lower.contains(needle))
    {
        return true;
    }
    if lower.starts_with("br-") || (lower.starts_with("zt") && lower.len() >= 3) {
        return true;
    }
    for token in lower.split(|c: char| !c.is_ascii_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        if VIRTUAL_IFACE_TOKENS.contains(&token) {
            return true;
        }
        for prefix in ["tun", "tap", "wg", "ppp", "gif", "stf"] {
            if let Some(rest) = token.strip_prefix(prefix) {
                if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
                    return true;
                }
            }
        }
    }
    false
}

pub(crate) fn is_virtual_or_tun_interface(name: &str, ip: Ipv4Addr) -> bool {
    is_excluded_ipv4(ip) || is_virtual_or_tun_name(name)
}

/// Compute directed subnet broadcast `(ip & netmask) | !netmask`.
/// Returns `None` for degenerate masks (`0.0.0.0`, `/32`, or non-contiguous masks).
pub(crate) fn directed_broadcast_ipv4(ip: Ipv4Addr, netmask: Ipv4Addr) -> Option<Ipv4Addr> {
    let mask = u32::from(netmask);
    // Reject 0.0.0.0 and 255.255.255.255 (/32 point-to-point/TUN) and non-contiguous masks.
    if mask == 0 || mask == u32::MAX || (!mask).wrapping_add(1).count_ones() != 1 {
        return None;
    }
    let bcast = (u32::from(ip) & mask) | !mask;
    let addr = Ipv4Addr::from(bcast);
    if addr == ip || addr.is_unspecified() {
        return None;
    }
    Some(addr)
}

// QUIC binds to IPv4. A multihomed peer (especially Windows with WSL2/Hyper-V/Docker
// or VPN adapters) may advertise virtual private interfaces alongside its real LAN IP.
fn ipv4_priority(ip: Ipv4Addr) -> (u8, Ipv4Addr) {
    let octets = ip.octets();
    let tier = match octets {
        [192, 168, _, _] => 0,
        [10, _, _, _] => 1,
        [172, 16..=31, _, _] => 2,
        _ if ip.is_link_local() => 4,
        _ => 3,
    };
    (tier, ip)
}

pub(crate) fn lan_ipv4(addresses: impl IntoIterator<Item = IpAddr>) -> Option<IpAddr> {
    addresses
        .into_iter()
        .filter_map(|ip| match ip {
            IpAddr::V4(v4)
                if !v4.is_unspecified()
                    && !v4.is_loopback()
                    && !v4.is_multicast()
                    && !v4.is_broadcast()
                    && !matches!(v4.octets(), [198, 18 | 19, _, _]) =>
            {
                Some(v4)
            }
            _ => None,
        })
        .min_by_key(|ip| ipv4_priority(*ip))
        .map(IpAddr::V4)
}

pub(crate) fn apply_mdns_interface_filter(mdns: &ServiceDaemon, snapshot: &NetworkSnapshot) {
    let physical_ips = snapshot.physical_ips();
    if !physical_ips.is_empty() {
        let _ = mdns.disable_interface(IfKind::All);
        let _ = mdns.enable_interface(physical_ips);
        return;
    }

    let mut disabled = vec![IfKind::IPv6];
    for iface in &snapshot.excluded {
        disabled.push(IfKind::Name(iface.name.clone()));
        disabled.push(IfKind::Addr(iface.ip));
    }
    let _ = mdns.disable_interface(disabled);
}

pub(crate) fn advertise_mdns(
    mdns: &ServiceDaemon,
    self_info: &DeviceInfo,
    quic_port: u16,
    physical_nics: &[PhysicalNic],
) {
    let instance_name = format!("blink-{}", self_info.device_id.short_fingerprint());
    let host_name = format!("{instance_name}.local.");
    let mut props = HashMap::new();
    props.insert("did".to_string(), self_info.device_id.to_hex());
    props.insert("name".to_string(), self_info.nickname.clone());
    props.insert("os".to_string(), self_info.os.as_str().to_string());
    props.insert("port".to_string(), quic_port.to_string());
    props.insert("v".to_string(), PROTOCOL_VERSION.to_string());

    let physical_ips: Vec<IpAddr> = physical_nics.iter().map(|n| IpAddr::V4(n.ip)).collect();
    if physical_ips.is_empty() {
        return;
    }

    if let Ok(info) = ServiceInfo::new(
        MDNS_SERVICE_TYPE,
        &instance_name,
        &host_name,
        &physical_ips[..],
        quic_port,
        Some(props),
    ) {
        let _ = mdns.register(info);
    }
}

fn spawn_mdns_browser(
    mdns: &ServiceDaemon,
    self_id: DeviceId,
    inbound_tx: InboundSink,
    peers: Arc<RwLock<HashMap<DeviceId, SocketAddr>>>,
) -> BlinkResult<()> {
    let receiver = mdns
        .browse(MDNS_SERVICE_TYPE)
        .map_err(|e| BlinkError::Network(format!("mdns browse failed: {e}")))?;

    std::thread::spawn(move || {
        while let Ok(event) = receiver.recv() {
            match event {
                ServiceEvent::SearchStopped(_) => break,
                ServiceEvent::ServiceResolved(resolved) => {
                    let props = resolved.get_properties();
                    let Some(did_hex) = props.get_property_val_str("did") else {
                        continue;
                    };
                    let Ok(did_bytes) = hex::decode(did_hex) else {
                        continue;
                    };
                    let Ok(did) = DeviceId::from_slice(&did_bytes) else {
                        continue;
                    };
                    if did == self_id {
                        continue;
                    }
                    let Some(ip) = lan_ipv4(resolved.get_addresses().iter().copied()) else {
                        continue;
                    };
                    let port = resolved.get_port();
                    let addr = SocketAddr::new(ip, port);
                    peers.write().insert(did, addr);
                    inbound_tx.try_send_discovery(NetInbound::PeerDiscovered(DeviceInfo {
                        device_id: did,
                        nickname: props
                            .get_property_val_str("name")
                            .unwrap_or("BlinkIM Peer")
                            .to_string(),
                        ed25519_pub: [0u8; 32],
                        x25519_pub: [0u8; 32],
                        trust_level: blink_core::TrustLevel::Unverified,
                        is_self: false,
                        os: PlatformOs::parse_str(
                            props.get_property_val_str("os").unwrap_or("unknown"),
                        ),
                        last_ip: Some(ip.to_string()),
                        port,
                        last_seen_at: current_wall_ms(),
                        online: true,
                    }));
                }
                _ => {}
            }
        }
    });

    Ok(())
}

pub(crate) fn start_mdns_discovery(
    self_info: &DeviceInfo,
    quic_port: u16,
    inbound_tx: InboundSink,
    peers: Arc<RwLock<HashMap<DeviceId, SocketAddr>>>,
) -> BlinkResult<(ServiceDaemon, NetworkSnapshot)> {
    let mdns = ServiceDaemon::new()
        .map_err(|e| BlinkError::Network(format!("mdns daemon init failed: {e}")))?;
    let snapshot = NetworkSnapshot::capture();
    apply_mdns_interface_filter(&mdns, &snapshot);
    advertise_mdns(&mdns, self_info, quic_port, &snapshot.physical);
    spawn_mdns_browser(&mdns, self_info.device_id, inbound_tx, peers)?;
    Ok((mdns, snapshot))
}

async fn send_udp_beacons(
    fallback_sock: &tokio::net::UdpSocket,
    bytes: &[u8],
    physical_nics: &[PhysicalNic],
) {
    for nic in physical_nics {
        let Some(broadcast) = nic.broadcast else {
            continue;
        };
        let bind_addr = SocketAddr::new(IpAddr::V4(nic.ip), 0);
        if let Ok(nic_sock) = tokio::net::UdpSocket::bind(bind_addr).await {
            let _ = nic_sock.set_broadcast(true);
            let target = SocketAddr::new(IpAddr::V4(broadcast), UDP_DISCOVERY_PORT);
            let _ = nic_sock.send_to(bytes, target).await;
        }
    }
    // Retain limited broadcast fallback for networks without explicit subnet broadcast.
    let limited = SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), UDP_DISCOVERY_PORT);
    let _ = fallback_sock.send_to(bytes, limited).await;
}

pub(crate) fn spawn_udp_fallback(
    mut updates: tokio::sync::watch::Receiver<DeviceInfo>,
    quic_port: u16,
    inbound_tx: InboundSink,
    peers: Arc<RwLock<HashMap<DeviceId, SocketAddr>>>,
    mdns: Option<ServiceDaemon>,
    initial_snapshot: NetworkSnapshot,
) {
    tokio::spawn(async move {
        let sock = match tokio::net::UdpSocket::bind(("0.0.0.0", UDP_DISCOVERY_PORT)).await {
            Ok(s) => s,
            Err(_) => match tokio::net::UdpSocket::bind("0.0.0.0:0").await {
                Ok(s) => s,
                Err(_) => return,
            },
        };
        let _ = sock.set_broadcast(true);
        let self_info = updates.borrow().clone();
        let mut beacon = UdpBeacon {
            did: self_info.device_id,
            name: self_info.nickname.clone(),
            ed25519_pub: self_info.ed25519_pub,
            x25519_pub: self_info.x25519_pub,
            os: self_info.os,
            quic_port,
            v: PROTOCOL_VERSION,
        };
        let mut last_snapshot = initial_snapshot;
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(8));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut buf = [0u8; 2048];
        loop {
            tokio::select! {
                result = updates.changed() => {
                    if result.is_err() || !updates.borrow().online {
                        break;
                    }
                    beacon.name = updates.borrow().nickname.clone();
                    interval.reset_immediately();
                }
                _ = interval.tick() => {
                    let current = NetworkSnapshot::capture();
                    if current != last_snapshot {
                        tracing::info!(
                            physical_count = current.physical.len(),
                            excluded_count = current.excluded.len(),
                            "network interfaces changed; refreshing mDNS filter and discovery"
                        );
                        if let Some(ref daemon) = mdns {
                            apply_mdns_interface_filter(daemon, &current);
                            advertise_mdns(daemon, &updates.borrow(), quic_port, &current.physical);
                            let _ = daemon.stop_browse(MDNS_SERVICE_TYPE);
                            let _ = spawn_mdns_browser(
                                daemon,
                                self_info.device_id,
                                inbound_tx.clone(),
                                peers.clone(),
                            );
                        }
                        last_snapshot = current;
                    }
                    if let Ok(bytes) = bincode::serialize(&beacon) {
                        send_udp_beacons(&sock, &bytes, &last_snapshot.physical).await;
                    }
                }
                res = sock.recv_from(&mut buf) => {
                    let Ok((n, from)) = res else {
                        break;
                    };
                    if matches!(from.ip(), IpAddr::V4(v4) if is_excluded_ipv4(v4)) {
                        continue;
                    }
                    if let Ok(peer_beacon) = bincode::deserialize::<UdpBeacon>(&buf[..n]) {
                        if peer_beacon.did != self_info.device_id
                            && DeviceId::from_ed25519_pub(&peer_beacon.ed25519_pub) == peer_beacon.did
                        {
                            let addr = SocketAddr::new(from.ip(), peer_beacon.quic_port);
                            peers.write().insert(peer_beacon.did, addr);
                            inbound_tx.try_send_discovery(NetInbound::PeerDiscovered(DeviceInfo {
                                device_id: peer_beacon.did,
                                nickname: peer_beacon.name,
                                ed25519_pub: peer_beacon.ed25519_pub,
                                x25519_pub: peer_beacon.x25519_pub,
                                trust_level: blink_core::TrustLevel::Unverified,
                                is_self: false,
                                os: peer_beacon.os,
                                last_ip: Some(from.ip().to_string()),
                                port: peer_beacon.quic_port,
                                last_seen_at: current_wall_ms(),
                                online: true,
                            }));
                        }
                    }
                }
            }
        }
    });
}
