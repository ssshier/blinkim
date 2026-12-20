use super::path_guard::sanitize_quick_drop_rel_path;
use super::{
    is_terminal_status, quick_drop_cancel_signing_bytes, quick_drop_complete_signing_bytes,
    quick_drop_offer_signing_bytes, quick_drop_response_signing_bytes, QuickDropSessionRecord,
    QUICK_DROP_MAX_FILES_PER_SESSION,
};
use crate::BlinkClient;
use blink_core::{
    current_wall_ms, BlinkEvent, DeviceId, QuickDropDirection, QuickDropFileMeta,
    QuickDropReceivePolicy, QuickDropSessionView, QuickDropStatus, TrustLevel, DEFAULT_CHUNK_SIZE,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::net::SocketAddr;

impl BlinkClient {
    #[allow(clippy::too_many_arguments)]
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
