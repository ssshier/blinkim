use super::path_guard::{
    build_file_meta_with_threshold, collect_quick_drop_inputs,
    unique_dest_path,
};
use super::{
    is_terminal_status, quick_drop_cancel_signing_bytes, quick_drop_offer_signing_bytes,
    quick_drop_response_signing_bytes, QuickDropSendSource, QuickDropSessionRecord,
    QUICK_DROP_CONCURRENT_FILES, QUICK_DROP_PREHASH_LIMIT_BYTES,
};
use crate::BlinkClient;
use blink_core::{
    current_wall_ms, BlinkError, BlinkEvent, BlinkResult, ControlFrame, DeviceId,
    QuickDropDirection, QuickDropFileMeta, QuickDropSessionView, QuickDropStatus, TrustLevel,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::path::{Path, PathBuf};

impl BlinkClient {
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

    pub(super) fn fail_quick_drop_session(&self, session_id: [u8; 16], err: String) {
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

    pub(super) fn launch_quick_drop_file_download(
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

}
