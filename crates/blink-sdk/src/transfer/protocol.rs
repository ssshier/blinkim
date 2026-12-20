use super::{
    bitmap_byte_len, bitmap_clear_trailing, bitmap_get, bitmap_set,
    rename_replacing, write_chunk_at, VerifyJob, BITMAP_PERSIST_INTERVAL, CANCEL_TOMBSTONE_TTL,
    MAX_CLIPBOARD_CHUNKS, TRANSFER_PROGRESS_MIN_INTERVAL,
};
use crate::BlinkClient;
use blink_core::{BlinkEvent, BlobFrame, BlobRecord, DEFAULT_CHUNK_SIZE};
use blink_crypto::hash_stream;
use std::fs::File;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;

impl BlinkClient {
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
                    let offset = (chunk_index as u64).checked_mul(DEFAULT_CHUNK_SIZE as u64)?;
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
                    let verify_blake3 = job.quick_drop.is_none_or(|qd| qd.verify_blake3);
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
