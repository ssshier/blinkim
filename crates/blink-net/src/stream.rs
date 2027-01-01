//! Inbound QUIC stream reader and bounded bincode decoding.

use bincode::Options;
use blink_core::{BlinkError, BlinkResult, BlobFrame, ControlFrame, EncryptedMessageEnvelope};
use parking_lot::RwLock;
use quinn::Connection;
use serde::Deserialize;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::{mpsc, Semaphore};

use crate::{
    NetInbound, PeerConnection, MAX_CONCURRENT_BLOB_READS, MAX_CONCURRENT_CONTROL_READS,
    MAX_FRAME_BYTES, RAW_CHUNK_HEADER_BYTES,
};

#[derive(Clone)]
pub(crate) enum InboundSink {
    Unbounded(mpsc::UnboundedSender<NetInbound>),
    Split {
        control: mpsc::Sender<NetInbound>,
        blob: mpsc::Sender<NetInbound>,
    },
}

impl InboundSink {
    pub(crate) async fn send_control(&self, ev: NetInbound) {
        match self {
            Self::Unbounded(tx) => {
                let _ = tx.send(ev);
            }
            Self::Split { control, .. } => {
                let _ = control.send(ev).await;
            }
        }
    }

    pub(crate) async fn send_blob(&self, ev: NetInbound) {
        match self {
            Self::Unbounded(tx) => {
                let _ = tx.send(ev);
            }
            Self::Split { blob, .. } => {
                let _ = blob.send(ev).await;
            }
        }
    }

    pub(crate) fn try_send_discovery(&self, ev: NetInbound) {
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

pub(crate) fn bincode_decode_bounded<'a, T: Deserialize<'a>>(payload: &'a [u8]) -> bincode::Result<T> {
    // Matches `bincode::serialize` wire format (fixint + trailing bytes) with an explicit size limit.
    bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .allow_trailing_bytes()
        .with_limit(MAX_FRAME_BYTES as u64)
        .deserialize(payload)
}

pub(crate) fn spawn_stream_reader(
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
                            sink_s
                                .send_control(NetInbound::Control { peer_addr, frame })
                                .await;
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

/// Bind a non-blocking UDP socket with larger OS receive/send buffers (stepping down to the
/// highest size accepted by the OS) so bursty LAN QUIC file transfers avoid kernel UDP drops.
pub(crate) fn bind_tuned_udp_socket(bind_addr: SocketAddr) -> BlinkResult<std::net::UdpSocket> {
    use socket2::{Domain, Protocol, SockAddr, Socket, Type};

    const BUFFER_CANDIDATES: [usize; 4] = [
        8 * 1024 * 1024,
        4 * 1024 * 1024,
        2 * 1024 * 1024,
        1024 * 1024,
    ];
    let domain = match bind_addr {
        SocketAddr::V4(_) => Domain::IPV4,
        SocketAddr::V6(_) => Domain::IPV6,
    };
    let sock = Socket::new(domain, Type::DGRAM, Some(Protocol::UDP))
        .map_err(|e| BlinkError::Network(format!("udp socket create failed: {e}")))?;
    let _ = sock.set_nonblocking(true);
    for &size in &BUFFER_CANDIDATES {
        if sock.set_recv_buffer_size(size).is_ok() {
            break;
        }
    }
    for &size in &BUFFER_CANDIDATES {
        if sock.set_send_buffer_size(size).is_ok() {
            break;
        }
    }
    sock.bind(&SockAddr::from(bind_addr))
        .map_err(|e| BlinkError::Network(format!("quic bind failed: {e}")))?;
    Ok(sock.into())
}

pub(crate) async fn write_frame_parts(
    conn: &Connection,
    priority: i32,
    parts: &[&[u8]],
) -> BlinkResult<()> {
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
