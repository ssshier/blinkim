//! Direct LAN file transfer ("Quick Drop") — zero IM history / `blobs/` overhead.
//!
//! - Reuses `blink-net` QUIC transport and `transfer.rs` 1 MiB XChaCha20-Poly1305 chunk engine
//! - Never writes to `messages`, `conversations`, `FTS5`, or `blobs/`
//! - Supports multi-file + recursive folder trees with strict relative-path traversal sanitization
//! - Streams zero-copy from sender's original paths and writes directly to receiver's target directory
//! - Avoids blocking offer creation on multi-GB pre-hashing (>256 MiB uses streaming per-chunk AEAD)
//! - Supports `AutoAcceptSelf`, `AutoAcceptAll`, and `AlwaysAsk` policies, including `Unverified` peers
//!   via temporary in-memory session authorization (never elevating persistent trust)

use super::BlinkClient;
use blink_core::{
    current_wall_ms, BlinkError, BlinkEvent, BlinkResult, ControlFrame, DeviceId, DeviceInfo,
    QuickDropDirection, QuickDropFileMeta, QuickDropReceivePolicy, QuickDropSessionView,
    QuickDropStatus, TrustLevel, DEFAULT_CHUNK_SIZE,
};
use blink_crypto::{hash_stream, DeviceIdentity, FileChunkCipher};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Files up to 256 MiB are pre-hashed with BLAKE3 for end-to-end content hash verification;
/// larger files stream immediately with per-chunk XChaCha20-Poly1305 AEAD authentication.
pub const QUICK_DROP_PREHASH_LIMIT_BYTES: u64 = 256 * 1024 * 1024;
/// Maximum number of Quick Drop sessions kept in the in-memory history ring buffer.
pub const QUICK_DROP_MAX_HISTORY: usize = 30;
/// Maximum number of files permitted in a single Quick Drop session.
const QUICK_DROP_MAX_FILES_PER_SESSION: usize = 5_000;
/// Maximum folder recursion depth when expanding directory drops.
const QUICK_DROP_MAX_DEPTH: usize = 32;
/// Maximum concurrent files downloaded per Quick Drop session.
const QUICK_DROP_CONCURRENT_FILES: usize = 2;
/// Minimum interval between progress `QuickDropUpdated` UI events.
const QUICK_DROP_PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(100);

const QUICK_DROP_OFFER_DOMAIN: &[u8] = b"blinkim.quickdrop.offer.v1";
const QUICK_DROP_RESP_DOMAIN: &[u8] = b"blinkim.quickdrop.resp.v1";
const QUICK_DROP_CANCEL_DOMAIN: &[u8] = b"blinkim.quickdrop.cancel.v1";
const QUICK_DROP_COMPLETE_DOMAIN: &[u8] = b"blinkim.quickdrop.complete.v1";
const QUICK_DROP_STREAM_ID_DOMAIN: &[u8] = b"blinkim.quickdrop.stream.v1";

pub(crate) struct QuickDropSendSource {
    pub(crate) session_id: [u8; 16],
    pub(crate) allowed_peer: DeviceId,
    pub(crate) local_path: PathBuf,
    pub(crate) size_bytes: u64,
    pub(crate) total_chunks: u32,
    pub(crate) file_key: [u8; 32],
    pub(crate) sent_chunks: HashSet<u32>,
}

struct QuickDropSessionRecord {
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

fn is_terminal_status(status: QuickDropStatus) -> bool {
    matches!(
        status,
        QuickDropStatus::Completed
            | QuickDropStatus::Declined
            | QuickDropStatus::Cancelled
            | QuickDropStatus::Failed
    )
}

/// Sanitize and normalize a Quick Drop relative path (`/`-separated).
/// Rejects path traversal (`..`), absolute paths, drive letters, control characters,
/// and cross-platform reserved filename characters.
pub fn sanitize_quick_drop_rel_path(raw: &str) -> BlinkResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "quick drop relative path cannot be empty".into(),
        ));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(BlinkError::InvalidArgument(
            "quick drop path contains control characters".into(),
        ));
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return Err(BlinkError::InvalidArgument(
            "quick drop path must be relative".into(),
        ));
    }
    let normalized = trimmed.replace('\\', "/");
    let mut clean_parts: Vec<&str> = Vec::new();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err(BlinkError::InvalidArgument(format!(
                "unsafe quick drop path segment: {raw}"
            )));
        }
        if part.contains(':')
            || part.contains('*')
            || part.contains('?')
            || part.contains('"')
            || part.contains('<')
            || part.contains('>')
            || part.contains('|')
        {
            return Err(BlinkError::InvalidArgument(format!(
                "invalid character in quick drop path: {raw}"
            )));
        }
        clean_parts.push(part);
    }
    if clean_parts.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "quick drop path has no filename".into(),
        ));
    }
    Ok(clean_parts.join("/"))
}

fn unique_dest_path(base_dir: &Path, rel_path: &str) -> BlinkResult<PathBuf> {
    let clean = sanitize_quick_drop_rel_path(rel_path)?;
    let mut candidate = base_dir.to_path_buf();
    for seg in clean.split('/') {
        candidate.push(seg);
    }
    if !candidate.exists() {
        return Ok(candidate);
    }
    let parent = candidate
        .parent()
        .ok_or_else(|| BlinkError::InvalidArgument("missing destination parent".into()))?;
    let stem = candidate
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let ext = candidate.extension().and_then(|e| e.to_str());
    for n in 1..10_000u32 {
        let name = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({n}).{e}"),
            _ => format!("{stem} ({n})"),
        };
        let next = parent.join(name);
        if !next.exists() {
            return Ok(next);
        }
    }
    Err(BlinkError::Storage(
        "could not allocate unique quick drop filename".into(),
    ))
}

fn guess_mime_type(path: &Path) -> String {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("heic" | "heif") => "image/heic",
        Some("svg") => "image/svg+xml",
        Some("mp4" | "m4v") => "video/mp4",
        Some("mov") => "video/quicktime",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("pdf") => "application/pdf",
        Some("zip") => "application/zip",
        Some("txt" | "log" | "md") => "text/plain",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
    .to_string()
}

fn collect_quick_drop_inputs(paths: &[String]) -> BlinkResult<Vec<(PathBuf, String)>> {
    if paths.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "at least one file or folder is required".into(),
        ));
    }
    let mut out: Vec<(PathBuf, String)> = Vec::new();
    let mut seen_rel: HashSet<String> = HashSet::new();

    for raw in paths {
        let path = PathBuf::from(raw);
        let meta = std::fs::symlink_metadata(&path).map_err(|e| {
            BlinkError::InvalidArgument(format!("cannot access path {}: {e}", path.display()))
        })?;
        if meta.file_type().is_symlink() {
            continue;
        }
        let root_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| BlinkError::InvalidArgument("invalid input path name".into()))?;
        let root_clean = sanitize_quick_drop_rel_path(root_name)?;
        if meta.is_file() {
            let rel = deduplicate_rel_path(&root_clean, &mut seen_rel);
            out.push((path, rel));
            if out.len() > QUICK_DROP_MAX_FILES_PER_SESSION {
                return Err(BlinkError::InvalidArgument(format!(
                    "too many files in one Quick Drop (limit {QUICK_DROP_MAX_FILES_PER_SESSION})"
                )));
            }
        } else if meta.is_dir() {
            walk_dir_recursive(&path, &root_clean, 0, &mut seen_rel, &mut out)?;
        }
    }
    if out.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "selected folder contains no files".into(),
        ));
    }
    Ok(out)
}

fn deduplicate_rel_path(rel: &str, seen: &mut HashSet<String>) -> String {
    if seen.insert(rel.to_string()) {
        return rel.to_string();
    }
    let p = Path::new(rel);
    let parent = p
        .parent()
        .and_then(|d| d.to_str())
        .filter(|s| !s.is_empty());
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = p.extension().and_then(|e| e.to_str());
    for idx in 1..10_000u32 {
        let fname = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({idx}).{e}"),
            _ => format!("{stem} ({idx})"),
        };
        let candidate = match parent {
            Some(dir) => format!("{dir}/{fname}"),
            None => fname,
        };
        if seen.insert(candidate.clone()) {
            return candidate;
        }
    }
    rel.to_string()
}

fn walk_dir_recursive(
    dir: &Path,
    rel_prefix: &str,
    depth: usize,
    seen: &mut HashSet<String>,
    out: &mut Vec<(PathBuf, String)>,
) -> BlinkResult<()> {
    if depth >= QUICK_DROP_MAX_DEPTH {
        return Err(BlinkError::InvalidArgument(
            "directory nesting too deep for Quick Drop".into(),
        ));
    }
    let mut entries: Vec<std::fs::DirEntry> = std::fs::read_dir(dir)
        .map_err(|e| BlinkError::Storage(format!("read directory failed: {e}")))?
        .flatten()
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let Some(name_str) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let Ok(clean_name) = sanitize_quick_drop_rel_path(&name_str) else {
            continue;
        };
        let next_rel = format!("{rel_prefix}/{clean_name}");
        let path = entry.path();
        if ft.is_dir() {
            walk_dir_recursive(&path, &next_rel, depth + 1, seen, out)?;
        } else if ft.is_file() {
            let rel = deduplicate_rel_path(&next_rel, seen);
            out.push((path, rel));
            if out.len() > QUICK_DROP_MAX_FILES_PER_SESSION {
                return Err(BlinkError::InvalidArgument(format!(
                    "too many files in one Quick Drop (limit {QUICK_DROP_MAX_FILES_PER_SESSION})"
                )));
            }
        }
    }
    Ok(())
}

fn build_file_meta_with_threshold(
    session_id: [u8; 16],
    file_index: usize,
    path: &Path,
    relative_path: String,
    prehash_limit: u64,
) -> BlinkResult<QuickDropFileMeta> {
    let file = File::open(path)
        .map_err(|e| BlinkError::InvalidArgument(format!("cannot open {}: {e}", path.display())))?;
    let size_bytes = file
        .metadata()
        .map_err(|e| BlinkError::Storage(format!("stat {} failed: {e}", path.display())))?
        .len();
    let file_key = FileChunkCipher::generate_file_key();
    let mime_type = guess_mime_type(path);

    if size_bytes == 0 {
        let empty_hash = *blake3::hash(&[]).as_bytes();
        return Ok(QuickDropFileMeta {
            transfer_id: empty_hash,
            relative_path,
            size_bytes: 0,
            mime_type,
            total_chunks: 0,
            file_key,
            blake3_verified: true,
        });
    }

    if size_bytes <= prehash_limit {
        let (hash, actual_size, total_chunks) = hash_stream(file, DEFAULT_CHUNK_SIZE)?;
        Ok(QuickDropFileMeta {
            transfer_id: hash,
            relative_path,
            size_bytes: actual_size,
            mime_type,
            total_chunks,
            file_key,
            blake3_verified: true,
        })
    } else {
        let total_chunks = u32::try_from(size_bytes.div_ceil(DEFAULT_CHUNK_SIZE as u64).max(1))
            .map_err(|_| BlinkError::InvalidArgument("file too large for Quick Drop".into()))?;
        let mut hasher = blake3::Hasher::new();
        hasher.update(QUICK_DROP_STREAM_ID_DOMAIN);
        hasher.update(&session_id);
        hasher.update(&(file_index as u64).to_be_bytes());
        hasher.update(&file_key);
        let transfer_id = *hasher.finalize().as_bytes();
        Ok(QuickDropFileMeta {
            transfer_id,
            relative_path,
            size_bytes,
            mime_type,
            total_chunks,
            file_key,
            blake3_verified: false,
        })
    }
}

fn quick_drop_offer_signing_bytes(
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

fn quick_drop_response_signing_bytes(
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

fn quick_drop_cancel_signing_bytes(session_id: &[u8; 16], sender_id: &DeviceId) -> Vec<u8> {
    let mut out = Vec::with_capacity(80);
    out.extend_from_slice(QUICK_DROP_CANCEL_DOMAIN);
    out.extend_from_slice(session_id);
    out.extend_from_slice(sender_id.as_bytes());
    out
}

fn quick_drop_complete_signing_bytes(session_id: &[u8; 16], receiver_id: &DeviceId) -> Vec<u8> {
    let mut out = Vec::with_capacity(80);
    out.extend_from_slice(QUICK_DROP_COMPLETE_DOMAIN);
    out.extend_from_slice(session_id);
    out.extend_from_slice(receiver_id.as_bytes());
    out
}

impl QuickDropState {
    fn insert_session(&mut self, record: QuickDropSessionRecord) {
        let sid = record.view.session_id;
        self.sessions.insert(sid, record);
        self.order.retain(|id| *id != sid);
        self.order.push_front(sid);
        self.trim_history();
    }

    fn trim_history(&mut self) {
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

    fn resolve_peer_for_quick_drop(&self, peer_id: DeviceId) -> Option<DeviceInfo> {
        if let Some(dev) = self.discovered.read().get(&peer_id).cloned() {
            return Some(dev);
        }
        self.store.get_device(peer_id).ok().flatten()
    }

    fn verify_quick_drop_peer(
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

    /// Send one or more files or folders directly to an online LAN peer via Quick Drop.
    /// Zero-copy: never copies into `blobs/` or writes to IM `messages` / `FTS5`.
    pub fn send_quick_drop(
        &self,
        peer_id: DeviceId,
        paths: Vec<String>,
    ) -> BlinkResult<QuickDropSessionView> {
        self.send_quick_drop_with_threshold(peer_id, paths, QUICK_DROP_PREHASH_LIMIT_BYTES)
    }

    pub(crate) fn send_quick_drop_with_threshold(
        &self,
        peer_id: DeviceId,
        paths: Vec<String>,
        prehash_limit: u64,
    ) -> BlinkResult<QuickDropSessionView> {
        if peer_id == self.self_device_id() {
            return Err(BlinkError::InvalidArgument(
                "cannot Quick Drop to self device".into(),
            ));
        }
        let addr = self
            .net
            .peer_addr(peer_id)
            .ok_or_else(|| BlinkError::Network("target device is offline".into()))?;
        let peer_info = self.resolve_peer_for_quick_drop(peer_id);
        let peer_name = peer_info
            .as_ref()
            .map(|d| d.nickname.clone())
            .unwrap_or_else(|| peer_id.short_fingerprint());
        let peer_trust = peer_info
            .as_ref()
            .map(|d| d.trust_level)
            .unwrap_or(TrustLevel::Unverified);

        let expanded = collect_quick_drop_inputs(&paths)?;
        let session_id = *uuid::Uuid::now_v7().as_bytes();

        let mut files = Vec::with_capacity(expanded.len());
        let mut sources = Vec::with_capacity(expanded.len());
        let mut total_bytes = 0u64;
        for (idx, (local_path, rel_path)) in expanded.into_iter().enumerate() {
            let meta = build_file_meta_with_threshold(
                session_id,
                idx,
                &local_path,
                rel_path,
                prehash_limit,
            )?;
            total_bytes = total_bytes.saturating_add(meta.size_bytes);
            sources.push((
                meta.transfer_id,
                QuickDropSendSource {
                    session_id,
                    allowed_peer: peer_id,
                    local_path,
                    size_bytes: meta.size_bytes,
                    total_chunks: meta.total_chunks,
                    file_key: meta.file_key,
                    sent_chunks: HashSet::new(),
                },
            ));
            files.push(meta);
        }

        let now_ms = current_wall_ms();
        let view = QuickDropSessionView {
            session_id,
            peer_id,
            peer_name,
            peer_trust,
            direction: QuickDropDirection::Sending,
            status: QuickDropStatus::PendingOffer,
            files: files.clone(),
            total_bytes,
            transferred_bytes: 0,
            completed_files: 0,
            save_dir: None,
            saved_paths: Vec::new(),
            error: None,
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
        };

        let active_transfer_ids: HashSet<[u8; 32]> =
            sources.iter().map(|(tid, _)| *tid).collect();
        {
            let mut guard = self.quick_drop.lock();
            for (tid, src) in sources {
                guard.send_sources.insert(tid, src);
            }
            guard.insert_session(QuickDropSessionRecord {
                view: view.clone(),
                peer_addr: Some(addr),
                active_transfer_ids,
                pending_file_indices: VecDeque::new(),
                file_progress_bytes: HashMap::new(),
                file_dest_paths: HashMap::new(),
                last_progress_emit: None,
            });
        }

        let self_id = self.self_device_id();
        let sig_bytes = quick_drop_offer_signing_bytes(&session_id, &self_id, total_bytes, &files);
        let signature = self.identity.sign(&sig_bytes).to_vec();
        let frame = ControlFrame::QuickDropOffer {
            session_id,
            sender_id: self_id,
            sender_name: self.device_name(),
            files,
            total_bytes,
            signature,
        };

        let _ = self.events_tx.send(BlinkEvent::QuickDropUpdated(view.clone()));

        let net = self.net.clone();
        let weak = self.self_weak.get().cloned();
        self.runtime.spawn(async move {
            if let Err(e) = net.send_control(addr, &frame).await {
                if let Some(client) = weak.and_then(|w| w.upgrade()) {
                    client.fail_quick_drop_session(session_id, format!("send offer failed: {e}"));
                }
            }
        });

        Ok(view)
    }

    /// Accept or decline an incoming Quick Drop offer.
    pub fn respond_quick_drop(
        &self,
        session_id: [u8; 16],
        accept: bool,
        save_dir: Option<PathBuf>,
    ) -> BlinkResult<QuickDropSessionView> {
        let target_dir = save_dir.unwrap_or_else(|| self.default_quick_drop_dir());
        let (peer_id, peer_addr, updated_view, files_to_start) = {
            let mut guard = self.quick_drop.lock();
            let rec = guard
                .sessions
                .get_mut(&session_id)
                .ok_or_else(|| BlinkError::NotFound("quick drop session not found".into()))?;
            if rec.view.direction != QuickDropDirection::Receiving {
                return Err(BlinkError::InvalidArgument(
                    "only receiving Quick Drop sessions can be responded to".into(),
                ));
            }
            if rec.view.status != QuickDropStatus::PendingOffer {
                return Err(BlinkError::InvalidArgument(
                    "quick drop offer is no longer pending".into(),
                ));
            }
            let peer_id = rec.view.peer_id;
            let peer_addr = self.net.peer_addr(peer_id).or(rec.peer_addr);
            rec.view.updated_at_ms = current_wall_ms();
            if !accept {
                rec.view.status = QuickDropStatus::Declined;
                (peer_id, peer_addr, rec.view.clone(), Vec::new())
            } else {
                std::fs::create_dir_all(&target_dir).map_err(|e| {
                    BlinkError::Storage(format!("create Quick Drop save dir failed: {e}"))
                })?;
                rec.view.status = QuickDropStatus::Transferring;
                rec.view.save_dir = Some(target_dir.to_string_lossy().to_string());
                rec.pending_file_indices = (0..rec.view.files.len()).collect();
                let mut to_start = Vec::new();
                while to_start.len() < QUICK_DROP_CONCURRENT_FILES {
                    let Some(idx) = rec.pending_file_indices.pop_front() else {
                        break;
                    };
                    if let Some(meta) = rec.view.files.get(idx).cloned() {
                        to_start.push((idx, meta));
                    }
                }
                (peer_id, peer_addr, rec.view.clone(), to_start)
            }
        };

        // Send signed accept/decline response frame.
        if let Some(addr) = peer_addr {
            let self_id = self.self_device_id();
            let sig_bytes = quick_drop_response_signing_bytes(&session_id, &self_id, accept);
            let frame = ControlFrame::QuickDropResponse {
                session_id,
                responder_id: self_id,
                accepted: accept,
                signature: self.identity.sign(&sig_bytes).to_vec(),
            };
            let net = self.net.clone();
            self.runtime.spawn(async move {
                let _ = net.send_control(addr, &frame).await;
            });
        }

        let _ = self
            .events_tx
            .send(BlinkEvent::QuickDropUpdated(updated_view.clone()));

        if accept {
            for (_, meta) in files_to_start {
                self.launch_quick_drop_file_download(session_id, peer_id, meta, &target_dir);
            }
        }

        Ok(updated_view)
    }

    /// Cancel an active or pending Quick Drop session (sender or receiver), cleaning up
    /// `.blinkpart` files and zero-copy send registrations and notifying the peer.
    pub fn cancel_quick_drop(&self, session_id: [u8; 16]) -> BlinkResult<()> {
        let (peer_addr, transfer_ids, updated_view) = {
            let mut guard = self.quick_drop.lock();
            let rec = guard
                .sessions
                .get_mut(&session_id)
                .ok_or_else(|| BlinkError::NotFound("quick drop session not found".into()))?;
            if is_terminal_status(rec.view.status) {
                return Ok(());
            }
            rec.view.status = QuickDropStatus::Cancelled;
            rec.view.updated_at_ms = current_wall_ms();
            rec.pending_file_indices.clear();
            let tids: Vec<[u8; 32]> = rec.active_transfer_ids.drain().collect();
            let peer_addr = self.net.peer_addr(rec.view.peer_id).or(rec.peer_addr);
            let view = rec.view.clone();
            for tid in &tids {
                guard.send_sources.remove(tid);
            }
            (peer_addr, tids, view)
        };

        for tid in transfer_ids {
            let _ = self.cancel_download(tid, false);
            self.evict_send_file_cache(&tid);
        }

        if let Some(addr) = peer_addr {
            let self_id = self.self_device_id();
            let sig_bytes = quick_drop_cancel_signing_bytes(&session_id, &self_id);
            let frame = ControlFrame::QuickDropCancel {
                session_id,
                sender_id: self_id,
                signature: self.identity.sign(&sig_bytes).to_vec(),
            };
            let net = self.net.clone();
            self.runtime.spawn(async move {
                let _ = net.send_control(addr, &frame).await;
            });
        }

        let _ = self.events_tx.send(BlinkEvent::QuickDropUpdated(updated_view));
        Ok(())
    }

    fn fail_quick_drop_session(&self, session_id: [u8; 16], err: String) {
        let (transfer_ids, updated) = {
            let mut guard = self.quick_drop.lock();
            let Some(rec) = guard.sessions.get_mut(&session_id) else {
                return;
            };
            if is_terminal_status(rec.view.status) {
                return;
            }
            rec.view.status = QuickDropStatus::Failed;
            rec.view.error = Some(err);
            rec.view.updated_at_ms = current_wall_ms();
            rec.pending_file_indices.clear();
            let tids: Vec<[u8; 32]> = rec.active_transfer_ids.drain().collect();
            let view = rec.view.clone();
            for tid in &tids {
                guard.send_sources.remove(tid);
            }
            (tids, view)
        };
        for tid in transfer_ids {
            let _ = self.cancel_download(tid, false);
            self.evict_send_file_cache(&tid);
        }
        let _ = self.events_tx.send(BlinkEvent::QuickDropUpdated(updated));
    }

    fn launch_quick_drop_file_download(
        &self,
        session_id: [u8; 16],
        peer_id: DeviceId,
        meta: QuickDropFileMeta,
        save_dir: &Path,
    ) {
        let dest_path = match unique_dest_path(save_dir, &meta.relative_path) {
            Ok(p) => p,
            Err(e) => {
                self.fail_quick_drop_session(session_id, format!("invalid target path: {e}"));
                return;
            }
        };
        if let Some(parent) = dest_path.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                self.fail_quick_drop_session(session_id, format!("create folder failed: {e}"));
                return;
            }
        }
        if meta.size_bytes == 0 {
            if let Err(e) = File::create(&dest_path) {
                self.fail_quick_drop_session(session_id, format!("create empty file failed: {e}"));
                return;
            }
            {
                let mut guard = self.quick_drop.lock();
                if let Some(rec) = guard.sessions.get_mut(&session_id) {
                    rec.file_dest_paths
                        .insert(meta.transfer_id, dest_path.clone());
                }
            }
            self.on_quick_drop_file_finished(session_id, meta.transfer_id, true);
            return;
        }

        {
            let mut guard = self.quick_drop.lock();
            let Some(rec) = guard.sessions.get_mut(&session_id) else {
                return;
            };
            if rec.view.status != QuickDropStatus::Transferring {
                return;
            }
            rec.active_transfer_ids.insert(meta.transfer_id);
            rec.file_dest_paths
                .insert(meta.transfer_id, dest_path.clone());
        }

        if let Err(e) = self.start_quick_drop_file_download(
            session_id,
            peer_id,
            meta.transfer_id,
            dest_path,
            meta.relative_path,
            meta.mime_type,
            meta.size_bytes,
            meta.total_chunks,
            meta.file_key,
            meta.blake3_verified,
        ) {
            self.fail_quick_drop_session(session_id, format!("start download failed: {e}"));
        }
    }

    pub(crate) fn find_quick_drop_send_source(
        &self,
        requester_id: DeviceId,
        transfer_id: &[u8; 32],
        file_key: &[u8; 32],
    ) -> Option<([u8; 16], String, u64, u32)> {
        let mut guard = self.quick_drop.lock();
        let src = guard.send_sources.get(transfer_id)?;
        if src.allowed_peer != requester_id || src.file_key != *file_key {
            return None;
        }
        let sid = src.session_id;
        let path = src.local_path.to_string_lossy().to_string();
        let size_bytes = src.size_bytes;
        let total_chunks = src.total_chunks;
        let rec = guard.sessions.get_mut(&sid)?;
        if !matches!(
            rec.view.status,
            QuickDropStatus::PendingOffer | QuickDropStatus::Transferring
        ) {
            return None;
        }
        if rec.view.status == QuickDropStatus::PendingOffer {
            rec.view.status = QuickDropStatus::Transferring;
            rec.view.updated_at_ms = current_wall_ms();
            let _ = self
                .events_tx
                .send(BlinkEvent::QuickDropUpdated(rec.view.clone()));
        }
        Some((sid, path, size_bytes, total_chunks))
    }

    pub(crate) fn on_quick_drop_chunk_sent(
        &self,
        session_id: [u8; 16],
        transfer_id: [u8; 32],
        chunk_index: u32,
        plain_bytes: u64,
    ) {
        let emit_view = {
            let mut guard = self.quick_drop.lock();
            let newly_sent = match guard.send_sources.get_mut(&transfer_id) {
                Some(src) if src.session_id == session_id => src.sent_chunks.insert(chunk_index),
                _ => false,
            };
            if !newly_sent {
                return;
            }
            let Some(rec) = guard.sessions.get_mut(&session_id) else {
                return;
            };
            if rec.view.status != QuickDropStatus::Transferring {
                return;
            }
            let entry = rec.file_progress_bytes.entry(transfer_id).or_insert(0);
            *entry = entry.saturating_add(plain_bytes);
            rec.view.transferred_bytes = rec
                .file_progress_bytes
                .values()
                .copied()
                .sum::<u64>()
                .min(rec.view.total_bytes);
            rec.view.updated_at_ms = current_wall_ms();
            let should_emit = rec
                .last_progress_emit
                .is_none_or(|t| t.elapsed() >= QUICK_DROP_PROGRESS_EMIT_INTERVAL);
            if should_emit {
                rec.last_progress_emit = Some(Instant::now());
                Some(rec.view.clone())
            } else {
                None
            }
        };
        if let Some(view) = emit_view {
            let _ = self.events_tx.send(BlinkEvent::QuickDropUpdated(view));
        }
    }

    pub(crate) fn on_quick_drop_download_progress(
        &self,
        session_id: [u8; 16],
        transfer_id: [u8; 32],
        chunk_bytes: u64,
    ) {
        let emit_view = {
            let mut guard = self.quick_drop.lock();
            let Some(rec) = guard.sessions.get_mut(&session_id) else {
                return;
            };
            if rec.view.status != QuickDropStatus::Transferring {
                return;
            }
            let entry = rec.file_progress_bytes.entry(transfer_id).or_insert(0);
            *entry = entry.saturating_add(chunk_bytes);
            rec.view.transferred_bytes = rec
                .file_progress_bytes
                .values()
                .copied()
                .sum::<u64>()
                .min(rec.view.total_bytes);
            rec.view.updated_at_ms = current_wall_ms();
            let should_emit = rec
                .last_progress_emit
                .is_none_or(|t| t.elapsed() >= QUICK_DROP_PROGRESS_EMIT_INTERVAL);
            if should_emit {
                rec.last_progress_emit = Some(Instant::now());
                Some(rec.view.clone())
            } else {
                None
            }
        };
        if let Some(view) = emit_view {
            let _ = self.events_tx.send(BlinkEvent::QuickDropUpdated(view));
        }
    }

    pub(crate) fn on_quick_drop_file_finished(
        &self,
        session_id: [u8; 16],
        transfer_id: [u8; 32],
        ok: bool,
    ) {
        if !ok {
            self.fail_quick_drop_session(session_id, "file transfer verification failed".into());
            return;
        }
        let (next_to_start, completed_notify, updated_view) = {
            let mut guard = self.quick_drop.lock();
            let Some(rec) = guard.sessions.get_mut(&session_id) else {
                return;
            };
            if rec.view.status != QuickDropStatus::Transferring {
                return;
            }
            rec.active_transfer_ids.remove(&transfer_id);
            if let Some(path) = rec.file_dest_paths.get(&transfer_id) {
                rec.view.saved_paths.push(path.to_string_lossy().to_string());
            }
            if let Some(meta) = rec.view.files.iter().find(|f| f.transfer_id == transfer_id) {
                rec.file_progress_bytes.insert(transfer_id, meta.size_bytes);
            }
            rec.view.completed_files = rec.view.completed_files.saturating_add(1);
            rec.view.transferred_bytes = rec
                .file_progress_bytes
                .values()
                .copied()
                .sum::<u64>()
                .min(rec.view.total_bytes);
            rec.view.updated_at_ms = current_wall_ms();

            if rec.view.completed_files as usize >= rec.view.files.len() {
                rec.view.status = QuickDropStatus::Completed;
                rec.view.transferred_bytes = rec.view.total_bytes;
                let peer_addr = self.net.peer_addr(rec.view.peer_id).or(rec.peer_addr);
                (None, peer_addr, rec.view.clone())
            } else {
                let next = rec.pending_file_indices.pop_front().and_then(|idx| {
                    let meta = rec.view.files.get(idx)?.clone();
                    let save_dir = PathBuf::from(rec.view.save_dir.as_deref()?);
                    Some((rec.view.peer_id, meta, save_dir))
                });
                (next, None, rec.view.clone())
            }
        };

        let _ = self.events_tx.send(BlinkEvent::QuickDropUpdated(updated_view));

        if let Some((peer_id, meta, save_dir)) = next_to_start {
            self.launch_quick_drop_file_download(session_id, peer_id, meta, &save_dir);
        } else if let Some(addr) = completed_notify {
            let self_id = self.self_device_id();
            let sig_bytes = quick_drop_complete_signing_bytes(&session_id, &self_id);
            let frame = ControlFrame::QuickDropComplete {
                session_id,
                receiver_id: self_id,
                signature: self.identity.sign(&sig_bytes).to_vec(),
            };
            let net = self.net.clone();
            self.runtime.spawn(async move {
                let _ = net.send_control(addr, &frame).await;
            });
        }
    }

    pub(crate) fn handle_quick_drop_offer(
        &self,
        peer_addr: SocketAddr,
        session_id: [u8; 16],
        sender_id: DeviceId,
        sender_name: String,
        files: Vec<QuickDropFileMeta>,
        total_bytes: u64,
        signature: Vec<u8>,
    ) {
        if files.is_empty() || files.len() > QUICK_DROP_MAX_FILES_PER_SESSION {
            return;
        }
        let sig_bytes = quick_drop_offer_signing_bytes(&session_id, &sender_id, total_bytes, &files);
        let Some(peer) = self.verify_quick_drop_peer(sender_id, &sig_bytes, &signature) else {
            return;
        };

        // Validate every relative path and chunk count before accepting or surfacing offer.
        let mut computed_total = 0u64;
        let mut sanitized_files = Vec::with_capacity(files.len());
        for mut f in files {
            let Ok(clean) = sanitize_quick_drop_rel_path(&f.relative_path) else {
                return;
            };
            let expected_chunks = if f.size_bytes == 0 {
                0
            } else {
                let Ok(c) = u32::try_from(f.size_bytes.div_ceil(DEFAULT_CHUNK_SIZE as u64).max(1))
                else {
                    return;
                };
                c
            };
            if f.total_chunks != expected_chunks {
                return;
            }
            f.relative_path = clean;
            computed_total = computed_total.saturating_add(f.size_bytes);
            sanitized_files.push(f);
        }
        if computed_total != total_bytes {
            return;
        }

        // Remember route for this peer in net table if not already present (without changing trust).
        if self.net.peer_addr(sender_id).is_none() {
            self.net.register_peer_addr(sender_id, peer_addr);
        }

        let now_ms = current_wall_ms();
        let display_name = if !sender_name.trim().is_empty() {
            sender_name
        } else {
            peer.nickname.clone()
        };
        let view = QuickDropSessionView {
            session_id,
            peer_id: sender_id,
            peer_name: display_name,
            peer_trust: peer.trust_level,
            direction: QuickDropDirection::Receiving,
            status: QuickDropStatus::PendingOffer,
            files: sanitized_files,
            total_bytes,
            transferred_bytes: 0,
            completed_files: 0,
            save_dir: None,
            saved_paths: Vec::new(),
            error: None,
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
        };

        let should_auto_accept = {
            let mut guard = self.quick_drop.lock();
            if guard.sessions.contains_key(&session_id) {
                return;
            }
            let policy = guard.policy;
            guard.insert_session(QuickDropSessionRecord {
                view: view.clone(),
                peer_addr: Some(peer_addr),
                active_transfer_ids: HashSet::new(),
                pending_file_indices: VecDeque::new(),
                file_progress_bytes: HashMap::new(),
                file_dest_paths: HashMap::new(),
                last_progress_emit: None,
            });
            match policy {
                QuickDropReceivePolicy::AutoAcceptSelf => {
                    peer.trust_level == TrustLevel::SelfCluster
                }
                QuickDropReceivePolicy::AutoAcceptAll => true,
                QuickDropReceivePolicy::AlwaysAsk => false,
            }
        };

        if should_auto_accept {
            let _ = self.respond_quick_drop(session_id, true, None);
        } else {
            let _ = self.events_tx.send(BlinkEvent::QuickDropOffered(view));
        }
    }

    pub(crate) fn handle_quick_drop_response(
        &self,
        session_id: [u8; 16],
        responder_id: DeviceId,
        accepted: bool,
        signature: Vec<u8>,
    ) {
        let sig_bytes = quick_drop_response_signing_bytes(&session_id, &responder_id, accepted);
        if self
            .verify_quick_drop_peer(responder_id, &sig_bytes, &signature)
            .is_none()
        {
            return;
        }
        let (cleanup_tids, updated_view) = {
            let mut guard = self.quick_drop.lock();
            let Some(rec) = guard.sessions.get_mut(&session_id) else {
                return;
            };
            if rec.view.direction != QuickDropDirection::Sending
                || rec.view.peer_id != responder_id
                || is_terminal_status(rec.view.status)
            {
                return;
            }
            rec.view.updated_at_ms = current_wall_ms();
            if accepted {
                rec.view.status = QuickDropStatus::Transferring;
                (Vec::new(), rec.view.clone())
            } else {
                rec.view.status = QuickDropStatus::Declined;
                let tids: Vec<[u8; 32]> = rec.active_transfer_ids.drain().collect();
                let view = rec.view.clone();
                for tid in &tids {
                    guard.send_sources.remove(tid);
                }
                (tids, view)
            }
        };
        for tid in cleanup_tids {
            self.evict_send_file_cache(&tid);
        }
        let _ = self.events_tx.send(BlinkEvent::QuickDropUpdated(updated_view));
    }

    pub(crate) fn handle_quick_drop_cancel(
        &self,
        session_id: [u8; 16],
        sender_id: DeviceId,
        signature: Vec<u8>,
    ) {
        let sig_bytes = quick_drop_cancel_signing_bytes(&session_id, &sender_id);
        if self
            .verify_quick_drop_peer(sender_id, &sig_bytes, &signature)
            .is_none()
        {
            return;
        }
        let (transfer_ids, updated_view) = {
            let mut guard = self.quick_drop.lock();
            let Some(rec) = guard.sessions.get_mut(&session_id) else {
                return;
            };
            if rec.view.peer_id != sender_id || is_terminal_status(rec.view.status) {
                return;
            }
            rec.view.status = QuickDropStatus::Cancelled;
            rec.view.updated_at_ms = current_wall_ms();
            rec.pending_file_indices.clear();
            let tids: Vec<[u8; 32]> = rec.active_transfer_ids.drain().collect();
            let view = rec.view.clone();
            for tid in &tids {
                guard.send_sources.remove(tid);
            }
            (tids, view)
        };
        for tid in transfer_ids {
            let _ = self.cancel_download(tid, false);
            self.evict_send_file_cache(&tid);
        }
        let _ = self.events_tx.send(BlinkEvent::QuickDropUpdated(updated_view));
    }

    pub(crate) fn handle_quick_drop_complete(
        &self,
        session_id: [u8; 16],
        receiver_id: DeviceId,
        signature: Vec<u8>,
    ) {
        let sig_bytes = quick_drop_complete_signing_bytes(&session_id, &receiver_id);
        if self
            .verify_quick_drop_peer(receiver_id, &sig_bytes, &signature)
            .is_none()
        {
            return;
        }
        let (cleanup_tids, updated_view) = {
            let mut guard = self.quick_drop.lock();
            let Some(rec) = guard.sessions.get_mut(&session_id) else {
                return;
            };
            if rec.view.direction != QuickDropDirection::Sending
                || rec.view.peer_id != receiver_id
                || is_terminal_status(rec.view.status)
            {
                return;
            }
            rec.view.status = QuickDropStatus::Completed;
            rec.view.completed_files = rec.view.files.len() as u32;
            rec.view.transferred_bytes = rec.view.total_bytes;
            rec.view.updated_at_ms = current_wall_ms();
            let tids: Vec<[u8; 32]> = rec.active_transfer_ids.drain().collect();
            let view = rec.view.clone();
            for tid in &tids {
                guard.send_sources.remove(tid);
            }
            (tids, view)
        };
        for tid in cleanup_tids {
            self.evict_send_file_cache(&tid);
        }
        let _ = self.events_tx.send(BlinkEvent::QuickDropUpdated(updated_view));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BlinkConfig, MemoryAdapters};
    use blink_core::DEFAULT_AUTO_DOWNLOAD_LIMIT;
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    struct TestTempDir(PathBuf);
    impl TestTempDir {
        fn new(tag: &str) -> Self {
            static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let pid = std::process::id();
            let now = current_wall_ms();
            let path = std::env::temp_dir().join(format!("blinkim_qd_{tag}_{pid}_{now}_{seq}"));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TestTempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn start_disk_node(name: &str, data_dir: &Path) -> Arc<BlinkClient> {
        let adapt = Arc::new(MemoryAdapters::default());
        BlinkClient::start(
            BlinkConfig {
                data_dir: data_dir.to_string_lossy().into_owned(),
                device_name: name.into(),
                listen_port: 0,
                auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
                enable_lan_discovery: false,
            },
            adapt,
        )
        .unwrap()
    }

    fn connect_nodes(a: &Arc<BlinkClient>, b: &Arc<BlinkClient>, trust: TrustLevel) {
        let addr_a = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), a.local_addr().port());
        let addr_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), b.local_addr().port());
        let mut info_a = a.store.get_device(a.self_device_id()).unwrap().unwrap();
        let mut info_b = b.store.get_device(b.self_device_id()).unwrap().unwrap();
        for dev in [&mut info_a, &mut info_b] {
            dev.is_self = false;
            dev.trust_level = trust;
        }
        a.add_manual_peer(info_b.clone(), addr_b).unwrap();
        b.add_manual_peer(info_a.clone(), addr_a).unwrap();
        if trust != TrustLevel::Unverified {
            info_b.last_ip = Some(addr_b.ip().to_string());
            info_b.port = addr_b.port();
            info_b.online = true;
            a.store.upsert_device(&info_b).unwrap();
            a.discovered.write().insert(info_b.device_id, info_b);

            info_a.last_ip = Some(addr_a.ip().to_string());
            info_a.port = addr_a.port();
            info_a.online = true;
            b.store.upsert_device(&info_a).unwrap();
            b.discovered.write().insert(info_a.device_id, info_a);
        }
    }

    fn wait_session_status(
        client: &Arc<BlinkClient>,
        session_id: [u8; 16],
        want: QuickDropStatus,
        timeout: Duration,
    ) -> QuickDropSessionView {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(s) = client
                .list_quick_drop_sessions()
                .into_iter()
                .find(|s| s.session_id == session_id)
            {
                if s.status == want {
                    return s;
                }
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for QuickDrop status {:?}, current sessions: {:?}",
                want,
                client.list_quick_drop_sessions()
            );
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    #[test]
    fn quick_drop_path_sanitization_blocks_traversal_and_normalizes() {
        assert_eq!(
            sanitize_quick_drop_rel_path("project/src/main.rs").unwrap(),
            "project/src/main.rs"
        );
        assert_eq!(
            sanitize_quick_drop_rel_path(r"folder\sub\doc.pdf").unwrap(),
            "folder/sub/doc.pdf"
        );
        assert!(sanitize_quick_drop_rel_path("../secret.txt").is_err());
        assert!(sanitize_quick_drop_rel_path("a/../../etc/passwd").is_err());
        assert!(sanitize_quick_drop_rel_path("/etc/passwd").is_err());
        assert!(sanitize_quick_drop_rel_path(r"C:\Windows\win.ini").is_err());
        assert!(sanitize_quick_drop_rel_path("bad\0name.txt").is_err());
        assert!(sanitize_quick_drop_rel_path("").is_err());
        assert!(sanitize_quick_drop_rel_path(".").is_err());
    }

    #[test]
    fn quick_drop_self_cluster_auto_accept_multifile_and_folder_zero_im_storage() {
        let tmp = TestTempDir::new("self_cluster");
        let dir_a = tmp.path().join("node_a");
        let dir_b = tmp.path().join("node_b");
        let save_b = tmp.path().join("downloads_b");
        let src_dir = tmp.path().join("src_payload");
        std::fs::create_dir_all(src_dir.join("bundle/nested")).unwrap();

        let standalone = tmp.path().join("readme.txt");
        std::fs::write(&standalone, b"hello quick drop standalone").unwrap();
        let nested_file = src_dir.join("bundle/nested/data.bin");
        let nested_bytes: Vec<u8> = (0..(128 * 1024)).map(|i| (i % 251) as u8).collect();
        std::fs::write(&nested_file, &nested_bytes).unwrap();
        let empty_file = src_dir.join("bundle/empty.txt");
        std::fs::write(&empty_file, b"").unwrap();

        let a = start_disk_node("Mac-A", &dir_a);
        let b = start_disk_node("Phone-B", &dir_b);
        b.set_quick_drop_save_dir(Some(save_b.clone()));
        connect_nodes(&a, &b, TrustLevel::SelfCluster);

        let session = a
            .send_quick_drop(
                b.self_device_id(),
                vec![
                    standalone.to_string_lossy().into_owned(),
                    src_dir.join("bundle").to_string_lossy().into_owned(),
                ],
            )
            .unwrap();
        assert_eq!(session.files.len(), 3);
        assert!(session.files.iter().all(|f| f.blake3_verified));

        let recv_done =
            wait_session_status(&b, session.session_id, QuickDropStatus::Completed, Duration::from_secs(10));
        let send_done =
            wait_session_status(&a, session.session_id, QuickDropStatus::Completed, Duration::from_secs(10));
        assert_eq!(recv_done.completed_files, 3);
        assert_eq!(send_done.completed_files, 3);

        // Verify exact folder tree & file contents on receiver disk
        assert_eq!(
            std::fs::read(save_b.join("readme.txt")).unwrap(),
            b"hello quick drop standalone"
        );
        assert_eq!(
            std::fs::read(save_b.join("bundle/nested/data.bin")).unwrap(),
            nested_bytes
        );
        assert_eq!(std::fs::read(save_b.join("bundle/empty.txt")).unwrap(), b"");

        // Verify ZERO IM storage footprint (no blobs on disk, no DB blobs, no IM messages)
        assert_eq!(std::fs::read_dir(dir_a.join("blobs")).unwrap().count(), 0);
        assert_eq!(std::fs::read_dir(dir_b.join("blobs")).unwrap().count(), 0);
        assert!(a.store.list_blobs(100).unwrap().is_empty());
        assert!(b.store.list_blobs(100).unwrap().is_empty());
        for conv in a.list_conversations().unwrap() {
            assert!(a.list_messages(conv.conv_id, None, 50).unwrap().is_empty());
        }
        for conv in b.list_conversations().unwrap() {
            assert!(b.list_messages(conv.conv_id, None, 50).unwrap().is_empty());
        }

        // Sending same filename again creates unique suffixed copy without overwriting
        let session2 = a
            .send_quick_drop(
                b.self_device_id(),
                vec![standalone.to_string_lossy().into_owned()],
            )
            .unwrap();
        let recv2 = wait_session_status(
            &b,
            session2.session_id,
            QuickDropStatus::Completed,
            Duration::from_secs(10),
        );
        assert_eq!(recv2.saved_paths.len(), 1);
        assert!(recv2.saved_paths[0].ends_with("readme (1).txt"));
        assert!(save_b.join("readme (1).txt").is_file());

        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn quick_drop_large_file_streaming_mode_skips_prehash_and_matches_bytes() {
        let tmp = TestTempDir::new("streaming");
        let dir_a = tmp.path().join("node_a");
        let dir_b = tmp.path().join("node_b");
        let save_b = tmp.path().join("downloads_b");

        let large_file = tmp.path().join("big_video.bin");
        let payload: Vec<u8> = (0..(2 * 1024 * 1024 + 345_678))
            .map(|i| ((i * 31 + 7) % 256) as u8)
            .collect();
        std::fs::write(&large_file, &payload).unwrap();

        let a = start_disk_node("Mac-A", &dir_a);
        let b = start_disk_node("Mac-B", &dir_b);
        b.set_quick_drop_save_dir(Some(save_b.clone()));
        connect_nodes(&a, &b, TrustLevel::SelfCluster);

        // Force streaming mode using a 512 KiB threshold
        let session = a
            .send_quick_drop_with_threshold(
                b.self_device_id(),
                vec![large_file.to_string_lossy().into_owned()],
                512 * 1024,
            )
            .unwrap();
        assert_eq!(session.files.len(), 1);
        assert!(!session.files[0].blake3_verified);

        wait_session_status(&b, session.session_id, QuickDropStatus::Completed, Duration::from_secs(15));
        wait_session_status(&a, session.session_id, QuickDropStatus::Completed, Duration::from_secs(15));

        let received = std::fs::read(save_b.join("big_video.bin")).unwrap();
        assert_eq!(received.len(), payload.len());
        assert_eq!(received, payload);

        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn quick_drop_unverified_peer_requires_confirm_and_never_elevates_trust() {
        let tmp = TestTempDir::new("unverified");
        let dir_a = tmp.path().join("node_a");
        let dir_b = tmp.path().join("node_b");
        let save_b = tmp.path().join("downloads_b");

        let sample = tmp.path().join("notes.txt");
        std::fs::write(&sample, b"unverified peer payload").unwrap();

        let a = start_disk_node("Guest-A", &dir_a);
        let b = start_disk_node("Host-B", &dir_b);
        b.set_quick_drop_save_dir(Some(save_b.clone()));
        connect_nodes(&a, &b, TrustLevel::Unverified);

        // Default policy is AutoAcceptSelf -> Unverified peer must pause in PendingOffer
        assert_eq!(
            b.quick_drop_receive_policy(),
            QuickDropReceivePolicy::AutoAcceptSelf
        );
        let s1 = a
            .send_quick_drop(
                b.self_device_id(),
                vec![sample.to_string_lossy().into_owned()],
            )
            .unwrap();
        wait_session_status(&b, s1.session_id, QuickDropStatus::PendingOffer, Duration::from_secs(5));

        // Accept -> transfer succeeds, trust level remains Unverified
        b.respond_quick_drop(s1.session_id, true, None).unwrap();
        wait_session_status(&b, s1.session_id, QuickDropStatus::Completed, Duration::from_secs(10));
        wait_session_status(&a, s1.session_id, QuickDropStatus::Completed, Duration::from_secs(10));
        assert_eq!(
            std::fs::read(save_b.join("notes.txt")).unwrap(),
            b"unverified peer payload"
        );
        let peer_after = b.store.get_device(a.self_device_id()).unwrap().unwrap();
        assert_eq!(peer_after.trust_level, TrustLevel::Unverified);

        // Decline path
        let s2 = a
            .send_quick_drop(
                b.self_device_id(),
                vec![sample.to_string_lossy().into_owned()],
            )
            .unwrap();
        wait_session_status(&b, s2.session_id, QuickDropStatus::PendingOffer, Duration::from_secs(5));
        b.respond_quick_drop(s2.session_id, false, None).unwrap();
        wait_session_status(&b, s2.session_id, QuickDropStatus::Declined, Duration::from_secs(5));
        wait_session_status(&a, s2.session_id, QuickDropStatus::Declined, Duration::from_secs(5));

        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn quick_drop_receive_policies_and_cancel() {
        let tmp = TestTempDir::new("policy");
        let dir_a = tmp.path().join("node_a");
        let dir_b = tmp.path().join("node_b");
        let save_b = tmp.path().join("downloads_b");

        let sample = tmp.path().join("clip.txt");
        std::fs::write(&sample, b"policy test").unwrap();

        let a = start_disk_node("Mac-A", &dir_a);
        let b = start_disk_node("Phone-B", &dir_b);
        b.set_quick_drop_save_dir(Some(save_b.clone()));
        connect_nodes(&a, &b, TrustLevel::SelfCluster);

        // AlwaysAsk forces PendingOffer even for SelfCluster; cancel notifies both sides
        b.set_quick_drop_receive_policy(QuickDropReceivePolicy::AlwaysAsk);
        let s1 = a
            .send_quick_drop(
                b.self_device_id(),
                vec![sample.to_string_lossy().into_owned()],
            )
            .unwrap();
        wait_session_status(&b, s1.session_id, QuickDropStatus::PendingOffer, Duration::from_secs(5));
        a.cancel_quick_drop(s1.session_id).unwrap();
        wait_session_status(&a, s1.session_id, QuickDropStatus::Cancelled, Duration::from_secs(5));
        wait_session_status(&b, s1.session_id, QuickDropStatus::Cancelled, Duration::from_secs(5));

        // AutoAcceptAll accepts even Unverified peer automatically
        let c = start_disk_node("Guest-C", &tmp.path().join("node_c"));
        connect_nodes(&c, &b, TrustLevel::Unverified);
        b.set_quick_drop_receive_policy(QuickDropReceivePolicy::AutoAcceptAll);
        let s2 = c
            .send_quick_drop(
                b.self_device_id(),
                vec![sample.to_string_lossy().into_owned()],
            )
            .unwrap();
        wait_session_status(&b, s2.session_id, QuickDropStatus::Completed, Duration::from_secs(10));
        wait_session_status(&c, s2.session_id, QuickDropStatus::Completed, Duration::from_secs(10));

        a.shutdown();
        b.shutdown();
        c.shutdown();
    }
}
