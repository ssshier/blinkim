use super::{
    bitmap_get, read_chunk_at_with_spare, QuickDropDownloadMeta,
    AEAD_TAG_LEN, CHUNK_REQUEST_TIMEOUT, DOWNLOAD_IDLE_TIMEOUT, MAX_OPEN_SEND_FILES,
    SEND_PIPELINE_DEPTH,
};
use crate::{BlinkClient, MAX_CONCURRENT_CHUNK_REQUESTS};
use blink_core::{BlobFrame, DeviceId, DEFAULT_CHUNK_SIZE, MAX_REQUEST_CHUNKS_PER_FRAME};
use blink_crypto::FileChunkCipher;
use std::collections::VecDeque;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Notify;

impl BlinkClient {
    pub(super) fn spawn_download_scheduler(&self, blake3_hash: [u8; 32], notify: Arc<Notify>) {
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
                        let has_expired = !expired.is_empty();
                        for idx in expired {
                            if dl.in_flight.len() >= window {
                                break;
                            }
                            if idx < dl.total_chunks && !bitmap_get(&dl.received_bitmap, idx) {
                                dl.in_flight.insert(idx, now);
                                to_send.push(idx);
                            }
                        }
                        let batch_step = (window / 4).max(1);
                        let refill_threshold = window.saturating_sub(batch_step);
                        let should_refill = has_expired
                            || dl.in_flight.is_empty()
                            || dl.in_flight.len() <= refill_threshold;
                        if should_refill
                            && dl.total_chunks > 0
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
                            let req_indices = batch.to_vec();
                            let weak_s = weak.clone();
                            c.runtime.spawn(async move {
                                if net.send_blob(addr, &req).await.is_err() {
                                    if let Some(c) = weak_s.upgrade() {
                                        let mut downloads = c.active_downloads.lock();
                                        if let Some(dl) = downloads.get_mut(&blake3_hash) {
                                            for idx in req_indices {
                                                if dl.in_flight.get(&idx) == Some(&now) {
                                                    dl.in_flight.remove(&idx);
                                                }
                                            }
                                        }
                                    }
                                }
                            });
                        }
                    } else {
                        let mut downloads = c.active_downloads.lock();
                        if let Some(dl) = downloads.get_mut(&blake3_hash) {
                            for idx in to_send {
                                if dl.in_flight.get(&idx) == Some(&now) {
                                    dl.in_flight.remove(&idx);
                                }
                            }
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

    pub(super) async fn serve_chunks(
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
        let Ok(file) = self.open_send_file(blake3_hash, &local_path) else {
            return;
        };
        let file_len = file
            .metadata()
            .ok()
            .map(|m| m.len())
            .unwrap_or(size_bytes);
        let cipher = Arc::new(FileChunkCipher::new(file_key, blake3_hash));

        // Overlap multi-core disk read + XChaCha20 encryption ahead of the QUIC writer
        // while keeping stream writes sequential so each 1 MiB chunk completes at peak wire speed.
        let mut prep_queue = VecDeque::with_capacity(SEND_PIPELINE_DEPTH);
        let mut iter = chunk_indices.into_iter();

        let spawn_prep = |chunk_index: u32| {
            let offset = (chunk_index as u64).checked_mul(DEFAULT_CHUNK_SIZE as u64)?;
            let max_len = if file_len > offset {
                (file_len - offset).min(DEFAULT_CHUNK_SIZE as u64) as usize
            } else {
                0
            };
            let file_c = file.clone();
            let cipher_c = cipher.clone();
            Some(tokio::task::spawn_blocking(move || {
                let mut buf =
                    read_chunk_at_with_spare(&file_c, offset, max_len, AEAD_TAG_LEN).ok()?;
                let nonce = cipher_c.encrypt_chunk_in_place(chunk_index, &mut buf).ok()?;
                Some((chunk_index, nonce, buf))
            }))
        };

        while prep_queue.len() < SEND_PIPELINE_DEPTH {
            let Some(idx) = iter.next() else {
                break;
            };
            if let Some(handle) = spawn_prep(idx) {
                prep_queue.push_back(handle);
            }
        }

        while let Some(handle) = prep_queue.pop_front() {
            if self.shutdown_flag.load(Ordering::Relaxed)
                || self.is_send_cancelled(requester_id, blake3_hash, started_at)
            {
                break;
            }
            while prep_queue.len() < SEND_PIPELINE_DEPTH {
                let Some(idx) = iter.next() else {
                    break;
                };
                if let Some(next_handle) = spawn_prep(idx) {
                    prep_queue.push_back(next_handle);
                }
            }
            let Ok(Some((chunk_index, nonce, ciphertext))) = handle.await else {
                break;
            };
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
    }

}
