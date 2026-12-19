//! Chunked BLAKE3 blob transfer engine, cancellation, and managed-cache garbage collection.
//!
//! Splits transfers into `DEFAULT_CHUNK_SIZE` (1 MiB) XChaCha20-Poly1305 chunks with:
//! - Batched `BlobFrame::RequestChunks` scheduling (up to `MAX_REQUEST_CHUNKS_PER_FRAME` per frame)
//! - Pipelined sender-side read + in-place encryption + raw `StreamKind::BlobChunkRaw` framing
//! - Receiver-side cached `FileChunkCipher` + in-place decryption + bitmap resume in `.blinkpart`
//! - Managed vs. external (`is_managed`) blob GC that never deletes user-chosen download paths

use super::{BlinkClient, MAX_CONCURRENT_CHUNK_REQUESTS};
use blink_core::{
    current_wall_ms, BlinkError, BlinkEvent, BlinkResult, BlobFrame, BlobGcReport, BlobRecord,
    BlobStorageStats, DeviceId, DEFAULT_CHUNK_SIZE, MAX_REQUEST_CHUNKS_PER_FRAME,
};
use blink_crypto::{hash_stream, FileChunkCipher};
use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
#[cfg(not(any(unix, windows)))]
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::{mpsc, Notify};

pub(crate) const MAX_OPEN_SEND_FILES: usize = 8;
pub(crate) const ORPHAN_PART_MAX_AGE_SECS: u64 = 24 * 60 * 60;
/// Default managed blob cache quota enforced by automatic startup GC (1 GiB).
pub const DEFAULT_MANAGED_BLOB_QUOTA_BYTES: u64 = 1024 * 1024 * 1024;
/// Default minimum age before unreferenced managed blobs are automatically removed (24h).
pub const DEFAULT_ORPHAN_MIN_AGE_SECS: u64 = ORPHAN_PART_MAX_AGE_SECS;

const CHUNK_REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const DOWNLOAD_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const BITMAP_PERSIST_INTERVAL: Duration = Duration::from_millis(500);
const TRANSFER_PROGRESS_MIN_INTERVAL: Duration = Duration::from_millis(100);
const MAX_CLIPBOARD_CHUNKS: u32 = 128;
const AEAD_TAG_LEN: usize = 16;
const SEND_PIPELINE_DEPTH: usize = 4;
const CANCEL_TOMBSTONE_TTL: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug)]
pub(crate) struct QuickDropDownloadMeta {
    pub(crate) session_id: [u8; 16],
    pub(crate) verify_blake3: bool,
}

pub(crate) struct ActiveDownload {
    pub(crate) dest_path: PathBuf,
    pub(crate) part_path: PathBuf,
    pub(crate) part_file: Option<Arc<File>>,
    pub(crate) file_key: [u8; 32],
    pub(crate) cipher: Arc<FileChunkCipher>,
    pub(crate) is_managed: bool,
    pub(crate) quick_drop: Option<QuickDropDownloadMeta>,
    pub(crate) file_name: String,
    pub(crate) mime_type: String,
    pub(crate) size_bytes: u64,
    pub(crate) expected_size: Option<u64>,
    pub(crate) total_chunks: u32,
    pub(crate) known_total: bool,
    pub(crate) received_bitmap: Vec<u8>,
    pub(crate) received_count: u32,
    pub(crate) in_flight: HashMap<u32, Instant>,
    pub(crate) next_scan_idx: u32,
    pub(crate) notify: Arc<Notify>,
    pub(crate) scheduler_running: bool,
    pub(crate) verifying: bool,
    pub(crate) sender_id: DeviceId,
    pub(crate) auto_write_clipboard: bool,
    pub(crate) last_progress_emit: Option<Instant>,
    pub(crate) last_bitmap_persist: Instant,
    pub(crate) last_progress_at: Instant,
}

fn bitmap_byte_len(total_chunks: u32) -> usize {
    (total_chunks as usize).div_ceil(8)
}

fn bitmap_get(bitmap: &[u8], idx: u32) -> bool {
    let i = idx as usize;
    bitmap.get(i / 8).is_some_and(|b| (b & (1u8 << (i % 8))) != 0)
}

fn bitmap_set(bitmap: &mut [u8], idx: u32) -> bool {
    let i = idx as usize;
    if let Some(b) = bitmap.get_mut(i / 8) {
        let mask = 1u8 << (i % 8);
        if (*b & mask) == 0 {
            *b |= mask;
            return true;
        }
    }
    false
}

fn bitmap_count(bitmap: &[u8], total_chunks: u32) -> u32 {
    let full_bytes = (total_chunks / 8) as usize;
    let mut count: u32 = bitmap.iter().take(full_bytes).map(|b| b.count_ones()).sum();
    let rem = (total_chunks % 8) as u8;
    if rem > 0 {
        if let Some(&b) = bitmap.get(full_bytes) {
            count += (b & ((1u8 << rem) - 1)).count_ones();
        }
    }
    count
}

fn bitmap_clear_trailing(bitmap: &mut [u8], total_chunks: u32) {
    let rem = (total_chunks % 8) as u8;
    if rem > 0 {
        let last = (total_chunks / 8) as usize;
        if let Some(b) = bitmap.get_mut(last) {
            *b &= (1u8 << rem) - 1;
        }
    }
}

pub(crate) fn part_path_for(dest_path: &Path) -> PathBuf {
    let mut os = dest_path.as_os_str().to_os_string();
    os.push(".blinkpart");
    PathBuf::from(os)
}

fn read_chunk_at_with_spare(
    file: &File,
    offset: u64,
    max_len: usize,
    extra_cap: usize,
) -> std::io::Result<Vec<u8>> {
    let mut buf = Vec::with_capacity(max_len.saturating_add(extra_cap));
    buf.resize(max_len, 0);
    let mut read_total = 0usize;
    while read_total < max_len {
        #[cfg(unix)]
        let res = {
            use std::os::unix::fs::FileExt;
            file.read_at(&mut buf[read_total..], offset + read_total as u64)
        };
        #[cfg(windows)]
        let res = {
            use std::os::windows::fs::FileExt;
            file.seek_read(&mut buf[read_total..], offset + read_total as u64)
        };
        #[cfg(not(any(unix, windows)))]
        let res = {
            let mut f = file.try_clone()?;
            f.seek(SeekFrom::Start(offset + read_total as u64))?;
            f.read(&mut buf[read_total..])
        };
        match res {
            Ok(0) => break,
            Ok(n) => read_total += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    buf.truncate(read_total);
    Ok(buf)
}

fn write_chunk_at(file: &File, offset: u64, data: &[u8]) -> std::io::Result<()> {
    let mut written = 0usize;
    while written < data.len() {
        #[cfg(unix)]
        let res = {
            use std::os::unix::fs::FileExt;
            file.write_at(&data[written..], offset + written as u64)
        };
        #[cfg(windows)]
        let res = {
            use std::os::windows::fs::FileExt;
            file.seek_write(&data[written..], offset + written as u64)
        };
        #[cfg(not(any(unix, windows)))]
        let res = {
            let mut f = file.try_clone()?;
            f.seek(SeekFrom::Start(offset + written as u64))?;
            f.write(&data[written..])
        };
        match res {
            Ok(0) => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::WriteZero,
                    "failed to write whole chunk",
                ));
            }
            Ok(n) => written += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn rename_replacing(from: &Path, to: &Path) -> std::io::Result<()> {
    #[cfg(not(windows))]
    {
        std::fs::rename(from, to)
    }
    #[cfg(windows)]
    {
        let mut last_err = None;
        for attempt in 0..5 {
            if to.exists() {
                let _ = std::fs::remove_file(to);
            }
            match std::fs::rename(from, to) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    last_err = Some(e);
                    if attempt < 4 {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                }
            }
        }
        Err(last_err.unwrap_or_else(|| std::io::Error::other("rename failed")))
    }
}

fn remove_file_and_measure(path: &Path) -> Option<u64> {
    let size = std::fs::metadata(path).ok().map(|m| m.len()).unwrap_or(0);
    std::fs::remove_file(path).ok().map(|()| size)
}

fn sweep_part_dir(
    dir: &Path,
    depth: u8,
    min_age: Duration,
    now: SystemTime,
    active_parts: &HashSet<PathBuf>,
    removed_count: &mut u64,
    freed_bytes: &mut u64,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let path = entry.path();
        if ft.is_dir() {
            if depth > 0 {
                sweep_part_dir(
                    &path,
                    depth - 1,
                    min_age,
                    now,
                    active_parts,
                    removed_count,
                    freed_bytes,
                );
            }
            continue;
        }
        if !ft.is_file() {
            continue;
        }
        let is_part = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".blinkpart"));
        if !is_part || active_parts.contains(&path) {
            continue;
        }
        if !min_age.is_zero() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let Ok(modified) = meta.modified() else {
                continue;
            };
            let age = now.duration_since(modified).unwrap_or(Duration::ZERO);
            if age < min_age {
                continue;
            }
        }
        if let Some(sz) = remove_file_and_measure(&path) {
            *removed_count += 1;
            *freed_bytes = freed_bytes.saturating_add(sz);
        }
    }
}

struct VerifyJob {
    part_path: PathBuf,
    dest_path: PathBuf,
    file_name: String,
    mime_type: String,
    expected_size: Option<u64>,
    total_chunks: u32,
    sender_id: DeviceId,
    auto_write_clipboard: bool,
    is_managed: bool,
    quick_drop: Option<QuickDropDownloadMeta>,
}

impl BlinkClient {
    /// Request a chunked BLAKE3 file download from a peer with bounded concurrency,
    /// batched chunk requests, bitmap resume, instant LAN dedup, and final BLAKE3 verification.
    #[allow(clippy::too_many_arguments)]
    pub fn request_file_download(
        &self,
        peer_id: DeviceId,
        blake3_hash: [u8; 32],
        file_name: String,
        size_bytes: u64,
        total_chunks: u32,
        file_key: [u8; 32],
        dest_dir: PathBuf,
    ) -> BlinkResult<PathBuf> {
        let expected_chunks = u32::try_from(size_bytes.div_ceil(DEFAULT_CHUNK_SIZE as u64).max(1))
            .map_err(|_| BlinkError::InvalidArgument("file too large".into()))?;
        if total_chunks != 0 && total_chunks != expected_chunks {
            return Err(BlinkError::InvalidArgument(format!(
                "invalid chunk count: expected {expected_chunks}, got {total_chunks}"
            )));
        }
        let total_chunks = expected_chunks;

        // Serialize cache checks and registration with active transfer state.
        let mut downloads = self.active_downloads.lock();
        let existing = self.store.find_blob(&blake3_hash)?;
        if let Some(ref rec) = existing {
            if rec.total_chunks > 0 && rec.received_chunks >= rec.total_chunks {
                if let Some(ref lp) = rec.local_path {
                    if std::fs::metadata(lp).is_ok_and(|m| m.is_file() && m.len() == size_bytes) {
                        let _ = self.store.touch_blob_access(&blake3_hash);
                        return Ok(PathBuf::from(lp));
                    }
                }
            }
        }
        if self.net.peer_addr(peer_id).is_none() {
            return Err(BlinkError::Network("peer address unknown".into()));
        }
        // Android providers commonly reuse names (e.g. image.jpg). Keep each
        // download separate so a later attachment cannot replace an earlier preview.
        #[cfg(target_os = "android")]
        let dest_dir = dest_dir.join(hex::encode(blake3_hash));
        std::fs::create_dir_all(&dest_dir)
            .map_err(|e| BlinkError::Storage(format!("create download dir failed: {e}")))?;
        let base_name = Path::new(&file_name)
            .file_name()
            .ok_or_else(|| BlinkError::InvalidArgument("missing attachment name".into()))?;
        let dest_path = dest_dir.join(base_name);
        let mime_type = existing
            .as_ref()
            .map(|r| r.mime_type.clone())
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| "application/octet-stream".into());

        let mut resumed = false;
        let mut inserted_new = false;
        let (dest_path, received_now, spawn_notify, wake_notify) =
            if let Some(entry) = downloads.get_mut(&blake3_hash) {
                entry.last_progress_at = Instant::now();
                let spawn_notify = if !entry.scheduler_running && !entry.verifying {
                    entry.scheduler_running = true;
                    Some(entry.notify.clone())
                } else {
                    None
                };
                (
                    entry.dest_path.clone(),
                    entry.received_count,
                    spawn_notify,
                    entry.notify.clone(),
                )
            } else {
                let part_path = part_path_for(&dest_path);
                let expected_bm_len = bitmap_byte_len(total_chunks);
                let saved_bm = self.store.get_blob_chunk_bitmap(&blake3_hash).ok().flatten();
                let mut bitmap = vec![0u8; expected_bm_len];
                let mut received_count = 0u32;
                let part_matches = std::fs::metadata(&part_path)
                    .is_ok_and(|m| m.is_file() && m.len() == size_bytes);
                if let Some(bm) = saved_bm {
                    if part_matches && bm.len() == expected_bm_len {
                        let mut candidate = bm;
                        bitmap_clear_trailing(&mut candidate, total_chunks);
                        let cnt = bitmap_count(&candidate, total_chunks);
                        if cnt > 0 && cnt < total_chunks {
                            bitmap = candidate;
                            received_count = cnt;
                            resumed = true;
                        }
                    }
                }
                let file = (|| -> std::io::Result<File> {
                    if resumed {
                        OpenOptions::new().read(true).write(true).open(&part_path)
                    } else {
                        let f = OpenOptions::new()
                            .create(true)
                            .truncate(true)
                            .read(true)
                            .write(true)
                            .open(&part_path)?;
                        f.set_len(size_bytes)?;
                        Ok(f)
                    }
                })()
                .map_err(|e| BlinkError::Storage(format!("open part file failed: {e}")))?;
                let now = Instant::now();
                let notify = Arc::new(Notify::new());
                downloads.insert(
                    blake3_hash,
                    ActiveDownload {
                        dest_path: dest_path.clone(),
                        part_path,
                        part_file: Some(Arc::new(file)),
                        file_key,
                        cipher: Arc::new(FileChunkCipher::new(file_key, blake3_hash)),
                        is_managed: false,
                        quick_drop: None,
                        file_name: file_name.clone(),
                        mime_type: mime_type.clone(),
                        size_bytes,
                        expected_size: Some(size_bytes),
                        total_chunks,
                        known_total: true,
                        received_bitmap: bitmap,
                        received_count,
                        in_flight: HashMap::new(),
                        next_scan_idx: 0,
                        notify: notify.clone(),
                        scheduler_running: true,
                        verifying: false,
                        sender_id: peer_id,
                        auto_write_clipboard: false,
                        last_progress_emit: None,
                        last_bitmap_persist: now,
                        last_progress_at: now,
                    },
                );
                inserted_new = true;
                (dest_path, received_count, Some(notify.clone()), notify)
            };
        self.store.upsert_blob_with_managed(
            &BlobRecord {
                blake3_hash,
                file_name,
                size_bytes,
                mime_type,
                local_path: Some(dest_path.to_string_lossy().to_string()),
                received_chunks: received_now,
                total_chunks,
            },
            false,
        )?;
        if inserted_new && !resumed {
            let _ = self.store.update_blob_chunk_bitmap(&blake3_hash, None);
        }
        drop(downloads);

        if let Some(notify) = spawn_notify {
            self.spawn_download_scheduler(blake3_hash, notify);
        } else {
            wake_notify.notify_one();
        }
        Ok(dest_path)
    }

    pub fn request_clipboard_image_download(
        &self,
        peer_id: DeviceId,
        blake3_hash: [u8; 32],
        auto_write_clipboard: bool,
    ) -> BlinkResult<PathBuf> {
        if let Some(existing) = self.store.find_blob(&blake3_hash)? {
            if existing.total_chunks > 0 && existing.received_chunks >= existing.total_chunks {
                if let Some(lp) = existing.local_path {
                    let p = PathBuf::from(&lp);
                    if p.exists() {
                        let _ = self.store.touch_blob_access(&blake3_hash);
                        if auto_write_clipboard && self.auto_clipboard_sync() {
                            if let Ok(bytes) = std::fs::read(&p) {
                                self.clipboard_guard
                                    .record_remote_write(blake3_hash, peer_id);
                                if self.adapters.write_clipboard_image_png(&bytes).is_ok() {
                                    if let Some(fp) =
                                        self.adapters.read_clipboard_image_fingerprint()
                                    {
                                        self.clipboard_guard.record_remote_write(fp, peer_id);
                                    }
                                }
                            }
                        }
                        return Ok(p);
                    }
                }
            }
        }
        if self.net.peer_addr(peer_id).is_none() {
            return Err(BlinkError::Network("peer address unknown".into()));
        }
        let dir = self.effective_blobs_dir();
        std::fs::create_dir_all(&dir)
            .map_err(|e| BlinkError::Storage(format!("create blob dir failed: {e}")))?;
        let dest_path = dir.join(hex::encode(blake3_hash));
        let file_name = format!("clipboard-{}.png", hex::encode(&blake3_hash[..4]));
        let file_key = blake3::derive_key("blinkim-clipboard-blob-v1", &blake3_hash);

        let mut downloads = self.active_downloads.lock();
        let (received_now, total_now, spawn_notify, wake_notify) =
            if let Some(entry) = downloads.get_mut(&blake3_hash) {
                if auto_write_clipboard {
                    entry.auto_write_clipboard = true;
                }
                entry.last_progress_at = Instant::now();
                let spawn_notify = if !entry.scheduler_running && !entry.verifying {
                    entry.scheduler_running = true;
                    Some(entry.notify.clone())
                } else {
                    None
                };
                (
                    entry.received_count,
                    entry.total_chunks,
                    spawn_notify,
                    entry.notify.clone(),
                )
            } else {
                let part_path = part_path_for(&dest_path);
                let file = OpenOptions::new()
                    .create(true)
                    .truncate(true)
                    .read(true)
                    .write(true)
                    .open(&part_path)
                    .map_err(|e| {
                        BlinkError::Storage(format!("open clipboard part file failed: {e}"))
                    })?;
                let now = Instant::now();
                let notify = Arc::new(Notify::new());
                downloads.insert(
                    blake3_hash,
                    ActiveDownload {
                        dest_path: dest_path.clone(),
                        part_path,
                        part_file: Some(Arc::new(file)),
                        file_key,
                        cipher: Arc::new(FileChunkCipher::new(file_key, blake3_hash)),
                        is_managed: true,
                        quick_drop: None,
                        file_name: file_name.clone(),
                        mime_type: "image/png".into(),
                        size_bytes: 0,
                        expected_size: None,
                        total_chunks: 1,
                        known_total: false,
                        received_bitmap: vec![0u8; 1],
                        received_count: 0,
                        in_flight: HashMap::new(),
                        next_scan_idx: 0,
                        notify: notify.clone(),
                        scheduler_running: true,
                        verifying: false,
                        sender_id: peer_id,
                        auto_write_clipboard,
                        last_progress_emit: None,
                        last_bitmap_persist: now,
                        last_progress_at: now,
                    },
                );
                (0, 1, Some(notify.clone()), notify)
            };

        self.store.upsert_blob_with_managed(
            &BlobRecord {
                blake3_hash,
                file_name,
                size_bytes: 0,
                mime_type: "image/png".into(),
                local_path: Some(dest_path.to_string_lossy().to_string()),
                received_chunks: received_now,
                total_chunks: total_now,
            },
            true,
        )?;
        drop(downloads);

        if let Some(notify) = spawn_notify {
            self.spawn_download_scheduler(blake3_hash, notify);
        } else {
            wake_notify.notify_one();
        }
        Ok(dest_path)
    }

    /// Start a Quick Drop file download using the shared chunked QUIC engine without touching
    /// `blobs/` or SQLite `blobs` / `messages` tables.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn start_quick_drop_file_download(
        &self,
        session_id: [u8; 16],
        peer_id: DeviceId,
        transfer_id: [u8; 32],
        dest_path: PathBuf,
        file_name: String,
        mime_type: String,
        size_bytes: u64,
        total_chunks: u32,
        file_key: [u8; 32],
        verify_blake3: bool,
    ) -> BlinkResult<()> {
        let expected_chunks = u32::try_from(size_bytes.div_ceil(DEFAULT_CHUNK_SIZE as u64).max(1))
            .map_err(|_| BlinkError::InvalidArgument("file too large".into()))?;
        if total_chunks != expected_chunks {
            return Err(BlinkError::InvalidArgument(format!(
                "invalid quick drop chunk count: expected {expected_chunks}, got {total_chunks}"
            )));
        }
        if self.net.peer_addr(peer_id).is_none() {
            return Err(BlinkError::Network("peer address unknown".into()));
        }
        let part_path = part_path_for(&dest_path);
        let file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .read(true)
            .write(true)
            .open(&part_path)
            .map_err(|e| BlinkError::Storage(format!("open quick drop part file failed: {e}")))?;
        file.set_len(size_bytes)
            .map_err(|e| BlinkError::Storage(format!("allocate quick drop part file failed: {e}")))?;

        let now = Instant::now();
        let notify = Arc::new(Notify::new());
        {
            let mut downloads = self.active_downloads.lock();
            downloads.insert(
                transfer_id,
                ActiveDownload {
                    dest_path,
                    part_path,
                    part_file: Some(Arc::new(file)),
                    file_key,
                    cipher: Arc::new(FileChunkCipher::new(file_key, transfer_id)),
                    is_managed: false,
                    quick_drop: Some(QuickDropDownloadMeta {
                        session_id,
                        verify_blake3,
                    }),
                    file_name,
                    mime_type,
                    size_bytes,
                    expected_size: Some(size_bytes),
                    total_chunks,
                    known_total: true,
                    received_bitmap: vec![0u8; bitmap_byte_len(total_chunks)],
                    received_count: 0,
                    in_flight: HashMap::new(),
                    next_scan_idx: 0,
                    notify: notify.clone(),
                    scheduler_running: true,
                    verifying: false,
                    sender_id: peer_id,
                    auto_write_clipboard: false,
                    last_progress_emit: None,
                    last_bitmap_persist: now,
                    last_progress_at: now,
                },
            );
        }
        self.spawn_download_scheduler(transfer_id, notify);
        Ok(())
    }

    /// Cancel an active blob download. When `keep_partial` is `true`, the `.blinkpart` file and
    /// received-chunk bitmap are preserved for later resume; otherwise both are discarded.
    /// Returns `true` if an in-flight download was found and cancelled.
    pub fn cancel_download(&self, blake3_hash: [u8; 32], keep_partial: bool) -> BlinkResult<bool> {
        let removed = self.active_downloads.lock().remove(&blake3_hash);
        if let Some(mut dl) = removed {
            // Release file handle before unlinking so Windows does not reject deletion.
            dl.part_file = None;
            dl.notify.notify_one();
            if dl.quick_drop.is_some() {
                let _ = std::fs::remove_file(&dl.part_path);
            } else if keep_partial {
                if dl.known_total && dl.received_count > 0 && dl.received_count < dl.total_chunks {
                    let _ = self
                        .store
                        .update_blob_chunk_bitmap(&blake3_hash, Some(&dl.received_bitmap));
                }
            } else {
                let _ = std::fs::remove_file(&dl.part_path);
                let _ = self.store.update_blob_chunk_bitmap(&blake3_hash, None);
            }
            if let Some(addr) = self.net.peer_addr(dl.sender_id) {
                let net = self.net.clone();
                let frame = BlobFrame::Cancel { blake3_hash };
                self.runtime.spawn(async move {
                    let _ = net.send_blob(addr, &frame).await;
                });
            }
            return Ok(true);
        }
        if !keep_partial {
            if let Some(rec) = self.store.find_blob(&blake3_hash)? {
                let incomplete = rec.total_chunks == 0 || rec.received_chunks < rec.total_chunks;
                if incomplete {
                    if let Some(lp) = rec.local_path {
                        let _ = std::fs::remove_file(part_path_for(Path::new(&lp)));
                    }
                    let _ = self.store.update_blob_chunk_bitmap(&blake3_hash, None);
                }
            }
        }
        Ok(false)
    }

    pub fn blob_storage_stats(&self) -> BlinkResult<BlobStorageStats> {
        self.store.blob_storage_stats()
    }

    pub fn set_blob_thumb_path(
        &self,
        blake3_hash: &[u8; 32],
        thumb_path: Option<&str>,
    ) -> BlinkResult<()> {
        self.store.set_blob_thumb_path(blake3_hash, thumb_path)
    }

    /// Garbage-collect unreferenced managed blobs older than `min_orphan_age_secs`, enforce the
    /// optional `max_managed_bytes` LRU quota (`0` disables quota eviction), and sweep stale
    /// `.blinkpart` files. External blobs (`is_managed = false`) are never deleted.
    pub fn run_blob_gc(
        &self,
        max_managed_bytes: u64,
        min_orphan_age_secs: u64,
    ) -> BlinkResult<BlobGcReport> {
        let mut report = BlobGcReport::default();
        let active: HashSet<[u8; 32]> = self.active_downloads.lock().keys().copied().collect();
        let cutoff_ms = current_wall_ms().saturating_sub(min_orphan_age_secs.saturating_mul(1000));

        // 1. Delete unreferenced managed blobs older than cutoff.
        let orphans = self.store.list_unreferenced_managed_blobs(cutoff_ms)?;
        let mut deleted_hashes = Vec::new();
        for row in orphans {
            if active.contains(&row.blake3_hash) {
                continue;
            }
            if let Some(ref lp) = row.local_path {
                let p = Path::new(lp);
                self.evict_send_file_cache(&row.blake3_hash);
                if let Some(sz) = remove_file_and_measure(p) {
                    report.freed_bytes = report.freed_bytes.saturating_add(sz);
                }
                if let Some(sz) = remove_file_and_measure(&part_path_for(p)) {
                    report.removed_part_files += 1;
                    report.freed_bytes = report.freed_bytes.saturating_add(sz);
                }
            }
            self.remove_managed_thumb(&row.blake3_hash, row.thumb_path.as_deref(), &mut report);
            deleted_hashes.push(row.blake3_hash);
            report.removed_orphan_blobs += 1;
        }
        self.store.delete_blobs_batch(&deleted_hashes)?;

        // 2. Enforce managed-cache quota via LRU eviction (preserving DB metadata for re-download).
        if max_managed_bytes > 0 {
            let managed = self.store.list_oldest_managed_blobs()?;
            let mut total_bytes: u64 = managed
                .iter()
                .filter(|r| r.local_path.is_some())
                .map(|r| r.size_bytes)
                .sum();
            for row in managed {
                if total_bytes <= max_managed_bytes {
                    break;
                }
                if active.contains(&row.blake3_hash) {
                    continue;
                }
                if let Some(ref lp) = row.local_path {
                    let p = Path::new(lp);
                    self.evict_send_file_cache(&row.blake3_hash);
                    if let Some(sz) = remove_file_and_measure(p) {
                        report.freed_bytes = report.freed_bytes.saturating_add(sz);
                    }
                    if let Some(sz) = remove_file_and_measure(&part_path_for(p)) {
                        report.removed_part_files += 1;
                        report.freed_bytes = report.freed_bytes.saturating_add(sz);
                    }
                    total_bytes = total_bytes.saturating_sub(row.size_bytes);
                }
                self.remove_managed_thumb(
                    &row.blake3_hash,
                    row.thumb_path.as_deref(),
                    &mut report,
                );
                self.store.clear_blob_local_path(&row.blake3_hash)?;
                report.evicted_quota_blobs += 1;
            }
        }

        // 3. Remove stale orphan `.blinkpart` files on disk.
        let (parts_removed, parts_freed) = self.cleanup_orphan_part_files(min_orphan_age_secs);
        report.removed_part_files += parts_removed;
        report.freed_bytes = report.freed_bytes.saturating_add(parts_freed);

        if report.removed_orphan_blobs > 0 || report.evicted_quota_blobs > 0 {
            let _ = self.store.incremental_vacuum(64);
        }
        Ok(report)
    }

    fn remove_managed_thumb(
        &self,
        blake3_hash: &[u8; 32],
        thumb_path: Option<&str>,
        report: &mut BlobGcReport,
    ) {
        if let Some(tp) = thumb_path {
            if let Some(sz) = remove_file_and_measure(Path::new(tp)) {
                report.removed_thumb_files += 1;
                report.freed_bytes = report.freed_bytes.saturating_add(sz);
                return;
            }
        }
        if self.config.data_dir != ":memory:" {
            let default_thumb = self
                .data_dir()
                .join("thumbs")
                .join(format!("{}.jpg", hex::encode(blake3_hash)));
            if let Some(sz) = remove_file_and_measure(&default_thumb) {
                report.removed_thumb_files += 1;
                report.freed_bytes = report.freed_bytes.saturating_add(sz);
            }
        }
    }

    pub(crate) fn cleanup_orphan_part_files(&self, min_age_secs: u64) -> (u64, u64) {
        if self.config.data_dir == ":memory:" {
            return (0, 0);
        }
        let active_parts: HashSet<PathBuf> = self
            .active_downloads
            .lock()
            .values()
            .map(|dl| dl.part_path.clone())
            .collect();
        let min_age = Duration::from_secs(min_age_secs);
        let now = SystemTime::now();
        let mut removed = 0u64;
        let mut freed = 0u64;
        sweep_part_dir(
            &self.blobs_dir(),
            1,
            min_age,
            now,
            &active_parts,
            &mut removed,
            &mut freed,
        );
        sweep_part_dir(
            &self.downloads_dir(),
            1,
            min_age,
            now,
            &active_parts,
            &mut removed,
            &mut freed,
        );
        (removed, freed)
    }

    fn spawn_download_scheduler(&self, blake3_hash: [u8; 32], notify: Arc<Notify>) {
        let Some(weak) = self.self_weak.get().cloned() else {
            return;
        };
        self.runtime.spawn(async move {
            loop {
                let Some(c) = weak.upgrade() else {
                    break;
                };
                if c.shutdown_flag.load(Ordering::Relaxed) {
                    break;
                }
                let now = Instant::now();
                let mut to_send: Vec<u32> = Vec::new();
                let mut peer_id_opt = None;
                let mut file_key = [0u8; 32];
                let mut timed_out_bitmap: Option<(Vec<u8>, u32, u32)> = None;
                let mut timed_out_quick_drop: Option<(QuickDropDownloadMeta, PathBuf)> = None;
                let mut done = false;
                {
                    let mut downloads = c.active_downloads.lock();
                    let Some(dl) = downloads.get_mut(&blake3_hash) else {
                        break;
                    };
                    if dl.verifying {
                        dl.scheduler_running = false;
                        done = true;
                    } else if now.duration_since(dl.last_progress_at) >= DOWNLOAD_IDLE_TIMEOUT {
                        if let Some(qd) = dl.quick_drop {
                            dl.part_file = None;
                            timed_out_quick_drop = Some((qd, dl.part_path.clone()));
                        } else if dl.known_total {
                            timed_out_bitmap = Some((
                                dl.received_bitmap.clone(),
                                dl.received_count,
                                dl.total_chunks,
                            ));
                        }
                        downloads.remove(&blake3_hash);
                        done = true;
                    } else {
                        let mut expired: Vec<u32> = Vec::new();
                        dl.in_flight.retain(|&idx, sent_at| {
                            if now.duration_since(*sent_at) >= CHUNK_REQUEST_TIMEOUT {
                                expired.push(idx);
                                false
                            } else {
                                true
                            }
                        });
                        expired.sort_unstable();
                        let window = if dl.known_total {
                            MAX_CONCURRENT_CHUNK_REQUESTS
                        } else {
                            1
                        };
                        for idx in expired {
                            if dl.in_flight.len() >= window {
                                break;
                            }
                            if idx < dl.total_chunks && !bitmap_get(&dl.received_bitmap, idx) {
                                dl.in_flight.insert(idx, now);
                                to_send.push(idx);
                            }
                        }
                        if dl.total_chunks > 0
                            && dl.in_flight.len() < window
                            && dl.received_count < dl.total_chunks
                        {
                            let total = dl.total_chunks;
                            let mut scanned = 0u32;
                            let mut cursor = dl.next_scan_idx % total;
                            while scanned < total && dl.in_flight.len() < window {
                                if !bitmap_get(&dl.received_bitmap, cursor)
                                    && !dl.in_flight.contains_key(&cursor)
                                {
                                    dl.in_flight.insert(cursor, now);
                                    to_send.push(cursor);
                                }
                                cursor = (cursor + 1) % total;
                                scanned += 1;
                            }
                            dl.next_scan_idx = cursor;
                        }
                        if !to_send.is_empty() {
                            peer_id_opt = Some(dl.sender_id);
                            file_key = dl.file_key;
                        }
                        if dl.known_total && dl.received_count >= dl.total_chunks {
                            dl.scheduler_running = false;
                            done = true;
                        }
                    }
                }
                if let Some((qd, part_path)) = timed_out_quick_drop {
                    let _ = std::fs::remove_file(&part_path);
                    c.on_quick_drop_file_finished(qd.session_id, blake3_hash, false);
                    break;
                }
                if let Some((bitmap, received_count, total_chunks)) = timed_out_bitmap {
                    if received_count > 0 && received_count < total_chunks {
                        let _ = c.store.update_blob_chunk_bitmap(&blake3_hash, Some(&bitmap));
                    }
                    break;
                }
                if let Some(peer_id) = peer_id_opt {
                    if let Some(addr) = c.net.peer_addr(peer_id) {
                        let requester_id = c.identity.device_id();
                        for batch in to_send.chunks(MAX_REQUEST_CHUNKS_PER_FRAME) {
                            let net = c.net.clone();
                            let req = if batch.len() == 1 {
                                BlobFrame::RequestChunk {
                                    requester_id,
                                    blake3_hash,
                                    chunk_index: batch[0],
                                    file_key,
                                }
                            } else {
                                BlobFrame::RequestChunks {
                                    requester_id,
                                    blake3_hash,
                                    chunk_indices: batch.to_vec(),
                                    file_key,
                                }
                            };
                            c.runtime.spawn(async move {
                                let _ = net.send_blob(addr, &req).await;
                            });
                        }
                    }
                }
                if done {
                    break;
                }
                let _ = tokio::time::timeout(Duration::from_millis(500), notify.notified()).await;
            }
        });
    }

    pub(crate) fn open_send_file(
        &self,
        blake3_hash: [u8; 32],
        local_path: &str,
    ) -> std::io::Result<Arc<File>> {
        let path = Path::new(local_path);
        {
            let mut cache = self.send_file_cache.lock();
            if let Some(pos) = cache
                .iter()
                .position(|(h, p, _)| *h == blake3_hash && p.as_path() == path)
            {
                if let Some(entry) = cache.remove(pos) {
                    let file = entry.2.clone();
                    cache.push_back(entry);
                    return Ok(file);
                }
            }
        }
        let file = Arc::new(File::open(path)?);
        let mut cache = self.send_file_cache.lock();
        if cache.len() >= MAX_OPEN_SEND_FILES {
            cache.pop_front();
        }
        cache.push_back((blake3_hash, path.to_path_buf(), file.clone()));
        Ok(file)
    }

    pub(crate) fn evict_send_file_cache(&self, blake3_hash: &[u8; 32]) {
        self.send_file_cache
            .lock()
            .retain(|(h, _, _)| h != blake3_hash);
    }

    fn is_send_cancelled(&self, requester_id: DeviceId, blake3_hash: [u8; 32], since: Instant) -> bool {
        self.cancelled_sends
            .lock()
            .get(&(requester_id, blake3_hash))
            .is_some_and(|&at| at >= since)
    }

    async fn serve_chunks(
        self: &Arc<Self>,
        peer_addr: SocketAddr,
        requester_id: DeviceId,
        blake3_hash: [u8; 32],
        mut chunk_indices: Vec<u32>,
        file_key: [u8; 32],
    ) {
        if chunk_indices.is_empty() {
            return;
        }
        if let Some(conn_peer) = self.net.connected_peer(peer_addr) {
            if conn_peer != requester_id {
                return;
            }
        }
        let (quick_drop_sid, local_path, size_bytes, total_chunks) = if let Some((sid, path, sz, tc)) =
            self.find_quick_drop_send_source(requester_id, &blake3_hash, &file_key)
        {
            (Some(sid), path, sz, tc)
        } else {
            let known_peer = self.discovered.read().contains_key(&requester_id)
                || self.store.get_device(requester_id).ok().flatten().is_some();
            if !known_peer {
                return;
            }
            let Some(blob) = self.store.find_blob(&blake3_hash).ok().flatten() else {
                return;
            };
            let Some(lp) = blob.local_path else {
                return;
            };
            (None, lp, blob.size_bytes, blob.total_chunks)
        };
        if total_chunks == 0 {
            return;
        }
        chunk_indices.truncate(MAX_REQUEST_CHUNKS_PER_FRAME);
        chunk_indices.retain(|&idx| idx < total_chunks);
        if chunk_indices.is_empty() {
            return;
        }

        let started_at = Instant::now();
        let target = self.net.peer_addr(requester_id).unwrap_or(peer_addr);
        let client = self.clone();
        let (tx, mut rx) = mpsc::channel::<(u32, [u8; 24], Vec<u8>)>(SEND_PIPELINE_DEPTH);
        let cipher = Arc::new(FileChunkCipher::new(file_key, blake3_hash));

        let producer = tokio::task::spawn_blocking(move || {
            let Ok(file) = client.open_send_file(blake3_hash, &local_path) else {
                return;
            };
            let file_len = file
                .metadata()
                .ok()
                .map(|m| m.len())
                .unwrap_or(size_bytes);
            for chunk_index in chunk_indices {
                if client.shutdown_flag.load(Ordering::Relaxed)
                    || client.is_send_cancelled(requester_id, blake3_hash, started_at)
                {
                    break;
                }
                let Some(offset) = (chunk_index as u64).checked_mul(DEFAULT_CHUNK_SIZE as u64)
                else {
                    continue;
                };
                let max_len = if file_len > offset {
                    (file_len - offset).min(DEFAULT_CHUNK_SIZE as u64) as usize
                } else {
                    0
                };
                let Ok(mut buf) = read_chunk_at_with_spare(&file, offset, max_len, AEAD_TAG_LEN)
                else {
                    break;
                };
                let Ok(nonce) = cipher.encrypt_chunk_in_place(chunk_index, &mut buf) else {
                    break;
                };
                if tx.blocking_send((chunk_index, nonce, buf)).is_err() {
                    break;
                }
            }
        });

        while let Some((chunk_index, nonce, ciphertext)) = rx.recv().await {
            if self.shutdown_flag.load(Ordering::Relaxed)
                || self.is_send_cancelled(requester_id, blake3_hash, started_at)
            {
                break;
            }
            let plain_len = ciphertext.len().saturating_sub(AEAD_TAG_LEN) as u64;
            if self
                .net
                .send_raw_chunk(
                    target,
                    &blake3_hash,
                    chunk_index,
                    total_chunks,
                    &nonce,
                    &ciphertext,
                )
                .await
                .is_err()
            {
                break;
            }
            if let Some(sid) = quick_drop_sid {
                self.on_quick_drop_chunk_sent(sid, blake3_hash, chunk_index, plain_len);
            }
        }
        drop(rx);
        let _ = producer.await;
    }

    pub(crate) async fn handle_blob_frame(
        self: &Arc<Self>,
        peer_addr: SocketAddr,
        frame: BlobFrame,
    ) {
        match frame {
            BlobFrame::RequestChunk {
                requester_id,
                blake3_hash,
                chunk_index,
                file_key,
            } => {
                self.serve_chunks(
                    peer_addr,
                    requester_id,
                    blake3_hash,
                    vec![chunk_index],
                    file_key,
                )
                .await;
            }
            BlobFrame::RequestChunks {
                requester_id,
                blake3_hash,
                chunk_indices,
                file_key,
            } => {
                self.serve_chunks(peer_addr, requester_id, blake3_hash, chunk_indices, file_key)
                    .await;
            }
            BlobFrame::Cancel { blake3_hash } => {
                if let Some(pid) = self.net.connected_peer(peer_addr) {
                    let now = Instant::now();
                    let mut cancelled = self.cancelled_sends.lock();
                    cancelled.retain(|_, &mut at| now.duration_since(at) < CANCEL_TOMBSTONE_TTL);
                    cancelled.insert((pid, blake3_hash), now);
                    drop(cancelled);
                    self.evict_send_file_cache(&blake3_hash);
                }
            }
            BlobFrame::ChunkData {
                blake3_hash,
                chunk_index,
                total_chunks,
                nonce,
                mut ciphertext,
            } => {
                let (cipher, part_file, expected_size) = {
                    let downloads = self.active_downloads.lock();
                    let Some(dl) = downloads.get(&blake3_hash) else {
                        return;
                    };
                    if dl.verifying {
                        return;
                    }
                    if dl.known_total {
                        if total_chunks != dl.total_chunks || chunk_index >= dl.total_chunks {
                            return;
                        }
                    } else if total_chunks == 0
                        || total_chunks > MAX_CLIPBOARD_CHUNKS
                        || chunk_index >= total_chunks
                    {
                        return;
                    }
                    if chunk_index < dl.total_chunks && bitmap_get(&dl.received_bitmap, chunk_index)
                    {
                        return;
                    }
                    let Some(part_file) = dl.part_file.clone() else {
                        return;
                    };
                    (dl.cipher.clone(), part_file, dl.expected_size)
                };

                let Ok(Some(plain_len)) = tokio::task::spawn_blocking(move || {
                    if cipher
                        .decrypt_chunk_in_place(chunk_index, &nonce, &mut ciphertext)
                        .is_err()
                    {
                        return None;
                    }
                    if ciphertext.len() > DEFAULT_CHUNK_SIZE {
                        return None;
                    }
                    let Some(offset) =
                        (chunk_index as u64).checked_mul(DEFAULT_CHUNK_SIZE as u64)
                    else {
                        return None;
                    };
                    if let Some(max_size) = expected_size {
                        if offset.saturating_add(ciphertext.len() as u64) > max_size {
                            return None;
                        }
                    }
                    write_chunk_at(&part_file, offset, &ciphertext)
                        .ok()
                        .map(|()| ciphertext.len() as u64)
                })
                .await
                else {
                    return;
                };

                let mut progress_record: Option<(BlobRecord, bool)> = None;
                let mut bitmap_to_persist: Option<Vec<u8>> = None;
                let mut quick_drop_progress: Option<([u8; 16], u64)> = None;
                let mut verify_job: Option<VerifyJob> = None;
                let notify = {
                    let mut downloads = self.active_downloads.lock();
                    let Some(dl) = downloads.get_mut(&blake3_hash) else {
                        return;
                    };
                    if dl.verifying {
                        return;
                    }
                    if !dl.known_total {
                        if total_chunks == 0
                            || total_chunks > MAX_CLIPBOARD_CHUNKS
                            || chunk_index >= total_chunks
                        {
                            return;
                        }
                        dl.total_chunks = total_chunks;
                        dl.known_total = true;
                        dl.received_bitmap
                            .resize(bitmap_byte_len(total_chunks), 0);
                        bitmap_clear_trailing(&mut dl.received_bitmap, total_chunks);
                    } else if total_chunks != dl.total_chunks || chunk_index >= dl.total_chunks {
                        return;
                    }
                    dl.in_flight.remove(&chunk_index);
                    let inserted = bitmap_set(&mut dl.received_bitmap, chunk_index);
                    if inserted {
                        dl.received_count += 1;
                        dl.last_progress_at = Instant::now();
                    }
                    let is_complete = dl.known_total && dl.received_count >= dl.total_chunks;
                    if is_complete {
                        dl.verifying = true;
                        dl.part_file = None;
                        verify_job = Some(VerifyJob {
                            part_path: dl.part_path.clone(),
                            dest_path: dl.dest_path.clone(),
                            file_name: dl.file_name.clone(),
                            mime_type: dl.mime_type.clone(),
                            expected_size: dl.expected_size,
                            total_chunks: dl.total_chunks,
                            sender_id: dl.sender_id,
                            auto_write_clipboard: dl.auto_write_clipboard,
                            is_managed: dl.is_managed,
                            quick_drop: dl.quick_drop,
                        });
                    } else if inserted {
                        if let Some(qd) = dl.quick_drop {
                            quick_drop_progress = Some((qd.session_id, plain_len));
                        } else {
                            let should_emit = dl
                                .last_progress_emit
                                .is_none_or(|t| t.elapsed() >= TRANSFER_PROGRESS_MIN_INTERVAL);
                            if should_emit {
                                dl.last_progress_emit = Some(Instant::now());
                                progress_record = Some((
                                    BlobRecord {
                                        blake3_hash,
                                        file_name: dl.file_name.clone(),
                                        size_bytes: dl.size_bytes,
                                        mime_type: dl.mime_type.clone(),
                                        local_path: Some(
                                            dl.dest_path.to_string_lossy().to_string(),
                                        ),
                                        received_chunks: dl.received_count,
                                        total_chunks: dl.total_chunks,
                                    },
                                    dl.is_managed,
                                ));
                            }
                            if dl.known_total
                                && dl.last_bitmap_persist.elapsed() >= BITMAP_PERSIST_INTERVAL
                            {
                                dl.last_bitmap_persist = Instant::now();
                                bitmap_to_persist = Some(dl.received_bitmap.clone());
                            }
                        }
                    }
                    dl.notify.clone()
                };
                notify.notify_one();

                if let Some((sid, bytes_delta)) = quick_drop_progress {
                    self.on_quick_drop_download_progress(sid, blake3_hash, bytes_delta);
                }
                if let Some((rec, is_managed)) = progress_record {
                    let received_chunks = rec.received_chunks;
                    let total = rec.total_chunks;
                    let _ = self.store.upsert_blob_with_managed(&rec, is_managed);
                    let _ = self.events_tx.send(BlinkEvent::TransferProgress {
                        blake3_hash,
                        received_chunks,
                        total_chunks: total,
                    });
                }
                if let Some(bm) = bitmap_to_persist {
                    let _ = self.store.update_blob_chunk_bitmap(&blake3_hash, Some(&bm));
                }
                if let Some(job) = verify_job {
                    let part_for_io = job.part_path.clone();
                    let dest_for_io = job.dest_path.clone();
                    let verify_blake3 = job.quick_drop.map_or(true, |qd| qd.verify_blake3);
                    let expected_size = job.expected_size;
                    let finalized = tokio::task::spawn_blocking(move || {
                        let actual_size = if verify_blake3 {
                            let (actual_hash, sz, _) = {
                                let file = File::open(&part_for_io).ok()?;
                                hash_stream(file, DEFAULT_CHUNK_SIZE).ok()?
                            };
                            if actual_hash != blake3_hash {
                                let _ = std::fs::remove_file(&part_for_io);
                                return None;
                            }
                            sz
                        } else {
                            let sz = std::fs::metadata(&part_for_io).ok()?.len();
                            if expected_size.is_some_and(|exp| sz != exp) {
                                let _ = std::fs::remove_file(&part_for_io);
                                return None;
                            }
                            sz
                        };
                        if rename_replacing(&part_for_io, &dest_for_io).is_err() {
                            let _ = std::fs::remove_file(&part_for_io);
                            return None;
                        }
                        Some(actual_size)
                    })
                    .await
                    .ok()
                    .flatten();

                    let still_active = self.active_downloads.lock().remove(&blake3_hash).is_some();
                    if !still_active {
                        if finalized.is_some() {
                            let _ = std::fs::remove_file(&job.dest_path);
                        }
                        return;
                    }

                    if let Some(qd) = job.quick_drop {
                        self.on_quick_drop_file_finished(
                            qd.session_id,
                            blake3_hash,
                            finalized.is_some(),
                        );
                    } else if let Some(actual_size) = finalized {
                        let _ = self.store.upsert_blob_with_managed(
                            &BlobRecord {
                                blake3_hash,
                                file_name: job.file_name,
                                size_bytes: actual_size,
                                mime_type: job.mime_type,
                                local_path: Some(job.dest_path.to_string_lossy().to_string()),
                                received_chunks: job.total_chunks,
                                total_chunks: job.total_chunks,
                            },
                            job.is_managed,
                        );
                        let _ = self.store.update_blob_chunk_bitmap(&blake3_hash, None);
                        let _ = self.store.touch_blob_access(&blake3_hash);
                        let _ = self.events_tx.send(BlinkEvent::TransferProgress {
                            blake3_hash,
                            received_chunks: job.total_chunks,
                            total_chunks: job.total_chunks,
                        });
                        if job.auto_write_clipboard && self.auto_clipboard_sync() {
                            let adapters = self.adapters.clone();
                            let guard = self.clipboard_guard.clone();
                            let dest_path = job.dest_path;
                            let sender_id = job.sender_id;
                            let _ = tokio::task::spawn_blocking(move || {
                                if let Ok(bytes) = std::fs::read(&dest_path) {
                                    guard.record_remote_write(blake3_hash, sender_id);
                                    if adapters.write_clipboard_image_png(&bytes).is_ok() {
                                        if let Some(fp) =
                                            adapters.read_clipboard_image_fingerprint()
                                        {
                                            guard.record_remote_write(fp, sender_id);
                                        }
                                    }
                                }
                            })
                            .await;
                        }
                    } else {
                        let _ = self.store.update_blob_chunk_bitmap(&blake3_hash, None);
                    }
                }
            }
            BlobFrame::Complete { .. } => {}
        }
    }
}
