use super::{
    bitmap_byte_len, bitmap_clear_trailing, bitmap_count, part_path_for, ActiveDownload,
    QuickDropDownloadMeta,
};
use crate::BlinkClient;
use blink_core::{
    BlinkError, BlinkResult, BlobFrame, BlobRecord, DeviceId, DEFAULT_CHUNK_SIZE,
};
use blink_crypto::FileChunkCipher;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Notify;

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

}
