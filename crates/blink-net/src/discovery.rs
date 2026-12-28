//! mDNS (`_blinkim._udp.local.`) and UDP broadcast LAN discovery.

use blink_core::{
    current_wall_ms, BlinkError, BlinkResult, DeviceId, DeviceInfo, PlatformOs, MDNS_SERVICE_TYPE,
    PROTOCOL_VERSION,
};
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use crate::{InboundSink, NetInbound};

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

// QUIC binds to IPv4. A multihomed peer (especially Windows with WSL2/Hyper-V/Docker
// or VPN adapters) may advertise virtual private interfaces alongside its real LAN IP.
fn ipv4_priority(ip: std::net::Ipv4Addr) -> (u8, std::net::Ipv4Addr) {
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

pub(crate) fn advertise_mdns(mdns: &ServiceDaemon, self_info: &DeviceInfo, quic_port: u16) {
    let instance_name = format!("blink-{}", self_info.device_id.short_fingerprint());
    let host_name = format!("{instance_name}.local.");
    let mut props = HashMap::new();
    props.insert("did".to_string(), self_info.device_id.to_hex());
    props.insert("name".to_string(), self_info.nickname.clone());
    props.insert("os".to_string(), self_info.os.as_str().to_string());
    props.insert("port".to_string(), quic_port.to_string());
    props.insert("v".to_string(), PROTOCOL_VERSION.to_string());

    if let Ok(info) = ServiceInfo::new(
        MDNS_SERVICE_TYPE,
        &instance_name,
        &host_name,
        "",
        quic_port,
        Some(props),
    ) {
        let _ = mdns.register(info.enable_addr_auto());
    }
}

pub(crate) fn start_mdns_discovery(
    self_info: &DeviceInfo,
    quic_port: u16,
    inbound_tx: InboundSink,
    peers: Arc<RwLock<HashMap<DeviceId, SocketAddr>>>,
) -> BlinkResult<ServiceDaemon> {
    let mdns = ServiceDaemon::new()
        .map_err(|e| BlinkError::Network(format!("mdns daemon init failed: {e}")))?;
    advertise_mdns(&mdns, self_info, quic_port);
    let receiver = mdns
        .browse(MDNS_SERVICE_TYPE)
        .map_err(|e| BlinkError::Network(format!("mdns browse failed: {e}")))?;
    let self_id = self_info.device_id;

    std::thread::spawn(move || {
        while let Ok(event) = receiver.recv() {
            if let ServiceEvent::ServiceResolved(resolved) = event {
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
                    os: PlatformOs::parse_str(props.get_property_val_str("os").unwrap_or("unknown")),
                    last_ip: Some(ip.to_string()),
                    port,
                    last_seen_at: current_wall_ms(),
                    online: true,
                }));
            }
        }
    });

    Ok(mdns)
}

pub(crate) fn spawn_udp_fallback(
    mut updates: tokio::sync::watch::Receiver<DeviceInfo>,
    quic_port: u16,
    inbound_tx: InboundSink,
    peers: Arc<RwLock<HashMap<DeviceId, SocketAddr>>>,
) {
    tokio::spawn(async move {
        let sock = match tokio::net::UdpSocket::bind("0.0.0.0:47899").await {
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
                    if let Ok(bytes) = bincode::serialize(&beacon) {
                        let _ = sock.send_to(&bytes, "255.255.255.255:47899").await;
                    }
                }
                res = sock.recv_from(&mut buf) => {
                    let Ok((n, from)) = res else {
                        break;
                    };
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
