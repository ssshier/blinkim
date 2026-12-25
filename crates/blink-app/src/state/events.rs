//! Engine event draining, periodic refresh, prefs persistence, and waker registration.

use super::{
    media::notification_preview, update_transfer_stat, BlinkApp, DrawerTab, NavView,
    BLOB_PROGRESS_REFRESH_INTERVAL,
};
use blink_core::{current_wall_ms, BlinkEvent, ConversationId, DeviceId, MessageBody};
use std::time::{Duration, Instant};
use tokio::sync::broadcast::error::TryRecvError;

impl BlinkApp {
    pub fn drain_events(&mut self) -> bool {
        let mut dirty = false;
        let mut need_convs = false;
        let mut need_msgs = false;
        let mut need_devices = false;
        let mut need_blobs = false;
        let mut need_clipboard = false;
        let mut pending_notifs: Vec<(ConversationId, DeviceId, String)> = Vec::new();
        while let Ok((hash, is_preview, bmp)) = self.image_decode_rx.try_recv() {
            if is_preview {
                if self.pending_preview_decode == Some(hash) {
                    self.pending_preview_decode = None;
                }
                if self.preview_image.as_ref().is_some_and(|p| p.blake3_hash == hash) {
                    if let Some(b) = bmp {
                        self.preview_bitmap_cache = Some((hash, b));
                    }
                }
            } else {
                self.pending_image_decodes.remove(&hash);
                self.insert_image_cache(hash, bmp);
            }
            dirty = true;
        }
        while let Ok((cid, res)) = self.send_result_rx.try_recv() {
            dirty = true;
            match res {
                Ok(()) => {
                    self.toast_msg = Some(self.i18n.t("toast-file-sent"));
                    if self.active_conv == Some(cid) {
                        self.request_scroll_to_bottom(cid);
                        need_msgs = true;
                    }
                    need_convs = true;
                    need_blobs = true;
                }
                Err(path) => {
                    self.toast_msg = Some(self.i18n.t("toast-attachment-failed"));
                    if self.active_conv == Some(cid) {
                        self.stage_file(path);
                    }
                }
            }
        }
        let self_id = self.client.self_device_id();
        loop {
            match self.event_rx.try_recv() {
                Ok(ev) => {
                    dirty = true;
                    match ev {
                        BlinkEvent::DeviceDiscovered(dev) => {
                            need_devices = true;
                            let chat = ConversationId::direct_chat(self_id, dev.device_id);
                            need_convs |= self
                                .conversations
                                .iter()
                                .any(|c| c.conv_id == chat && c.title != dev.nickname);
                        }
                        BlinkEvent::DeviceOffline(_) => {
                            need_devices = true;
                        }
                        BlinkEvent::DeviceRemoved(device_id) => {
                            if self.incoming_self_upgrade == Some(device_id) {
                                self.incoming_self_upgrade = None;
                            }
                            if self.outgoing_self_upgrade == Some(device_id) {
                                self.outgoing_self_upgrade = None;
                            }
                            need_devices = true;
                            need_convs = true;
                        }
                        BlinkEvent::PairingRequested { device_id } => {
                            need_devices = true;
                            self.pairing_target = Some(device_id);
                            self.pairing_pin_display.clear();
                            self.pairing_pin_input.clear();
                            let fp = device_id.short_fingerprint();
                            self.toast_msg = Some(
                                self.i18n
                                    .t_vars("toast-pair-requested", &[("device", &fp)]),
                            );
                        }
                        BlinkEvent::PairingFailed { device_id } => {
                            need_devices = true;
                            if self.pairing_target == Some(device_id) {
                                self.pairing_target = None;
                                self.pairing_pin_display.clear();
                                self.pairing_pin_input.clear();
                                self.toast_msg = Some(self.i18n.t("toast-pair-failed"));
                            }
                        }
                        BlinkEvent::SelfUpgradeRequested { device_id } => {
                            need_devices = true;
                            self.incoming_self_upgrade = Some(device_id);
                            self.toast_msg = Some(self.i18n.t("toast-self-upgrade-requested"));
                        }
                        BlinkEvent::SelfUpgradeDeclined { device_id } => {
                            need_devices = true;
                            let mut cleared = false;
                            if self.incoming_self_upgrade == Some(device_id) {
                                self.incoming_self_upgrade = None;
                                cleared = true;
                            }
                            if self.outgoing_self_upgrade == Some(device_id) {
                                self.outgoing_self_upgrade = None;
                                cleared = true;
                            }
                            if cleared {
                                self.toast_msg = Some(self.i18n.t("toast-self-upgrade-declined"));
                            }
                        }
                        BlinkEvent::SelfClusterAutoLinked {
                            device_id,
                            device_name,
                            via_device_id: _,
                            via_device_name,
                        } => {
                            need_devices = true;
                            need_convs = true;
                            need_msgs = true;
                            if self.pairing_target == Some(device_id) {
                                self.pairing_target = None;
                                self.pairing_pin_display.clear();
                                self.pairing_pin_input.clear();
                            }
                            if self.incoming_self_upgrade == Some(device_id) {
                                self.incoming_self_upgrade = None;
                            }
                            if self.outgoing_self_upgrade == Some(device_id) {
                                self.outgoing_self_upgrade = None;
                            }
                            self.refresh_totp();
                            self.toast_msg = Some(self.i18n.t_vars(
                                "toast-self-cluster-auto-linked",
                                &[("voucher", &via_device_name), ("device", &device_name)],
                            ));
                        }
                        BlinkEvent::SelfClusterMemberRevoked {
                            device_id,
                            device_name,
                            via_device_id: _,
                            via_device_name,
                        } => {
                            need_devices = true;
                            need_convs = true;
                            need_msgs = true;
                            if self.pairing_target == Some(device_id) {
                                self.pairing_target = None;
                                self.pairing_pin_display.clear();
                                self.pairing_pin_input.clear();
                            }
                            if self.incoming_self_upgrade == Some(device_id) {
                                self.incoming_self_upgrade = None;
                            }
                            if self.outgoing_self_upgrade == Some(device_id) {
                                self.outgoing_self_upgrade = None;
                            }
                            self.toast_msg = Some(self.i18n.t_vars(
                                "toast-self-cluster-revoked",
                                &[("voucher", &via_device_name), ("device", &device_name)],
                            ));
                        }
                        BlinkEvent::DeviceVerified {
                            device_id,
                            trust_level,
                        } => {
                            need_devices = true;
                            need_convs = true;
                            need_msgs = true;
                            let was_upgrade = self.incoming_self_upgrade == Some(device_id)
                                || self.outgoing_self_upgrade == Some(device_id);
                            let was_qr_host = self.pairing_qr_uri.take().is_some();
                            if was_qr_host {
                                self.pairing_qr_addr = None;
                                self.pairing_qr_bitmap = None;
                            }
                            if self.incoming_self_upgrade == Some(device_id) {
                                self.incoming_self_upgrade = None;
                            }
                            if self.outgoing_self_upgrade == Some(device_id) {
                                self.outgoing_self_upgrade = None;
                            }
                            if trust_level == blink_core::TrustLevel::SelfCluster {
                                self.refresh_totp();
                            }
                            if self.pairing_target == Some(device_id) || was_qr_host {
                                self.pairing_target = None;
                                self.pairing_pin_display.clear();
                                self.pairing_pin_input.clear();
                                let target = match trust_level {
                                    blink_core::TrustLevel::SelfCluster => {
                                        self.client.self_conversation_id()
                                    }
                                    _ => ConversationId::direct_chat(self_id, device_id),
                                };
                                self.select_conversation(target);
                                self.nav = NavView::Chat;
                                self.toast_msg = Some(match trust_level {
                                    blink_core::TrustLevel::SelfCluster => {
                                        self.i18n.t("toast-pair-self")
                                    }
                                    _ => self.i18n.t("toast-pair-trusted"),
                                });
                            } else if was_upgrade
                                && trust_level == blink_core::TrustLevel::SelfCluster
                            {
                                self.toast_msg = Some(self.i18n.t("toast-self-upgrade-success"));
                            }
                        }
                        BlinkEvent::ConversationUpdated(_) => {
                            need_convs = true;
                            need_msgs = true;
                        }
                        BlinkEvent::ConversationDeleted(cid) => {
                            self.conv_scroll.remove(&cid);
                            self.pending_attachments.remove(&cid);
                            self.typing_peers.remove(&cid);
                            if self.drafts.remove(&cid).is_some() {
                                self.save_prefs();
                            }
                            if self.scroll_to_bottom_conv == Some(cid) {
                                self.scroll_to_bottom_conv = None;
                            }
                            if self.pending_prepend_anchor.is_some_and(|(id, _, _)| id == cid) {
                                self.pending_prepend_anchor = None;
                            }
                            if self.active_conv == Some(cid) {
                                self.active_conv = None;
                                self.composer_text.clear();
                                self.chat_away_from_bottom = false;
                                self.chat_unread_below = 0;
                            }
                            need_convs = true;
                            need_msgs = true;
                        }
                        BlinkEvent::MessageReceived(msg) => {
                            if let Some(peers) = self.typing_peers.get_mut(&msg.conv_id) {
                                peers.remove(&msg.sender_id);
                                if peers.is_empty() {
                                    self.typing_peers.remove(&msg.conv_id);
                                }
                            }
                            need_convs = true;
                            if self.active_conv == Some(msg.conv_id) {
                                need_msgs = true;
                            }
                            if matches!(
                                msg.body,
                                MessageBody::File { .. }
                                    | MessageBody::Image { .. }
                                    | MessageBody::Clipboard { .. }
                            ) {
                                need_blobs = true;
                            }
                            if msg.sender_id != self_id
                                && !matches!(
                                    msg.body,
                                    MessageBody::System { .. } | MessageBody::Recalled
                                )
                            {
                                if self.active_conv == Some(msg.conv_id)
                                    && self.chat_away_from_bottom
                                {
                                    self.chat_unread_below = self.chat_unread_below.saturating_add(1);
                                }
                                let viewing = self.window_focused
                                    && self.nav == NavView::Chat
                                    && self.active_conv == Some(msg.conv_id);
                                if !viewing {
                                    if !self.window_focused {
                                        self.pending_attention = true;
                                    }
                                    if self.notifications_enabled && self.prefs_file.is_some() {
                                        pending_notifs.push((
                                            msg.conv_id,
                                            msg.sender_id,
                                            notification_preview(&msg.body, &self.i18n),
                                        ));
                                    }
                                }
                            }
                        }
                        BlinkEvent::TypingIndicator {
                            conv_id,
                            sender_id,
                            is_typing,
                        } => {
                            if sender_id != self_id {
                                if is_typing {
                                    self.typing_peers
                                        .entry(conv_id)
                                        .or_default()
                                        .insert(sender_id, Instant::now() + Duration::from_secs(4));
                                } else if let Some(peers) = self.typing_peers.get_mut(&conv_id) {
                                    peers.remove(&sender_id);
                                    if peers.is_empty() {
                                        self.typing_peers.remove(&conv_id);
                                    }
                                }
                            }
                        }
                        BlinkEvent::MessageStateChanged { conv_id, .. }
                        | BlinkEvent::MessageRecalled { conv_id, .. }
                        | BlinkEvent::ReactionUpdated { conv_id, .. } => {
                            need_convs = true;
                            if self.active_conv == Some(conv_id) {
                                need_msgs = true;
                            }
                        }
                        BlinkEvent::ClipboardSynced(_) => {
                            need_clipboard = true;
                        }
                        BlinkEvent::TotpVaultUpdated => {
                            self.refresh_totp();
                        }
                        BlinkEvent::TransferProgress {
                            blake3_hash,
                            received_chunks,
                            total_chunks,
                        } => {
                            if total_chunks > 0 && received_chunks >= total_chunks {
                                self.transfer_stats.remove(&blake3_hash);
                                self.active_downloads.remove(&blake3_hash);
                                self.blob_cache.remove(&blake3_hash);
                                self.pending_image_decodes.remove(&blake3_hash);
                                if matches!(self.image_cache.get(&blake3_hash), Some(None)) {
                                    self.remove_image_cache(&blake3_hash);
                                }
                                need_msgs = true;
                                need_blobs = true;
                            } else {
                                if let Some(Some(cached_blob)) = self.blob_cache.get_mut(&blake3_hash) {
                                    cached_blob.received_chunks = received_chunks;
                                    cached_blob.total_chunks = total_chunks;
                                }
                                let next = update_transfer_stat(
                                    self.transfer_stats.get(&blake3_hash),
                                    received_chunks,
                                    total_chunks,
                                    std::time::Instant::now(),
                                );
                                self.transfer_stats.insert(blake3_hash, next);
                                if self.drawer_open
                                    && self.drawer_tab == DrawerTab::Files
                                    && self
                                        .last_blob_progress_refresh
                                        .is_none_or(|t| t.elapsed() >= BLOB_PROGRESS_REFRESH_INTERVAL)
                                {
                                    self.last_blob_progress_refresh = Some(Instant::now());
                                    need_blobs = true;
                                }
                            }
                        }
                        BlinkEvent::QuickDropOffered(session) => {
                            self.refresh_quick_drop();
                            self.toast_msg = Some(self.i18n.t_vars(
                                "qd-received-toast",
                                &[("name", session.peer_name.as_str())],
                            ));
                        }
                        BlinkEvent::QuickDropUpdated(_) => {
                            self.refresh_quick_drop();
                        }
                        BlinkEvent::AppBackupRestored { .. } => {
                            need_convs = true;
                            need_msgs = true;
                            need_devices = true;
                            need_blobs = true;
                            need_clipboard = true;
                            self.refresh_totp();
                        }
                        BlinkEvent::UpdateStatusChanged { status } => {
                            self.handle_update_status_changed(status);
                        }
                    }
                }
                Err(TryRecvError::Lagged(_)) => {
                    dirty = true;
                    need_convs = true;
                    need_msgs = true;
                    need_devices = true;
                    need_blobs = true;
                    need_clipboard = true;
                    self.refresh_totp();
                    self.refresh_quick_drop();
                }
                Err(TryRecvError::Empty | TryRecvError::Closed) => break,
            }
        }
        if dirty {
            self.refresh_scoped(
                need_convs,
                need_msgs,
                need_devices,
                need_blobs,
                need_clipboard,
            );
        }
        for (conv_id, sender_id, body) in pending_notifs {
            let muted = self
                .conversations
                .iter()
                .find(|c| c.conv_id == conv_id)
                .map(|c| c.muted)
                .unwrap_or(false);
            if !muted {
                let title = self.notification_title_for(conv_id, sender_id);
                crate::desktop_os::send_os_notification(conv_id, &title, &body);
            }
        }
        dirty
    }

    pub fn refresh(&mut self) {
        self.refresh_scoped(true, true, true, true, true);
        self.refresh_totp();
        self.refresh_quick_drop();
    }

    pub(crate) fn refresh_totp(&mut self) {
        let now_sec = current_wall_ms() / 1000;
        self.totp_codes = self.client.list_totp_codes(now_sec);
        self.totp_last_tick_sec = now_sec;
    }

    pub(crate) fn refresh_quick_drop(&mut self) {
        self.quick_drop_sessions = self.client.list_quick_drop_sessions();
    }


    pub(crate) fn save_prefs(&self) {
        let prefs = crate::desktop_prefs::DesktopPrefs {
            dark_mode: self.dark_mode,
            accent: self.accent.id().to_string(),
            font_scale: self.font_scale.id().to_string(),
            locale: self.i18n.locale().tag().to_string(),
            auto_sync_clip: self.auto_sync_clip,
            notifications_enabled: self.notifications_enabled,
            close_to_background: self.close_to_background,
            launch_at_login: self.launch_at_login,
            auto_check_updates: self.auto_check_updates,
            dismissed_update_version: self.dismissed_update_version.clone(),
            drafts: crate::desktop_prefs::DesktopPrefs::encode_drafts(&self.drafts),
            last_backup_dir: self.last_backup_dir.clone(),
            webdav: self.webdav.to_prefs(),
        };
        prefs.save(self.prefs_file.as_deref());
    }


    pub(crate) fn ensure_event_waker(&mut self, waker: cpui::Waker) {
        if self.waker_started {
            return;
        }
        self.waker_started = true;
        self.ui_waker = Some(waker.clone());
        if self.prefs_file.is_some() {
            crate::desktop_os::register_notification_waker(waker.clone());
        }
        let mut rx = self.client.subscribe_channel();
        std::thread::Builder::new()
            .name("blink-ui-waker".into())
            .spawn(move || {
                while let Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) =
                    rx.blocking_recv()
                {
                    // Coalesce burst events already queued in the channel into a single UI wake.
                    while matches!(rx.try_recv(), Ok(_) | Err(TryRecvError::Lagged(_))) {}
                    waker.wake();
                }
            })
            .ok();
    }

}
