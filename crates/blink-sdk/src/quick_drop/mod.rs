//! Direct LAN file transfer ("Quick Drop") — zero IM history / `blobs/` overhead.
//!
//! - Reuses `blink-net` QUIC transport and `transfer.rs` 1 MiB XChaCha20-Poly1305 chunk engine
//! - Never writes to `messages`, `conversations`, `FTS5`, or `blobs/`
//! - Supports multi-file + recursive folder trees with strict relative-path traversal sanitization
//! - Streams zero-copy from sender's original paths and writes directly to receiver's target directory
//! - Avoids blocking offer creation on multi-GB pre-hashing (>256 MiB uses streaming per-chunk AEAD)
//! - Supports `AutoAcceptSelf`, `AutoAcceptAll`, and `AlwaysAsk` policies, including `Unverified` peers
//!   via temporary in-memory session authorization (never elevating persistent trust)

mod path_guard;
mod progress;
mod protocol;
mod session;
#[cfg(test)]
mod tests;

pub use path_guard::sanitize_quick_drop_rel_path;


use crate::BlinkClient;
use blink_core::{
    DeviceId, DeviceInfo, QuickDropFileMeta, QuickDropReceivePolicy, QuickDropSessionView,
    QuickDropStatus,
};
use blink_crypto::DeviceIdentity;
use std::collections::{HashMap, HashSet, VecDeque};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Files up to 256 MiB are pre-hashed with BLAKE3 for end-to-end content hash verification;
/// larger files stream immediately with per-chunk XChaCha20-Poly1305 AEAD authentication.
pub const QUICK_DROP_PREHASH_LIMIT_BYTES: u64 = 256 * 1024 * 1024;
/// Maximum number of Quick Drop sessions kept in the in-memory history ring buffer.
pub const QUICK_DROP_MAX_HISTORY: usize = 30;
/// Maximum number of files permitted in a single Quick Drop session.
pub(super) const QUICK_DROP_MAX_FILES_PER_SESSION: usize = 5_000;
/// Maximum folder recursion depth when expanding directory drops.
pub(super) const QUICK_DROP_MAX_DEPTH: usize = 32;
/// Maximum concurrent files downloaded per Quick Drop session.
pub(super) const QUICK_DROP_CONCURRENT_FILES: usize = 2;
/// Minimum interval between progress `QuickDropUpdated` UI events.
pub(super) const QUICK_DROP_PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(100);

pub(super) const QUICK_DROP_OFFER_DOMAIN: &[u8] = b"blinkim.quickdrop.offer.v1";
const QUICK_DROP_RESP_DOMAIN: &[u8] = b"blinkim.quickdrop.resp.v1";
pub(super) const QUICK_DROP_CANCEL_DOMAIN: &[u8] = b"blinkim.quickdrop.cancel.v1";
pub(super) const QUICK_DROP_COMPLETE_DOMAIN: &[u8] = b"blinkim.quickdrop.complete.v1";
pub(super) const QUICK_DROP_STREAM_ID_DOMAIN: &[u8] = b"blinkim.quickdrop.stream.v1";

pub(crate) struct QuickDropSendSource {
    pub(crate) session_id: [u8; 16],
    pub(crate) allowed_peer: DeviceId,
    pub(crate) local_path: PathBuf,
    pub(crate) size_bytes: u64,
    pub(crate) total_chunks: u32,
    pub(crate) file_key: [u8; 32],
    pub(crate) sent_chunks: HashSet<u32>,
}

pub(super) struct QuickDropSessionRecord {
    view: QuickDropSessionView,
    peer_addr: Option<SocketAddr>,
    active_transfer_ids: HashSet<[u8; 32]>,
    pending_file_indices: VecDeque<usize>,
    file_progress_bytes: HashMap<[u8; 32], u64>,
    file_dest_paths: HashMap<[u8; 32], PathBuf>,
    last_progress_emit: Option<Instant>,
}

#[derive(Default)]
pub(crate) struct QuickDropState {
    policy: QuickDropReceivePolicy,
    save_dir_override: Option<PathBuf>,
    sessions: HashMap<[u8; 16], QuickDropSessionRecord>,
    order: VecDeque<[u8; 16]>,
    send_sources: HashMap<[u8; 32], QuickDropSendSource>,
}

pub(super) fn is_terminal_status(status: QuickDropStatus) -> bool {
    matches!(
        status,
        QuickDropStatus::Completed
            | QuickDropStatus::Declined
            | QuickDropStatus::Cancelled
            | QuickDropStatus::Failed
    )
}

pub(super) fn quick_drop_offer_signing_bytes(
    session_id: &[u8; 16],
    sender_id: &DeviceId,
    total_bytes: u64,
    files: &[QuickDropFileMeta],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(128 + files.len() * 80);
    out.extend_from_slice(QUICK_DROP_OFFER_DOMAIN);
    out.extend_from_slice(session_id);
    out.extend_from_slice(sender_id.as_bytes());
    out.extend_from_slice(&total_bytes.to_be_bytes());
    out.extend_from_slice(&(files.len() as u32).to_be_bytes());
    for f in files {
        out.extend_from_slice(&f.transfer_id);
        out.extend_from_slice(&(f.relative_path.len() as u32).to_be_bytes());
        out.extend_from_slice(f.relative_path.as_bytes());
        out.extend_from_slice(&f.size_bytes.to_be_bytes());
        out.extend_from_slice(&f.total_chunks.to_be_bytes());
        out.extend_from_slice(&f.file_key);
        out.push(f.blake3_verified as u8);
    }
    out
}

pub(super) fn quick_drop_response_signing_bytes(
    session_id: &[u8; 16],
    responder_id: &DeviceId,
    accepted: bool,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(80);
    out.extend_from_slice(QUICK_DROP_RESP_DOMAIN);
    out.extend_from_slice(session_id);
    out.extend_from_slice(responder_id.as_bytes());
    out.push(accepted as u8);
    out
}

pub(super) fn quick_drop_cancel_signing_bytes(session_id: &[u8; 16], sender_id: &DeviceId) -> Vec<u8> {
    let mut out = Vec::with_capacity(80);
    out.extend_from_slice(QUICK_DROP_CANCEL_DOMAIN);
    out.extend_from_slice(session_id);
    out.extend_from_slice(sender_id.as_bytes());
    out
}

pub(super) fn quick_drop_complete_signing_bytes(session_id: &[u8; 16], receiver_id: &DeviceId) -> Vec<u8> {
    let mut out = Vec::with_capacity(80);
    out.extend_from_slice(QUICK_DROP_COMPLETE_DOMAIN);
    out.extend_from_slice(session_id);
    out.extend_from_slice(receiver_id.as_bytes());
    out
}

impl QuickDropState {
    pub(super) fn insert_session(&mut self, record: QuickDropSessionRecord) {
        let sid = record.view.session_id;
        self.sessions.insert(sid, record);
        self.order.retain(|id| *id != sid);
        self.order.push_front(sid);
        self.trim_history();
    }

    pub(super) fn trim_history(&mut self) {
        while self.order.len() > QUICK_DROP_MAX_HISTORY {
            let Some(pos) = self.order.iter().rposition(|sid| {
                self.sessions
                    .get(sid)
                    .is_some_and(|r| is_terminal_status(r.view.status))
            }) else {
                break;
            };
            if let Some(evicted) = self.order.remove(pos) {
                if let Some(rec) = self.sessions.remove(&evicted) {
                    for tid in rec.active_transfer_ids {
                        self.send_sources.remove(&tid);
                    }
                }
            }
        }
    }
}

impl BlinkClient {
    pub fn quick_drop_receive_policy(&self) -> QuickDropReceivePolicy {
        self.quick_drop.lock().policy
    }

    pub fn set_quick_drop_receive_policy(&self, policy: QuickDropReceivePolicy) {
        self.quick_drop.lock().policy = policy;
    }

    pub fn set_quick_drop_save_dir(&self, dir: Option<PathBuf>) {
        self.quick_drop.lock().save_dir_override = dir;
    }

    /// Default directory where Quick Drop writes received files (outside IM `blobs/`).
    pub fn default_quick_drop_dir(&self) -> PathBuf {
        if let Some(ref custom) = self.quick_drop.lock().save_dir_override {
            return custom.clone();
        }
        if self.config.data_dir == ":memory:" {
            return std::env::temp_dir()
                .join("blinkim-quickdrop")
                .join(self.self_fingerprint());
        }
        #[cfg(target_os = "android")]
        {
            return self.downloads_dir().join("QuickDrop");
        }
        #[cfg(target_os = "windows")]
        {
            if let Ok(profile) = std::env::var("USERPROFILE") {
                if !profile.is_empty() {
                    return PathBuf::from(profile).join("Downloads").join("BlinkIM");
                }
            }
            return self.downloads_dir().join("QuickDrop");
        }
        #[cfg(all(unix, not(target_os = "android")))]
        {
            if let Ok(home) = std::env::var("HOME") {
                if !home.is_empty() {
                    return PathBuf::from(home).join("Downloads").join("BlinkIM");
                }
            }
            self.downloads_dir().join("QuickDrop")
        }
    }

    /// List active and recent Quick Drop sessions (newest first, in-memory only).
    pub fn list_quick_drop_sessions(&self) -> Vec<QuickDropSessionView> {
        let guard = self.quick_drop.lock();
        guard
            .order
            .iter()
            .filter_map(|sid| guard.sessions.get(sid).map(|r| r.view.clone()))
            .collect()
    }

    /// Remove finished/cancelled/declined Quick Drop sessions from the in-memory history list.
    pub fn clear_quick_drop_history(&self) {
        let mut guard = self.quick_drop.lock();
        let to_remove: Vec<[u8; 16]> = guard
            .sessions
            .iter()
            .filter(|(_, rec)| is_terminal_status(rec.view.status))
            .map(|(sid, _)| *sid)
            .collect();
        for sid in to_remove {
            if let Some(rec) = guard.sessions.remove(&sid) {
                for tid in rec.active_transfer_ids {
                    guard.send_sources.remove(&tid);
                }
            }
            guard.order.retain(|id| *id != sid);
        }
    }

    pub(super) fn resolve_peer_for_quick_drop(&self, peer_id: DeviceId) -> Option<DeviceInfo> {
        if let Some(dev) = self.discovered.read().get(&peer_id).cloned() {
            return Some(dev);
        }
        self.store.get_device(peer_id).ok().flatten()
    }

    pub(super) fn verify_quick_drop_peer(
        &self,
        peer_id: DeviceId,
        payload: &[u8],
        signature: &[u8],
    ) -> Option<DeviceInfo> {
        if peer_id == self.self_device_id() {
            return None;
        }
        let dev = self.resolve_peer_for_quick_drop(peer_id)?;
        if dev.ed25519_pub == [0u8; 32] || DeviceId::from_ed25519_pub(&dev.ed25519_pub) != peer_id {
            return None;
        }
        DeviceIdentity::verify(&dev.ed25519_pub, payload, signature).ok()?;
        Some(dev)
    }

}
