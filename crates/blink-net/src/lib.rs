//! `blink-net`: mDNS (`_blinkim._udp.local.`) + UDP broadcast LAN discovery
//! and QUIC single-connection 3-stream multiplexing (Control / Message / Blob).

use bincode::Options;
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
use tokio::sync::{mpsc, Semaphore};

pub const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;
pub const RAW_CHUNK_HEADER_BYTES: usize = 32 + 4 + 4 + 24;
pub const CONTROL_CHANNEL_CAPACITY: usize = 512;
pub const BLOB_CHANNEL_CAPACITY: usize = 32;
const MAX_CONCURRENT_CONTROL_READS: usize = 128;
const MAX_CONCURRENT_BLOB_READS: usize = 24;

#[derive(Clone)]
enum InboundSink {
    Unbounded(mpsc::UnboundedSender<NetInbound>),
    Split {
        control: mpsc::Sender<NetInbound>,
        blob: mpsc::Sender<NetInbound>,
    },
}

impl InboundSink {
    async fn send_control(&self, ev: NetInbound) {
        match self {
            Self::Unbounded(tx) => {
                let _ = tx.send(ev);
            }
            Self::Split { control, .. } => {
                let _ = control.send(ev).await;
            }
        }
    }

    async fn send_blob(&self, ev: NetInbound) {
        match self {
            Self::Unbounded(tx) => {
                let _ = tx.send(ev);
            }
            Self::Split { blob, .. } => {
                let _ = blob.send(ev).await;
            }
        }
    }

    fn try_send_discovery(&self, ev: NetInbound) {
        match self {
            Self::Unbounded(tx) => {
                let _ = tx.send(ev);
            }
            Self::Split { control, .. } => {
                let _ = control.try_send(ev);
            }
        }
    }
}

/// Stream multiplexer discriminant written as the first byte of each QUIC bi/uni stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum StreamKind {
    Control = 1,
    MessageAndClipboard = 2,
    BlobTransfer = 3,
    /// Zero-copy raw binary `ChunkData`: 64-byte fixed header + raw ciphertext.
    BlobChunkRaw = 4,
}

impl StreamKind {
    pub fn from_byte(b: u8) -> BlinkResult<Self> {
        match b {
            1 => Ok(Self::Control),
            2 => Ok(Self::MessageAndClipboard),
            3 => Ok(Self::BlobTransfer),
            4 => Ok(Self::BlobChunkRaw),
            _ => Err(BlinkError::Network(format!("unknown stream kind: {b}"))),
        }
    }

    pub fn quic_priority(self) -> i32 {
        match self {
            Self::Control => 20,
            Self::MessageAndClipboard => 10,
            Self::BlobTransfer => 0,
            Self::BlobChunkRaw => -10,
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
    connect_locks: Arc<parking_lot::Mutex<HashMap<SocketAddr, Arc<tokio::sync::Mutex<()>>>>>,
    inbound_sink: InboundSink,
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
        Self::start_internal(
            bind_port,
            self_info,
            InboundSink::Unbounded(inbound_tx),
            enable_lan_discovery,
        )
    }

    /// Start with separate bounded control/message and blob channels for backpressure
    /// and elimination of head-of-line blocking during bulk file transfers.
    pub fn start_split(
        bind_port: u16,
        self_info: DeviceInfo,
        control_tx: mpsc::Sender<NetInbound>,
        blob_tx: mpsc::Sender<NetInbound>,
        enable_lan_discovery: bool,
    ) -> BlinkResult<Arc<Self>> {
        Self::start_internal(
            bind_port,
            self_info,
            InboundSink::Split {
                control: control_tx,
                blob: blob_tx,
            },
            enable_lan_discovery,
        )
    }

    fn start_internal(
        bind_port: u16,
        self_info: DeviceInfo,
        inbound_sink: InboundSink,
        enable_lan_discovery: bool,
    ) -> BlinkResult<Arc<Self>> {
        let _ = ring_crypto_provider().install_default();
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
            start_mdns_discovery(&self_info, local_addr.port(), inbound_sink.clone(), peers.clone()).ok()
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
            connect_locks: Arc::new(parking_lot::Mutex::new(HashMap::new())),
            inbound_sink: inbound_sink.clone(),
            mdns,
        });

        // Spawn QUIC accept loop
        let sink_accept = inbound_sink.clone();
        let conns_accept = connections.clone();
        tokio::spawn(async move {
            while let Some(incoming) = endpoint.accept().await {
                let sink_conn = sink_accept.clone();
                let conns_inner = conns_accept.clone();
                tokio::spawn(async move {
                    if let Ok(conn) = incoming.await {
                        let remote = conn.remote_address();
                        conns_inner.write().insert(remote, conn.clone().into());
                        spawn_stream_reader(conn, sink_conn, conns_inner);
                    }
                });
            }
        });

        // Optional UDP broadcast fallback beacon
        if enable_lan_discovery {
            spawn_udp_fallback(updates, local_addr.port(), inbound_sink, peers);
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
        let addr_lock = {
            let mut locks = self.connect_locks.lock();
            locks
                .entry(addr)
                .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
                .clone()
        };
        let result = {
            let _guard = addr_lock.lock().await;
            if let Some(conn) = self.live_connection(addr) {
                Ok(conn)
            } else {
                match self.endpoint.connect(addr, "blinkim.local") {
                    Err(e) => Err(BlinkError::Network(format!("quic connect init failed: {e}"))),
                    Ok(connecting) => {
                        match tokio::time::timeout(std::time::Duration::from_secs(5), connecting).await {
                            Err(_) => Err(BlinkError::Network("quic handshake timed out".into())),
                            Ok(Err(e)) => Err(BlinkError::Network(format!("quic handshake failed: {e}"))),
                            Ok(Ok(conn)) => {
                                self.connections.write().insert(addr, conn.clone().into());
                                spawn_stream_reader(
                                    conn.clone(),
                                    self.inbound_sink.clone(),
                                    self.connections.clone(),
                                );
                                Ok(conn)
                            }
                        }
                    }
                }
            }
        };
        let mut locks = self.connect_locks.lock();
        if let Some(cur) = locks.get(&addr) {
            if Arc::ptr_eq(cur, &addr_lock) && Arc::strong_count(cur) == 2 {
                locks.remove(&addr);
            }
        }
        result
    }

    async fn write_frame_parts(conn: &Connection, priority: i32, parts: &[&[u8]]) -> BlinkResult<()> {
        let mut send = conn
            .open_uni()
            .await
            .map_err(|e| BlinkError::Network(format!("open_uni failed: {e}")))?;
        let _ = send.set_priority(priority);
        for part in parts {
            if !part.is_empty() {
                send.write_all(part)
                    .await
                    .map_err(|e| BlinkError::Network(format!("quic write failed: {e}")))?;
            }
        }
        send.finish()
            .map_err(|e| BlinkError::Network(format!("quic finish failed: {e}")))?;
        Ok(())
    }

    async fn send_parts_with_retry(
        &self,
        addr: SocketAddr,
        priority: i32,
        parts: &[&[u8]],
    ) -> BlinkResult<()> {
        let conn = self.get_or_connect(addr).await?;
        if Self::write_frame_parts(&conn, priority, parts).await.is_ok() {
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
        Self::write_frame_parts(&fresh, priority, parts).await
    }

    async fn send_typed<T: Serialize>(
        &self,
        addr: SocketAddr,
        kind: StreamKind,
        payload: &T,
    ) -> BlinkResult<()> {
        let body_len = bincode::serialized_size(payload)
            .map_err(|e| BlinkError::Network(format!("bincode size failed: {e}")))? as usize;
        if body_len > MAX_FRAME_BYTES {
            return Err(BlinkError::Network(format!("frame exceeds max size: {body_len}")));
        }
        let mut frame = Vec::with_capacity(5 + body_len);
        frame.push(kind as u8);
        frame.extend_from_slice(&(body_len as u32).to_be_bytes());
        bincode::serialize_into(&mut frame, payload)
            .map_err(|e| BlinkError::Network(format!("bincode serialize failed: {e}")))?;
        self.send_parts_with_retry(addr, kind.quic_priority(), &[&frame])
            .await
    }

    /// Send a raw binary `BlobChunkRaw` frame without bincode encoding or copying `ciphertext`.
    pub async fn send_raw_chunk(
        &self,
        addr: SocketAddr,
        blake3_hash: &[u8; 32],
        chunk_index: u32,
        total_chunks: u32,
        nonce: &[u8; 24],
        ciphertext: &[u8],
    ) -> BlinkResult<()> {
        let body_len = RAW_CHUNK_HEADER_BYTES
            .checked_add(ciphertext.len())
            .ok_or_else(|| BlinkError::Network("raw chunk length overflow".into()))?;
        if body_len > MAX_FRAME_BYTES {
            return Err(BlinkError::Network(format!(
                "raw chunk exceeds max size: {body_len}"
            )));
        }
        let mut hdr = [0u8; 5 + RAW_CHUNK_HEADER_BYTES];
        hdr[0] = StreamKind::BlobChunkRaw as u8;
        hdr[1..5].copy_from_slice(&(body_len as u32).to_be_bytes());
        hdr[5..37].copy_from_slice(blake3_hash);
        hdr[37..41].copy_from_slice(&chunk_index.to_be_bytes());
        hdr[41..45].copy_from_slice(&total_chunks.to_be_bytes());
        hdr[45..69].copy_from_slice(nonce);
        self.send_parts_with_retry(addr, StreamKind::BlobChunkRaw.quic_priority(), &[&hdr, ciphertext])
            .await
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

fn bincode_decode_bounded<'a, T: Deserialize<'a>>(payload: &'a [u8]) -> bincode::Result<T> {
    // Matches `bincode::serialize` wire format (fixint + trailing bytes) with an explicit size limit.
    bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .allow_trailing_bytes()
        .with_limit(MAX_FRAME_BYTES as u64)
        .deserialize(payload)
}

fn spawn_stream_reader(
    conn: Connection,
    sink: InboundSink,
    connections: Arc<RwLock<HashMap<SocketAddr, PeerConnection>>>,
) {
    let peer_addr = conn.remote_address();
    let stable_id = conn.stable_id();
    let control_sem = Arc::new(Semaphore::new(MAX_CONCURRENT_CONTROL_READS));
    let blob_sem = Arc::new(Semaphore::new(MAX_CONCURRENT_BLOB_READS));
    tokio::spawn(async move {
        while let Ok(mut recv) = conn.accept_uni().await {
            let sink_s = sink.clone();
            let control_sem_s = control_sem.clone();
            let blob_sem_s = blob_sem.clone();
            tokio::spawn(async move {
                let mut hdr = [0u8; 5];
                if recv.read_exact(&mut hdr).await.is_err() {
                    return;
                }
                let Ok(kind) = StreamKind::from_byte(hdr[0]) else {
                    return;
                };
                let len = u32::from_be_bytes([hdr[1], hdr[2], hdr[3], hdr[4]]) as usize;
                if len > MAX_FRAME_BYTES {
                    return;
                }
                if kind == StreamKind::BlobChunkRaw && len < RAW_CHUNK_HEADER_BYTES {
                    return;
                }
                // Acquire stream-kind permit before allocating the payload buffer so bulk blob
                // traffic cannot starve control/message frames or spike memory.
                let _permit = match kind {
                    StreamKind::BlobTransfer | StreamKind::BlobChunkRaw => {
                        match blob_sem_s.acquire_owned().await {
                            Ok(p) => p,
                            Err(_) => return,
                        }
                    }
                    StreamKind::Control | StreamKind::MessageAndClipboard => {
                        match control_sem_s.acquire_owned().await {
                            Ok(p) => p,
                            Err(_) => return,
                        }
                    }
                };
                if kind == StreamKind::BlobChunkRaw {
                    let mut meta = [0u8; RAW_CHUNK_HEADER_BYTES];
                    if recv.read_exact(&mut meta).await.is_err() {
                        return;
                    }
                    let mut ciphertext = vec![0u8; len - RAW_CHUNK_HEADER_BYTES];
                    if !ciphertext.is_empty() && recv.read_exact(&mut ciphertext).await.is_err() {
                        return;
                    }
                    let mut blake3_hash = [0u8; 32];
                    blake3_hash.copy_from_slice(&meta[0..32]);
                    let chunk_index = u32::from_be_bytes([meta[32], meta[33], meta[34], meta[35]]);
                    let total_chunks = u32::from_be_bytes([meta[36], meta[37], meta[38], meta[39]]);
                    let mut nonce = [0u8; 24];
                    nonce.copy_from_slice(&meta[40..64]);
                    sink_s
                        .send_blob(NetInbound::Blob {
                            peer_addr,
                            frame: BlobFrame::ChunkData {
                                blake3_hash,
                                chunk_index,
                                total_chunks,
                                nonce,
                                ciphertext,
                            },
                        })
                        .await;
                    return;
                }
                let mut payload = vec![0u8; len];
                if recv.read_exact(&mut payload).await.is_err() {
                    return;
                }
                match kind {
                    StreamKind::Control => {
                        if let Ok(frame) = bincode_decode_bounded::<ControlFrame>(&payload) {
                            sink_s.send_control(NetInbound::Control { peer_addr, frame }).await;
                        }
                    }
                    StreamKind::MessageAndClipboard => {
                        if let Ok(envelope) =
                            bincode_decode_bounded::<EncryptedMessageEnvelope>(&payload)
                        {
                            sink_s
                                .send_control(NetInbound::Message {
                                    peer_addr,
                                    envelope,
                                })
                                .await;
                        }
                    }
                    StreamKind::BlobTransfer => {
                        if let Ok(frame) = bincode_decode_bounded::<BlobFrame>(&payload) {
                            sink_s.send_blob(NetInbound::Blob { peer_addr, frame }).await;
                        }
                    }
                    StreamKind::BlobChunkRaw => unreachable!(),
                }
            });
        }
        let mut conns = connections.write();
        if conns
            .get(&peer_addr)
            .is_some_and(|entry| entry.conn.stable_id() == stable_id)
        {
            conns.remove(&peer_addr);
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

fn spawn_udp_fallback(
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
    transport.max_concurrent_uni_streams(256u32.into());
    transport.stream_receive_window((4 * 1024 * 1024u32).into());
    transport.receive_window((32 * 1024 * 1024u32).into());
    transport.send_window(32 * 1024 * 1024);
    let transport = Arc::new(transport);

    let mut server_cfg = ServerConfig::with_single_cert(vec![cert_der], key_der)
        .map_err(|e| BlinkError::Network(format!("quic server cfg failed: {e}")))?;
    server_cfg.transport_config(transport.clone());

    // Device identity authenticity is enforced at the E2EE Ed25519/Noise layer (TOFU + SPAKE2).
    let client_crypto = rustls::ClientConfig::builder_with_provider(Arc::new(
        ring_crypto_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|e| BlinkError::Network(format!("rustls client versions failed: {e}")))?
    .dangerous()
    .with_custom_certificate_verifier(Arc::new(SkipServerVerification))
    .with_no_client_auth();
    let quic_client_crypto = quinn::crypto::rustls::QuicClientConfig::try_from(client_crypto)
        .map_err(|e| BlinkError::Network(format!("quic client crypto failed: {e}")))?;
    let mut client_cfg = ClientConfig::new(Arc::new(quic_client_crypto));
    client_cfg.transport_config(transport);
    Ok((server_cfg, client_cfg))
}

// `ring` is intentionally pinned for portable Android NDK / cross-platform builds
// without requiring CMake/NASM for `aws-lc-rs`.
#[allow(deprecated)]
fn ring_crypto_provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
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

    #[tokio::test]
    async fn bincode_bounded_and_split_channel_routing() {
        let req = BlobFrame::RequestChunk {
            requester_id: DeviceId::from_ed25519_pub(&[3u8; 32]),
            blake3_hash: [4u8; 32],
            chunk_index: 9,
            file_key: [5u8; 32],
        };
        let mut wire = bincode::serialize(&req).unwrap();
        wire.extend_from_slice(&[0xDE, 0xAD]); // trailing bytes remain allowed
        let decoded: BlobFrame = bincode_decode_bounded(&wire).unwrap();
        match decoded {
            BlobFrame::RequestChunk { chunk_index, .. } => assert_eq!(chunk_index, 9),
            other => panic!("unexpected frame: {other:?}"),
        }

        // Oversized Vec length header must be rejected before allocation.
        let huge_len: Vec<u8> = (u64::MAX).to_le_bytes().to_vec();
        assert!(bincode_decode_bounded::<Vec<u8>>(&huge_len).is_err());

        let (tx_a, _rx_a) = mpsc::unbounded_channel();
        let (ctrl_tx, mut ctrl_rx) = mpsc::channel(CONTROL_CHANNEL_CAPACITY);
        let (blob_tx, mut blob_rx) = mpsc::channel(BLOB_CHANNEL_CAPACITY);
        let mk_dev = |b: u8, name: &str| DeviceInfo {
            device_id: DeviceId::from_ed25519_pub(&[b; 32]),
            nickname: name.into(),
            ed25519_pub: [b; 32],
            x25519_pub: [b; 32],
            trust_level: TrustLevel::SelfCluster,
            is_self: true,
            os: PlatformOs::Linux,
            last_ip: None,
            port: 0,
            last_seen_at: 0,
            online: true,
        };
        let node_a = BlinkNetNode::start(0, mk_dev(6, "Split-A"), tx_a, false).unwrap();
        let node_b =
            BlinkNetNode::start_split(0, mk_dev(7, "Split-B"), ctrl_tx, blob_tx, false).unwrap();
        let target_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), node_b.local_addr().port());

        node_a.send_blob(target_b, &req).await.unwrap();
        let got_blob = tokio::time::timeout(std::time::Duration::from_secs(3), blob_rx.recv())
            .await
            .expect("blob timeout")
            .expect("blob closed");
        assert!(matches!(got_blob, NetInbound::Blob { .. }));
        assert!(ctrl_rx.try_recv().is_err());

        let env = EncryptedMessageEnvelope {
            msg_id: MessageId::new(),
            conv_id: ConversationId::new_group(),
            sender_id: DeviceId::from_ed25519_pub(&[6u8; 32]),
            hlc_ts: HlcTimestamp::new(42, 1),
            epoch: 0,
            nonce: [1u8; 24],
            ciphertext: b"ctrl".to_vec(),
            signature: vec![2u8; 64],
        };
        node_a.send_message(target_b, &env).await.unwrap();
        let got_ctrl = tokio::time::timeout(std::time::Duration::from_secs(3), ctrl_rx.recv())
            .await
            .expect("ctrl timeout")
            .expect("ctrl closed");
        assert!(matches!(got_ctrl, NetInbound::Message { .. }));

        node_a.shutdown();
        node_b.shutdown();
    }

    #[tokio::test]
    async fn raw_chunk_roundtrip_and_short_header_rejection() {
        let (tx_a, _rx_a) = mpsc::unbounded_channel();
        let (ctrl_tx, mut ctrl_rx) = mpsc::channel(CONTROL_CHANNEL_CAPACITY);
        let (blob_tx, mut blob_rx) = mpsc::channel(BLOB_CHANNEL_CAPACITY);
        let mk_dev = |b: u8, name: &str| DeviceInfo {
            device_id: DeviceId::from_ed25519_pub(&[b; 32]),
            nickname: name.into(),
            ed25519_pub: [b; 32],
            x25519_pub: [b; 32],
            trust_level: TrustLevel::SelfCluster,
            is_self: true,
            os: PlatformOs::Linux,
            last_ip: None,
            port: 0,
            last_seen_at: 0,
            online: true,
        };
        let node_a = BlinkNetNode::start(0, mk_dev(10, "Raw-A"), tx_a, false).unwrap();
        let node_b =
            BlinkNetNode::start_split(0, mk_dev(11, "Raw-B"), ctrl_tx, blob_tx, false).unwrap();
        let target_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), node_b.local_addr().port());

        // Malformed short BlobChunkRaw frame must be dropped before body read.
        let mut bad = Vec::new();
        bad.push(StreamKind::BlobChunkRaw as u8);
        bad.extend_from_slice(&(10u32).to_be_bytes());
        bad.extend_from_slice(&[0u8; 10]);
        node_a.send_parts_with_retry(target_b, 0, &[&bad]).await.unwrap();

        let hash = [0xAB; 32];
        let nonce = [0xCD; 24];
        let payload = vec![0x42; 128 * 1024 + 16];
        node_a
            .send_raw_chunk(target_b, &hash, 3, 12, &nonce, &payload)
            .await
            .unwrap();

        let got = tokio::time::timeout(std::time::Duration::from_secs(3), blob_rx.recv())
            .await
            .expect("raw chunk timeout")
            .expect("blob closed");
        match got {
            NetInbound::Blob {
                frame: BlobFrame::ChunkData {
                    blake3_hash,
                    chunk_index,
                    total_chunks,
                    nonce: got_nonce,
                    ciphertext,
                },
                ..
            } => {
                assert_eq!(blake3_hash, hash);
                assert_eq!(chunk_index, 3);
                assert_eq!(total_chunks, 12);
                assert_eq!(got_nonce, nonce);
                assert_eq!(ciphertext, payload);
            }
            other => panic!("unexpected frame: {other:?}"),
        }
        assert!(ctrl_rx.try_recv().is_err());

        node_a.shutdown();
        node_b.shutdown();
    }
}
