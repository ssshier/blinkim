//! mDNS (`_blinkim._udp.local.`) and UDP broadcast LAN discovery.

use blink_core::{
    current_wall_ms, BlinkError, BlinkResult, DeviceId, DeviceInfo, PlatformOs, MDNS_SERVICE_TYPE,
    PROTOCOL_VERSION,
};
use mdns_sd::{IfKind, ServiceDaemon, ServiceEvent, ServiceInfo};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) const UDP_REPLY_COOLDOWN: Duration = Duration::from_secs(2);
const MAX_REPLY_TRACKED_PEERS: usize = 256;

pub(crate) use crate::discovery_net::{
    decode_udp_beacon, is_excluded_ipv4, lan_ipv4_for_nics, NetworkSnapshot, PhysicalNic,
    UdpBeacon, UDP_DISCOVERY_PORT,
};
use crate::{InboundSink, NetInbound, PeerConnection};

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
    local_nics: Arc<RwLock<Vec<PhysicalNic>>>,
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
                    let Some(ip) =
                        lan_ipv4_for_nics(resolved.get_addresses().iter().copied(), &local_nics.read())
                    else {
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
    local_nics: Arc<RwLock<Vec<PhysicalNic>>>,
) -> BlinkResult<(ServiceDaemon, NetworkSnapshot)> {
    let mdns = ServiceDaemon::new()
        .map_err(|e| BlinkError::Network(format!("mdns daemon init failed: {e}")))?;
    let snapshot = NetworkSnapshot::capture();
    *local_nics.write() = snapshot.physical.clone();
    apply_mdns_interface_filter(&mdns, &snapshot);
    advertise_mdns(&mdns, self_info, quic_port, &snapshot.physical);
    spawn_mdns_browser(&mdns, self_info.device_id, inbound_tx, peers, local_nics)?;
    Ok((mdns, snapshot))
}

pub(crate) fn evict_cached_connections(
    connections: &RwLock<HashMap<SocketAddr, PeerConnection>>,
    active_routes: &RwLock<HashMap<DeviceId, SocketAddr>>,
) {
    let stale: Vec<PeerConnection> = connections.write().drain().map(|(_, v)| v).collect();
    active_routes.write().clear();
    for entry in stale {
        entry.conn.close(0u32.into(), b"network changed");
    }
}

async fn bind_udp_discovery_socket() -> Option<tokio::net::UdpSocket> {
    let sock = match tokio::net::UdpSocket::bind(("0.0.0.0", UDP_DISCOVERY_PORT)).await {
        Ok(s) => s,
        Err(_) => tokio::net::UdpSocket::bind("0.0.0.0:0").await.ok()?,
    };
    let _ = sock.set_broadcast(true);
    Some(sock)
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

/// Process one inbound UDP discovery datagram.
/// Returns `Some((reply_target, reply_bytes))` when an immediate unicast reply (`announce: false`)
/// should be sent back to the announcing peer (rate-limited per peer via `last_reply_at`).
pub(crate) fn process_udp_datagram(
    datagram: &[u8],
    from: SocketAddr,
    local_beacon: &UdpBeacon,
    inbound_tx: &InboundSink,
    peers: &RwLock<HashMap<DeviceId, SocketAddr>>,
    last_reply_at: &mut HashMap<DeviceId, Instant>,
    now: Instant,
) -> Option<(SocketAddr, Vec<u8>)> {
    if matches!(from.ip(), IpAddr::V4(v4) if is_excluded_ipv4(v4)) {
        return None;
    }
    let peer_beacon = decode_udp_beacon(datagram)?;
    if peer_beacon.did == local_beacon.did
        || DeviceId::from_ed25519_pub(&peer_beacon.ed25519_pub) != peer_beacon.did
    {
        return None;
    }

    let addr = SocketAddr::new(from.ip(), peer_beacon.quic_port);
    peers.write().insert(peer_beacon.did, addr);
    inbound_tx.try_send_discovery(NetInbound::PeerDiscovered(DeviceInfo {
        device_id: peer_beacon.did,
        nickname: peer_beacon.name.clone(),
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

    if !peer_beacon.announce {
        return None;
    }
    if last_reply_at
        .get(&peer_beacon.did)
        .is_some_and(|prev| now.saturating_duration_since(*prev) < UDP_REPLY_COOLDOWN)
    {
        return None;
    }
    if last_reply_at.len() >= MAX_REPLY_TRACKED_PEERS {
        last_reply_at.retain(|_, prev| now.saturating_duration_since(*prev) < UDP_REPLY_COOLDOWN);
        if last_reply_at.len() >= MAX_REPLY_TRACKED_PEERS {
            last_reply_at.clear();
        }
    }
    last_reply_at.insert(peer_beacon.did, now);
    let reply_target = SocketAddr::new(from.ip(), peer_beacon.reply_port());
    let reply_bytes = bincode::serialize(&local_beacon.as_reply()).ok()?;
    Some((reply_target, reply_bytes))
}

pub(crate) struct UdpFallbackContext {
    pub(crate) updates: tokio::sync::watch::Receiver<DeviceInfo>,
    pub(crate) quic_port: u16,
    pub(crate) inbound_tx: InboundSink,
    pub(crate) peers: Arc<RwLock<HashMap<DeviceId, SocketAddr>>>,
    pub(crate) connections: Arc<RwLock<HashMap<SocketAddr, PeerConnection>>>,
    pub(crate) active_routes: Arc<RwLock<HashMap<DeviceId, SocketAddr>>>,
    pub(crate) local_nics: Arc<RwLock<Vec<PhysicalNic>>>,
    pub(crate) mdns: Option<ServiceDaemon>,
    pub(crate) initial_snapshot: NetworkSnapshot,
}

pub(crate) fn spawn_udp_fallback(ctx: UdpFallbackContext) {
    let UdpFallbackContext {
        mut updates,
        quic_port,
        inbound_tx,
        peers,
        connections,
        active_routes,
        local_nics,
        mdns,
        initial_snapshot,
    } = ctx;
    tokio::spawn(async move {
        let Some(mut sock) = bind_udp_discovery_socket().await else {
            return;
        };
        let local_udp_port = sock
            .local_addr()
            .map(|addr| addr.port())
            .unwrap_or(UDP_DISCOVERY_PORT);
        let self_info = updates.borrow().clone();
        let mut beacon = UdpBeacon {
            did: self_info.device_id,
            name: self_info.nickname.clone(),
            ed25519_pub: self_info.ed25519_pub,
            x25519_pub: self_info.x25519_pub,
            os: self_info.os,
            quic_port,
            v: PROTOCOL_VERSION,
            announce: true,
            udp_port: local_udp_port,
        };
        let mut last_snapshot = initial_snapshot;
        let mut last_reply_at: HashMap<DeviceId, Instant> = HashMap::new();
        let mut interval = tokio::time::interval(Duration::from_secs(8));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut buf = [0u8; 2048];
        loop {
            tokio::select! {
                result = updates.changed() => {
                    if result.is_err() || !updates.borrow().online {
                        break;
                    }
                    let info = updates.borrow().clone();
                    beacon.name = info.nickname;
                    if info.port > 0 {
                        beacon.quic_port = info.port;
                    }
                    interval.reset_immediately();
                }
                _ = interval.tick() => {
                    let current = NetworkSnapshot::capture();
                    if current != last_snapshot {
                        let physical_changed = current.physical != last_snapshot.physical;
                        tracing::info!(
                            physical_count = current.physical.len(),
                            excluded_count = current.excluded.len(),
                            physical_changed,
                            "network interfaces changed; refreshing mDNS filter and discovery"
                        );
                        *local_nics.write() = current.physical.clone();
                        if physical_changed {
                            evict_cached_connections(&connections, &active_routes);
                        }
                        if let Some(ref daemon) = mdns {
                            apply_mdns_interface_filter(daemon, &current);
                            advertise_mdns(daemon, &updates.borrow(), beacon.quic_port, &current.physical);
                            let _ = daemon.stop_browse(MDNS_SERVICE_TYPE);
                            let _ = spawn_mdns_browser(
                                daemon,
                                self_info.device_id,
                                inbound_tx.clone(),
                                peers.clone(),
                                local_nics.clone(),
                            );
                        }
                        last_snapshot = current;
                        inbound_tx.try_send_discovery(NetInbound::NetworkChanged);
                    }
                    if let Ok(bytes) = bincode::serialize(&beacon) {
                        send_udp_beacons(&sock, &bytes, &last_snapshot.physical).await;
                    }
                }
                res = sock.recv_from(&mut buf) => {
                    match res {
                        Ok((n, from)) => {
                            if let Some((reply_target, reply_bytes)) = process_udp_datagram(
                                &buf[..n],
                                from,
                                &beacon,
                                &inbound_tx,
                                &peers,
                                &mut last_reply_at,
                                Instant::now(),
                            ) {
                                let _ = sock.send_to(&reply_bytes, reply_target).await;
                            }
                        }
                        Err(err) => {
                            if !updates.borrow().online {
                                break;
                            }
                            tracing::debug!(error = %err, "udp discovery recv failed; rebinding socket");
                            tokio::time::sleep(Duration::from_millis(500)).await;
                            if !updates.borrow().online {
                                break;
                            }
                            if let Some(fresh) = bind_udp_discovery_socket().await {
                                beacon.udp_port = fresh
                                    .local_addr()
                                    .map(|addr| addr.port())
                                    .unwrap_or(UDP_DISCOVERY_PORT);
                                sock = fresh;
                            }
                        }
                    }
                }
            }
        }
    });
}
