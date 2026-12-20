use super::{
    quick_drop_complete_signing_bytes,
    QUICK_DROP_PROGRESS_EMIT_INTERVAL,
};
use crate::BlinkClient;
use blink_core::{
    current_wall_ms, BlinkEvent, ControlFrame, DeviceId, QuickDropStatus,
};
use std::path::PathBuf;
use std::time::Instant;

impl BlinkClient {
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

}
