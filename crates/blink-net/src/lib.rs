//! `blink-net`: mDNS (`_blinkim._udp.local.`) + UDP broadcast LAN discovery
//! and QUIC single-connection 3-stream multiplexing (Control / Message / Blob).

use blink_core::{
    current_wall_ms, BlinkError, BlinkResult, BlobFrame, ControlFrame, DeviceId, DeviceInfo,
    EncryptedMessageEnvelope, PlatformOs, MDNS_SERVICE_TYPE, PROTOCOL_VERSION,
};
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use parking_lot::RwLock;
use quinn::{ClientConfig, Connection, Endpoint, ServerConfig};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use tokio::sync::mpsc;

/// Stream multiplexer discriminant written as the first byte of each QUIC bi/uni stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum StreamKind {
    Control = 1,
    MessageAndClipboard = 2,
    BlobTransfer = 3,
}

impl StreamKind {
    pub fn from_byte(b: u8) -> BlinkResult<Self> {
        match b {
            1 => Ok(Self::Control),
            2 => Ok(Self::MessageAndClipboard),
            3 => Ok(Self::BlobTransfer),
            _ => Err(BlinkError::Network(format!("unknown stream kind: {b}"))),
        }
    }
}

#[derive(Clone, Debug)]
pub enum NetInbound {
    PeerDiscovered(DeviceInfo),
    Control {
        peer_addr: SocketAddr,
        frame: ControlFrame,
    },
    Message {
        peer_addr: SocketAddr,
        envelope: EncryptedMessageEnvelope,
    },
    Blob {
        peer_addr: SocketAddr,
        frame: BlobFrame,
    },
}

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

struct PeerConnection {
    conn: Connection,
    heartbeat_peer: Option<DeviceId>,
}

impl From<Connection> for PeerConnection {
    fn from(conn: Connection) -> Self {
        Self {
            conn,
            heartbeat_peer: None,
        }
    }
}

/// QUIC transport + LAN discovery node.
pub struct BlinkNetNode {
    endpoint: Endpoint,
    local_addr: SocketAddr,
    peers: Arc<RwLock<HashMap<DeviceId, SocketAddr>>>,
    connections: Arc<RwLock<HashMap<SocketAddr, PeerConnection>>>,
    active_routes: RwLock<HashMap<DeviceId, SocketAddr>>,
    connect_lock: Arc<tokio::sync::Mutex<()>>,
    inbound_tx: mpsc::UnboundedSender<NetInbound>,
    mdns: Option<ServiceDaemon>,
    local_info: tokio::sync::watch::Sender<DeviceInfo>,
}

impl BlinkNetNode {
    pub fn start(
        bind_port: u16,
        self_info: DeviceInfo,
        inbound_tx: mpsc::UnboundedSender<NetInbound>,
        enable_lan_discovery: bool,
    ) -> BlinkResult<Arc<Self>> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let (server_cfg, client_cfg) = build_quic_configs(&self_info.device_id)?;
        let bind_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), bind_port);
        let mut endpoint = Endpoint::server(server_cfg, bind_addr)
            .map_err(|e| BlinkError::Network(format!("quic bind failed: {e}")))?;
        endpoint.set_default_client_config(client_cfg);
        let local_addr = endpoint
            .local_addr()
            .map_err(|e| BlinkError::Network(format!("local_addr failed: {e}")))?;

        let peers = Arc::new(RwLock::new(HashMap::new()));
        let connections = Arc::new(RwLock::new(HashMap::new()));

        let mdns = if enable_lan_discovery {
            start_mdns_discovery(&self_info, local_addr.port(), inbound_tx.clone(), peers.clone()).ok()
        } else {
            None
        };

        let (local_info, updates) = tokio::sync::watch::channel(self_info);
        let node = Arc::new(Self {
            local_info,
            endpoint: endpoint.clone(),
            local_addr,
            peers: peers.clone(),
            connections: connections.clone(),
            active_routes: RwLock::new(HashMap::new()),
            connect_lock: Arc::new(tokio::sync::Mutex::new(())),
            inbound_tx: inbound_tx.clone(),
            mdns,
        });

        // Spawn QUIC accept loop
        let tx_accept = inbound_tx.clone();
        let conns_accept = connections.clone();
        tokio::spawn(async move {
            while let Some(incoming) = endpoint.accept().await {
                let tx_conn = tx_accept.clone();
                let conns_inner = conns_accept.clone();
                tokio::spawn(async move {
                    if let Ok(conn) = incoming.await {
                        let remote = conn.remote_address();
                        conns_inner.write().insert(remote, conn.clone().into());
                        spawn_stream_reader(conn, tx_conn);
                    }
                });
            }
        });

        // Optional UDP broadcast fallback beacon
        if enable_lan_discovery {
            spawn_udp_fallback(updates, local_addr.port(), inbound_tx, peers);
        }

        Ok(node)
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    pub fn device_name(&self) -> String {
        self.local_info.borrow().nickname.clone()
    }

    pub fn set_device_name(&self, name: String) {
        self.local_info.send_modify(|info| info.nickname = name);
        if let Some(mdns) = &self.mdns {
            advertise_mdns(mdns, &self.local_info.borrow(), self.local_addr.port());
        }
    }

    pub fn register_peer_addr(&self, device_id: DeviceId, addr: SocketAddr) {
        self.peers.write().insert(device_id, addr);
    }

    pub fn peer_addr(&self, device_id: DeviceId) -> Option<SocketAddr> {
        // A NAT can translate the advertised UDP port. Prefer the live QUIC route
        // even when periodic discovery refreshes the advertised address.
        if let Some(addr) = self.active_routes.read().get(&device_id).copied() {
            if self.connections.read().get(&addr).is_some_and(|entry| {
                entry.heartbeat_peer == Some(device_id) && entry.conn.close_reason().is_none()
            }) {
                return Some(addr);
            }
        }
        self.peers.read().get(&device_id).copied()
    }

    /// Called after signature verification. Reply only once per connection so
    /// reciprocal heartbeats cannot trigger an endless exchange.
    pub fn register_heartbeat(&self, device_id: DeviceId, remote: SocketAddr) -> bool {
        {
            let mut connections = self.connections.write();
            let Some(entry) = connections.get_mut(&remote) else {
                return false;
            };
            if entry.heartbeat_peer.is_some() || entry.conn.close_reason().is_some() {
                return false;
            }
            entry.heartbeat_peer = Some(device_id);
        }
        self.active_routes.write().insert(device_id, remote);
        true
    }

    pub fn connected_peer(&self, addr: SocketAddr) -> Option<DeviceId> {
        self.connections.read().get(&addr)
            .filter(|entry| entry.conn.close_reason().is_none())
            .and_then(|entry| entry.heartbeat_peer)
    }

    fn live_connection(&self, addr: SocketAddr) -> Option<Connection> {
        self.connections
            .read()
            .get(&addr)
            .filter(|entry| entry.conn.close_reason().is_none())
            .map(|entry| entry.conn.clone())
    }

    async fn get_or_connect(&self, addr: SocketAddr) -> BlinkResult<Connection> {
        if let Some(conn) = self.live_connection(addr) {
            return Ok(conn);
        }
        let _guard = self.connect_lock.lock().await;
        if let Some(conn) = self.live_connection(addr) {
            return Ok(conn);
        }
        let connecting = self
            .endpoint
            .connect(addr, "blinkim.local")
            .map_err(|e| BlinkError::Network(format!("quic connect init failed: {e}")))?;
        let conn = tokio::time::timeout(std::time::Duration::from_secs(5), connecting)
            .await
            .map_err(|_| BlinkError::Network("quic handshake timed out".into()))?
            .map_err(|e| BlinkError::Network(format!("quic handshake failed: {e}")))?;
        self.connections.write().insert(addr, conn.clone().into());
        spawn_stream_reader(conn.clone(), self.inbound_tx.clone());
        Ok(conn)
    }

    async fn write_frame(conn: &Connection, frame: &[u8]) -> BlinkResult<()> {
        let mut send = conn
            .open_uni()
            .await
            .map_err(|e| BlinkError::Network(format!("open_uni failed: {e}")))?;
        send.write_all(frame)
            .await
            .map_err(|e| BlinkError::Network(format!("quic write failed: {e}")))?;
        send.finish()
            .map_err(|e| BlinkError::Network(format!("quic finish failed: {e}")))?;
        Ok(())
    }

    async fn send_typed<T: Serialize>(
        &self,
        addr: SocketAddr,
        kind: StreamKind,
        payload: &T,
    ) -> BlinkResult<()> {
        let body = bincode::serialize(payload)
            .map_err(|e| BlinkError::Network(format!("bincode serialize failed: {e}")))?;
        let mut frame = Vec::with_capacity(5 + body.len());
        frame.push(kind as u8);
        frame.extend_from_slice(&(body.len() as u32).to_be_bytes());
        frame.extend_from_slice(&body);

        let conn = self.get_or_connect(addr).await?;
        if Self::write_frame(&conn, &frame).await.is_ok() {
            return Ok(());
        }
        // Evict stale/half-open connection and reconnect once immediately
        {
            let mut conns = self.connections.write();
            if conns
                .get(&addr)
                .is_some_and(|e| e.conn.stable_id() == conn.stable_id())
            {
                conns.remove(&addr);
            }
        }
        let fresh = self.get_or_connect(addr).await?;
        Self::write_frame(&fresh, &frame).await
    }

    pub async fn send_control(&self, addr: SocketAddr, frame: &ControlFrame) -> BlinkResult<()> {
        self.send_typed(addr, StreamKind::Control, frame).await
    }

    pub async fn send_message(
        &self,
        addr: SocketAddr,
        envelope: &EncryptedMessageEnvelope,
    ) -> BlinkResult<()> {
        self.send_typed(addr, StreamKind::MessageAndClipboard, envelope)
            .await
    }

    pub async fn send_blob(&self, addr: SocketAddr, frame: &BlobFrame) -> BlinkResult<()> {
        self.send_typed(addr, StreamKind::BlobTransfer, frame).await
    }

    pub fn shutdown(&self) {
        self.local_info.send_modify(|info| info.online = false);
        self.endpoint.close(0u32.into(), b"shutdown");
        if let Some(mdns) = &self.mdns {
            let _ = mdns.shutdown();
        }
    }
}

fn spawn_stream_reader(conn: Connection, tx: mpsc::UnboundedSender<NetInbound>) {
    let peer_addr = conn.remote_address();
    tokio::spawn(async move {
        while let Ok(mut recv) = conn.accept_uni().await {
            let tx_s = tx.clone();
            tokio::spawn(async move {
                let Ok(buf) = recv.read_to_end(16 * 1024 * 1024).await else {
                    return;
                };
                if buf.len() < 5 {
                    return;
                }
                let Ok(kind) = StreamKind::from_byte(buf[0]) else {
                    return;
                };
                let len = u32::from_be_bytes([buf[1], buf[2], buf[3], buf[4]]) as usize;
                if buf.len() < 5 + len {
                    return;
                }
                let payload = &buf[5..5 + len];
                match kind {
                    StreamKind::Control => {
                        if let Ok(frame) = bincode::deserialize::<ControlFrame>(payload) {
                            let _ = tx_s.send(NetInbound::Control { peer_addr, frame });
                        }
                    }
                    StreamKind::MessageAndClipboard => {
                        if let Ok(envelope) =
                            bincode::deserialize::<EncryptedMessageEnvelope>(payload)
                        {
                            let _ = tx_s.send(NetInbound::Message {
                                peer_addr,
                                envelope,
                            });
                        }
                    }
                    StreamKind::BlobTransfer => {
                        if let Ok(frame) = bincode::deserialize::<BlobFrame>(payload) {
                            let _ = tx_s.send(NetInbound::Blob { peer_addr, frame });
                        }
                    }
                }
            });
        }
    });
}

// QUIC binds to IPv4. A multihomed peer may also advertise a VPN's
// benchmarking address or a cellular address on the same mDNS record.
fn lan_ipv4(addresses: impl IntoIterator<Item = IpAddr>) -> Option<IpAddr> {
    addresses
        .into_iter()
        .filter_map(|ip| match ip {
            IpAddr::V4(v4) if !v4.is_unspecified()
                && !v4.is_loopback()
                && !v4.is_multicast()
                && !v4.is_broadcast()
                && !matches!(v4.octets(), [198, 18 | 19, _, _]) => Some(v4),
            _ => None,
        })
        .min_by_key(|ip| (!ip.is_private(), ip.is_link_local(), *ip))
        .map(IpAddr::V4)
}

fn advertise_mdns(mdns: &ServiceDaemon, self_info: &DeviceInfo, quic_port: u16) {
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

fn start_mdns_discovery(
    self_info: &DeviceInfo,
    quic_port: u16,
    inbound_tx: mpsc::UnboundedSender<NetInbound>,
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
                let _ = inbound_tx.send(NetInbound::PeerDiscovered(DeviceInfo {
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

fn spawn_udp_fallback(
    mut updates: tokio::sync::watch::Receiver<DeviceInfo>,
    quic_port: u16,
    inbound_tx: mpsc::UnboundedSender<NetInbound>,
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
                            let _ = inbound_tx.send(NetInbound::PeerDiscovered(DeviceInfo {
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

fn build_quic_configs(device_id: &DeviceId) -> BlinkResult<(ServerConfig, ClientConfig)> {
    let cert = rcgen::generate_simple_self_signed(vec![
        "blinkim.local".to_string(),
        device_id.short_fingerprint(),
    ])
    .map_err(|e| BlinkError::Network(format!("rcgen cert failed: {e}")))?;

    let cert_der = CertificateDer::from(cert.cert);
    let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(cert.key_pair.serialize_der()));

    let mut transport = quinn::TransportConfig::default();
    transport.keep_alive_interval(Some(std::time::Duration::from_secs(5)));
    if let Ok(idle) = quinn::IdleTimeout::try_from(std::time::Duration::from_secs(20)) {
        transport.max_idle_timeout(Some(idle));
    }
    let transport = Arc::new(transport);

    let mut server_cfg = ServerConfig::with_single_cert(vec![cert_der], key_der)
        .map_err(|e| BlinkError::Network(format!("quic server cfg failed: {e}")))?;
    server_cfg.transport_config(transport.clone());

    // Device identity authenticity is enforced at the E2EE Ed25519/Noise layer (TOFU + SPAKE2).
    let client_crypto = rustls::ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(SkipServerVerification))
        .with_no_client_auth();
    let quic_client_crypto = quinn::crypto::rustls::QuicClientConfig::try_from(client_crypto)
        .map_err(|e| BlinkError::Network(format!("quic client crypto failed: {e}")))?;
    let mut client_cfg = ClientConfig::new(Arc::new(quic_client_crypto));
    client_cfg.transport_config(transport);
    Ok((server_cfg, client_cfg))
}

#[derive(Debug)]
struct SkipServerVerification;

impl rustls::client::danger::ServerCertVerifier for SkipServerVerification {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp_response: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        vec![
            rustls::SignatureScheme::RSA_PKCS1_SHA256,
            rustls::SignatureScheme::ECDSA_NISTP256_SHA256,
            rustls::SignatureScheme::ED25519,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blink_core::{ConversationId, HlcTimestamp, MessageId, TrustLevel};

    #[test]
    fn mdns_prefers_lan_over_virtual_interfaces() {
        let lan = IpAddr::from([10, 1, 2, 3]);
        let vpn = IpAddr::from([198, 18, 0, 1]);
        let v6 = IpAddr::from(std::net::Ipv6Addr::LOCALHOST);
        assert_eq!(lan_ipv4([v6, vpn, lan]), Some(lan));
        assert_eq!(lan_ipv4([lan, vpn, v6]), Some(lan));
        assert_eq!(lan_ipv4([vpn, v6]), None);
    }

    #[tokio::test]
    async fn quic_loopback_multiplexed_streams() {
        let (tx_a, _rx_a) = mpsc::unbounded_channel();
        let (tx_b, mut rx_b) = mpsc::unbounded_channel();

        let dev_a = DeviceInfo {
            device_id: DeviceId::from_ed25519_pub(&[1u8; 32]),
            nickname: "Node-A".into(),
            ed25519_pub: [1u8; 32],
            x25519_pub: [1u8; 32],
            trust_level: TrustLevel::SelfCluster,
            is_self: true,
            os: PlatformOs::Linux,
            last_ip: None,
            port: 0,
            last_seen_at: 0,
            online: true,
        };
        let dev_b = DeviceInfo {
            device_id: DeviceId::from_ed25519_pub(&[2u8; 32]),
            nickname: "Node-B".into(),
            ed25519_pub: [2u8; 32],
            x25519_pub: [2u8; 32],
            trust_level: TrustLevel::SelfCluster,
            is_self: true,
            os: PlatformOs::Linux,
            last_ip: None,
            port: 0,
            last_seen_at: 0,
            online: true,
        };

        let node_a = BlinkNetNode::start(0, dev_a.clone(), tx_a, false).unwrap();
        let node_b = BlinkNetNode::start(0, dev_b, tx_b, false).unwrap();
        let target_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), node_b.local_addr().port());

        let env = EncryptedMessageEnvelope {
            msg_id: MessageId::new(),
            conv_id: ConversationId::new_group(),
            sender_id: dev_a.device_id,
            hlc_ts: HlcTimestamp::new(12345, 1),
            epoch: 1,
            nonce: [7u8; 24],
            ciphertext: b"encrypted-payload".to_vec(),
            signature: vec![9u8; 64],
        };
        node_a.send_message(target_b, &env).await.unwrap();

        let received = tokio::time::timeout(std::time::Duration::from_secs(3), rx_b.recv())
            .await
            .expect("timeout")
            .expect("channel closed");
        match received {
            NetInbound::Message { envelope, .. } => {
                assert_eq!(envelope.ciphertext, b"encrypted-payload");
                assert_eq!(envelope.msg_id, env.msg_id);
            }
            other => panic!("unexpected inbound: {other:?}"),
        }

        node_a.shutdown();
        node_b.shutdown();
    }
}
