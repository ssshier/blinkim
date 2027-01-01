//! `blink-net`: mDNS (`_blinkim._udp.local.`) + UDP broadcast LAN discovery
//! and QUIC single-connection 3-stream multiplexing (Control / Message / Blob).

use blink_core::{
    BlinkError, BlinkResult, BlobFrame, ControlFrame, DeviceId, DeviceInfo,
    EncryptedMessageEnvelope,
};
use mdns_sd::ServiceDaemon;
use parking_lot::RwLock;
use quinn::{Connection, Endpoint};
use serde::Serialize;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use tokio::sync::mpsc;

mod discovery;
mod discovery_net;
#[cfg(test)]
mod discovery_tests;
mod stream;
#[cfg(test)]
mod tests;
mod tls;

use discovery::{
    advertise_mdns, evict_cached_connections, spawn_udp_fallback, start_mdns_discovery,
    NetworkSnapshot, UdpFallbackContext,
};
pub use stream::StreamKind;
use stream::{bind_tuned_udp_socket, spawn_stream_reader, write_frame_parts, InboundSink};
use tls::{build_quic_configs, ring_crypto_provider};

pub const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;
pub const RAW_CHUNK_HEADER_BYTES: usize = 32 + 4 + 4 + 24;
pub const CONTROL_CHANNEL_CAPACITY: usize = 512;
pub const BLOB_CHANNEL_CAPACITY: usize = 64;
pub(crate) const MAX_CONCURRENT_CONTROL_READS: usize = 128;
pub(crate) const MAX_CONCURRENT_BLOB_READS: usize = 32;

#[derive(Clone, Debug)]
pub enum NetInbound {
    PeerDiscovered(DeviceInfo),
    NetworkChanged,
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

pub(crate) struct PeerConnection {
    pub(crate) conn: Connection,
    pub(crate) heartbeat_peer: Option<DeviceId>,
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
    local_addr: RwLock<SocketAddr>,
    peers: Arc<RwLock<HashMap<DeviceId, SocketAddr>>>,
    connections: Arc<RwLock<HashMap<SocketAddr, PeerConnection>>>,
    active_routes: Arc<RwLock<HashMap<DeviceId, SocketAddr>>>,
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
        mut self_info: DeviceInfo,
        inbound_sink: InboundSink,
        enable_lan_discovery: bool,
    ) -> BlinkResult<Arc<Self>> {
        let _ = ring_crypto_provider().install_default();
        let (server_cfg, client_cfg) = build_quic_configs(&self_info.device_id)?;
        let bind_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), bind_port);
        let udp_socket = bind_tuned_udp_socket(bind_addr)?;
        let mut endpoint = Endpoint::new(
            quinn::EndpointConfig::default(),
            Some(server_cfg),
            udp_socket,
            Arc::new(quinn::TokioRuntime),
        )
        .map_err(|e| BlinkError::Network(format!("quic bind failed: {e}")))?;
        endpoint.set_default_client_config(client_cfg);
        let local_addr = endpoint
            .local_addr()
            .map_err(|e| BlinkError::Network(format!("local_addr failed: {e}")))?;
        self_info.port = local_addr.port();

        let peers = Arc::new(RwLock::new(HashMap::new()));
        let connections = Arc::new(RwLock::new(HashMap::new()));
        let active_routes = Arc::new(RwLock::new(HashMap::new()));
        let local_nics = Arc::new(RwLock::new(Vec::new()));

        let (mdns, initial_snapshot) = if enable_lan_discovery {
            start_mdns_discovery(
                &self_info,
                local_addr.port(),
                inbound_sink.clone(),
                peers.clone(),
                local_nics.clone(),
            )
            .map_or_else(
                |_| {
                    let snap = NetworkSnapshot::capture();
                    *local_nics.write() = snap.physical.clone();
                    (None, snap)
                },
                |(d, s)| (Some(d), s),
            )
        } else {
            (None, NetworkSnapshot::default())
        };
        let mdns_for_loop = mdns.clone();

        let (local_info, updates) = tokio::sync::watch::channel(self_info);
        let node = Arc::new(Self {
            local_info,
            endpoint: endpoint.clone(),
            local_addr: RwLock::new(local_addr),
            peers: peers.clone(),
            connections: connections.clone(),
            active_routes: active_routes.clone(),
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
                        {
                            // Do not overwrite an already-live connection (e.g. simultaneous dial
                            // from both peers), which would wipe its verified `heartbeat_peer`.
                            let mut conns = conns_inner.write();
                            let keep_existing = conns
                                .get(&remote)
                                .is_some_and(|e| e.conn.close_reason().is_none());
                            if !keep_existing {
                                conns.insert(remote, conn.clone().into());
                            }
                        }
                        spawn_stream_reader(conn, sink_conn, conns_inner);
                    }
                });
            }
        });

        // Optional UDP broadcast fallback beacon + periodic interface change watcher
        if enable_lan_discovery {
            spawn_udp_fallback(UdpFallbackContext {
                updates,
                quic_port: local_addr.port(),
                inbound_tx: inbound_sink,
                peers,
                connections,
                active_routes,
                local_nics,
                mdns: mdns_for_loop,
                initial_snapshot,
            });
        }

        Ok(node)
    }

    pub fn local_addr(&self) -> SocketAddr {
        *self.local_addr.read()
    }

    /// Evict cached QUIC connections and rebind the endpoint onto a fresh OS UDP socket.
    /// Must be called within a Tokio runtime context (required by `quinn::Endpoint::rebind`).
    pub fn recover_transport(&self) -> BlinkResult<SocketAddr> {
        evict_cached_connections(&self.connections, &self.active_routes);
        let bind_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0);
        let fresh_socket = bind_tuned_udp_socket(bind_addr)?;
        self.endpoint
            .rebind(fresh_socket)
            .map_err(|e| BlinkError::Network(format!("quic rebind failed: {e}")))?;
        let new_addr = self
            .endpoint
            .local_addr()
            .map_err(|e| BlinkError::Network(format!("local_addr failed: {e}")))?;
        *self.local_addr.write() = new_addr;
        self.local_info.send_modify(|info| info.port = new_addr.port());
        if let Some(mdns) = &self.mdns {
            let snapshot = NetworkSnapshot::capture();
            advertise_mdns(mdns, &self.local_info.borrow(), new_addr.port(), &snapshot.physical);
        }
        Ok(new_addr)
    }

    pub fn device_name(&self) -> String {
        self.local_info.borrow().nickname.clone()
    }

    pub fn set_device_name(&self, name: String) {
        self.local_info.send_modify(|info| info.nickname = name);
        if let Some(mdns) = &self.mdns {
            let snapshot = NetworkSnapshot::capture();
            advertise_mdns(mdns, &self.local_info.borrow(), self.local_addr().port(), &snapshot.physical);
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
        self.connections
            .read()
            .get(&addr)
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
                        match tokio::time::timeout(std::time::Duration::from_secs(5), connecting)
                            .await
                        {
                            Err(_) => Err(BlinkError::Network("quic handshake timed out".into())),
                            Ok(Err(e)) => {
                                Err(BlinkError::Network(format!("quic handshake failed: {e}")))
                            }
                            Ok(Ok(conn)) => {
                                let existing = {
                                    let mut conns = self.connections.write();
                                    if let Some(entry) = conns
                                        .get(&addr)
                                        .filter(|e| e.conn.close_reason().is_none())
                                    {
                                        Some(entry.conn.clone())
                                    } else {
                                        conns.insert(addr, conn.clone().into());
                                        None
                                    }
                                };
                                if let Some(live) = existing {
                                    // Keep reading from `conn` instead of closing it immediately:
                                    // during a simultaneous dial the remote peer may have accepted
                                    // `conn` into its own table and already sent uni-streams on it.
                                    spawn_stream_reader(
                                        conn,
                                        self.inbound_sink.clone(),
                                        self.connections.clone(),
                                    );
                                    Ok(live)
                                } else {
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

    async fn send_parts_with_retry(
        &self,
        addr: SocketAddr,
        priority: i32,
        parts: &[&[u8]],
    ) -> BlinkResult<()> {
        let conn = self.get_or_connect(addr).await?;
        if write_frame_parts(&conn, priority, parts).await.is_ok() {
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
        write_frame_parts(&fresh, priority, parts).await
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
            return Err(BlinkError::Network(format!(
                "frame exceeds max size: {body_len}"
            )));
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
        self.send_parts_with_retry(
            addr,
            StreamKind::BlobChunkRaw.quic_priority(),
            &[&hdr, ciphertext],
        )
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
