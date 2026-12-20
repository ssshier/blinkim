//! Chunked BLAKE3 blob transfer engine, cancellation, and managed-cache garbage collection.
//!
//! Splits transfers into `DEFAULT_CHUNK_SIZE` (1 MiB) XChaCha20-Poly1305 chunks with:
//! - Batched `BlobFrame::RequestChunks` scheduling (up to `MAX_REQUEST_CHUNKS_PER_FRAME` per frame)
//! - Pipelined sender-side read + in-place encryption + raw `StreamKind::BlobChunkRaw` framing
//! - Receiver-side cached `FileChunkCipher` + in-place decryption + bitmap resume in `.blinkpart`
//! - Managed vs. external (`is_managed`) blob GC that never deletes user-chosen download paths

mod download;
mod gc;
mod protocol;
mod scheduler;


use blink_core::DeviceId;
use blink_crypto::FileChunkCipher;
use std::collections::{HashMap, HashSet};
use std::fs::File;
#[cfg(not(any(unix, windows)))]
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::Notify;

pub(crate) const MAX_OPEN_SEND_FILES: usize = 8;
pub(crate) const ORPHAN_PART_MAX_AGE_SECS: u64 = 24 * 60 * 60;
/// Default managed blob cache quota enforced by automatic startup GC (1 GiB).
pub const DEFAULT_MANAGED_BLOB_QUOTA_BYTES: u64 = 1024 * 1024 * 1024;
/// Default minimum age before unreferenced managed blobs are automatically removed (24h).
pub const DEFAULT_ORPHAN_MIN_AGE_SECS: u64 = ORPHAN_PART_MAX_AGE_SECS;

pub(super) const CHUNK_REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
pub(super) const DOWNLOAD_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
pub(super) const BITMAP_PERSIST_INTERVAL: Duration = Duration::from_millis(500);
pub(super) const TRANSFER_PROGRESS_MIN_INTERVAL: Duration = Duration::from_millis(100);
pub(super) const MAX_CLIPBOARD_CHUNKS: u32 = 128;
pub(super) const AEAD_TAG_LEN: usize = 16;
pub(super) const SEND_PIPELINE_DEPTH: usize = 4;
pub(super) const CANCEL_TOMBSTONE_TTL: Duration = Duration::from_secs(30);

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

pub(super) fn bitmap_byte_len(total_chunks: u32) -> usize {
    (total_chunks as usize).div_ceil(8)
}

pub(super) fn bitmap_get(bitmap: &[u8], idx: u32) -> bool {
    let i = idx as usize;
    bitmap.get(i / 8).is_some_and(|b| (b & (1u8 << (i % 8))) != 0)
}

pub(super) fn bitmap_set(bitmap: &mut [u8], idx: u32) -> bool {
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

pub(super) fn bitmap_count(bitmap: &[u8], total_chunks: u32) -> u32 {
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

pub(super) fn bitmap_clear_trailing(bitmap: &mut [u8], total_chunks: u32) {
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

pub(super) fn read_chunk_at_with_spare(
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

pub(super) fn write_chunk_at(file: &File, offset: u64, data: &[u8]) -> std::io::Result<()> {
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

pub(super) fn rename_replacing(from: &Path, to: &Path) -> std::io::Result<()> {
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

pub(super) fn remove_file_and_measure(path: &Path) -> Option<u64> {
    let size = std::fs::metadata(path).ok().map(|m| m.len()).unwrap_or(0);
    std::fs::remove_file(path).ok().map(|()| size)
}

pub(super) fn sweep_part_dir(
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

pub(super) struct VerifyJob {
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

