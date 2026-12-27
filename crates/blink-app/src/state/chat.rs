//! Conversation selection, pagination, composer drafts, typing indicators, and file staging.

use super::{
    formatters::is_image_extension, BlinkApp, NavView, PendingAttachment, SavedScroll,
    MESSAGE_PAGE_SIZE,
};
use blink_core::{ConversationId, ConversationSummary, DeviceId, MessageId};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

impl BlinkApp {
    pub(crate) fn select_conversation(&mut self, conv_id: ConversationId) {
        if self.active_conv == Some(conv_id) {
            return;
        }
        self.sync_active_draft();
        self.stop_typing_if_needed();
        self.active_conv = Some(conv_id);
        self.messages.clear();
        self.has_more_messages = false;
        self.pending_prepend_anchor = None;
        self.chat_away_from_bottom = false;
        self.chat_unread_below = 0;
        self.composer_text = self.drafts.get(&conv_id).cloned().unwrap_or_default();
        self.reply_to = None;
        self.pending_clip = None;
    }

    /// Load the next older page of messages for the active conversation, recording the current
    /// scroll metrics so `views::chat` preserves the user's viewport position after prepending.
    pub fn load_older_messages(&mut self) -> bool {
        let Some(cid) = self.active_conv else {
            return false;
        };
        let Some(oldest_hlc) = self.messages.first().map(|m| m.hlc_ts) else {
            self.has_more_messages = false;
            return false;
        };
        let Ok(mut older) =
            self.client
                .list_messages(cid, Some(oldest_hlc), (MESSAGE_PAGE_SIZE + 1) as u32)
        else {
            return false;
        };
        if older.len() > MESSAGE_PAGE_SIZE {
            let extra = older.len() - MESSAGE_PAGE_SIZE;
            older.drain(0..extra);
            self.has_more_messages = true;
        } else {
            self.has_more_messages = false;
        }
        if !self.messages.is_empty() && !older.is_empty() {
            let existing: HashSet<MessageId> = self.messages.iter().map(|m| m.msg_id).collect();
            older.retain(|m| !existing.contains(&m.msg_id));
        }
        if older.is_empty() {
            return false;
        }
        if let Some((m_cid, offset, extent)) = self.last_chat_scroll_metrics {
            if m_cid == cid {
                self.pending_prepend_anchor = Some((cid, offset, extent));
            }
        }
        older.append(&mut self.messages);
        self.messages = older;
        self.prime_blob_cache_for_messages();
        true
    }

    pub(crate) fn open_conversation_from_notification(&mut self, conv_id: ConversationId) {
        self.nav = NavView::Chat;
        self.clear_image_preview();
        self.forward_msg_id = None;
        self.react_picker_msg = None;
        self.pending_attention = false;
        self.select_conversation(conv_id);
        self.scroll_to_bottom_conv = Some(conv_id);
        self.refresh_scoped(true, true, false, false, false);
        if self.prefs_file.is_some() {
            crate::desktop_os::clear_conversation_notifications(conv_id);
        }
    }

    pub(crate) fn sync_active_draft(&mut self) {
        let Some(cid) = self.active_conv else {
            return;
        };
        let changed = match crate::desktop_prefs::normalize_draft(&self.composer_text) {
            Some(val) => {
                let diff = self.drafts.get(&cid).map(|s| s != &val).unwrap_or(true);
                if diff {
                    self.drafts.insert(cid, val);
                }
                diff
            }
            None => self.drafts.remove(&cid).is_some(),
        };
        if changed {
            self.save_prefs();
        }
    }

    pub(crate) fn notify_typing_activity(&mut self) {
        let Some(cid) = self.active_conv else {
            return;
        };
        if self
            .conversations
            .iter()
            .any(|c| c.conv_id == cid && c.conv_type == blink_core::ConversationType::SelfCluster)
        {
            return;
        }
        if self.composer_text.trim().is_empty() {
            self.stop_typing_if_needed();
            return;
        }
        let now = Instant::now();
        let should_send = match self.last_typing_sent {
            Some((prev, at)) if prev == cid => {
                now.saturating_duration_since(at) >= Duration::from_secs(2)
            }
            _ => true,
        };
        if should_send {
            self.last_typing_sent = Some((cid, now));
            let _ = self.client.send_typing(cid, true);
        }
    }

    pub(crate) fn stop_typing_if_needed(&mut self) {
        if let Some((cid, _)) = self.last_typing_sent.take() {
            let _ = self.client.send_typing(cid, false);
        }
    }

    pub(crate) fn prune_expired_typing(&mut self, now: Instant) -> Option<Duration> {
        let mut earliest: Option<Duration> = None;
        self.typing_peers.retain(|_, peers| {
            peers.retain(|_, deadline| {
                if *deadline <= now {
                    return false;
                }
                let rem = deadline.saturating_duration_since(now);
                earliest = Some(match earliest {
                    Some(cur) => cur.min(rem),
                    None => rem,
                });
                true
            });
            !peers.is_empty()
        });
        earliest
    }

    pub(crate) fn is_conv_typing(&self, conv_id: ConversationId) -> bool {
        self.typing_peers
            .get(&conv_id)
            .is_some_and(|peers| !peers.is_empty())
    }

    pub(crate) fn total_unread_count(&self) -> u32 {
        self.conversations
            .iter()
            .filter(|c| !c.muted)
            .map(|c| c.unread_count)
            .sum()
    }

    pub(crate) fn conversation_display_title(&self, conv: &ConversationSummary) -> String {
        if conv.conv_type == blink_core::ConversationType::SelfCluster {
            self.i18n.t("badge-self-cluster")
        } else {
            conv.title.clone()
        }
    }

    pub(crate) fn notification_title_for(
        &self,
        conv_id: ConversationId,
        sender_id: DeviceId,
    ) -> String {
        let sender_name = self
            .discovered_devices
            .iter()
            .find(|d| d.device_id == sender_id)
            .map(|d| d.nickname.clone())
            .unwrap_or_else(|| sender_id.short_fingerprint());
        match self.conversations.iter().find(|c| c.conv_id == conv_id) {
            Some(conv) if conv.conv_type == blink_core::ConversationType::SelfCluster => {
                self.i18n.t("badge-self-cluster")
            }
            Some(conv) if conv.conv_type == blink_core::ConversationType::Group => {
                format!("{} · {}", conv.title, sender_name)
            }
            Some(conv) if !conv.title.is_empty() => conv.title.clone(),
            _ => sender_name,
        }
    }

    /// Automatically clears unread badge when the user is viewing the active conversation.
    pub(crate) fn mark_active_conversation_read(&mut self) {
        if !self.window_focused || self.nav != NavView::Chat {
            return;
        }
        let Some(cid) = self.active_conv else {
            return;
        };
        let Some(conv) = self.conversations.iter_mut().find(|c| c.conv_id == cid) else {
            return;
        };
        if conv.unread_count == 0 {
            return;
        }
        let up_to_hlc = self
            .messages
            .last()
            .map(|m| m.hlc_ts)
            .unwrap_or(conv.last_msg_hlc);
        if self.client.mark_read(cid, up_to_hlc).is_ok() {
            conv.unread_count = 0;
            if self.prefs_file.is_some() {
                crate::desktop_os::clear_conversation_notifications(cid);
            }
        }
    }

    pub(crate) fn request_scroll_to_bottom(&mut self, conv_id: ConversationId) {
        self.conv_scroll.insert(conv_id, SavedScroll::Bottom);
        self.scroll_to_bottom_conv = Some(conv_id);
        if self.active_conv == Some(conv_id) {
            self.chat_away_from_bottom = false;
            self.chat_unread_below = 0;
        }
    }

    pub(crate) fn spawn_send_file(&mut self, cid: ConversationId, path: PathBuf) {
        let client = self.client.clone();
        let tx = self.send_result_tx.clone();
        let waker = self.ui_waker.clone();
        self.client.spawn_blocking_io(move || {
            let res = match path.to_str() {
                Some(s) if client.send_file(cid, s).is_ok() => Ok(()),
                _ => Err(path),
            };
            let _ = tx.send((cid, res));
            if let Some(w) = waker {
                w.wake();
            }
        });
    }

    pub fn send_composer(&mut self) {
        let text = self.composer_text.trim().to_string();
        if let Some(cid) = self.active_conv {
            let mut attachments = self.pending_attachments.remove(&cid).unwrap_or_default();
            if text.is_empty() && attachments.is_empty() {
                return;
            }
            let mut sent = false;
            if self.ui_waker.is_some() {
                for att in attachments.drain(..) {
                    self.spawn_send_file(cid, att.path);
                }
            } else {
                attachments.retain(|att| {
                    let ok = att
                        .path
                        .to_str()
                        .is_some_and(|s| self.client.send_file(cid, s).is_ok());
                    sent |= ok;
                    !ok
                });
                if sent {
                    self.toast_msg = Some(self.i18n.t("toast-file-sent"));
                }
            }
            if !text.is_empty() {
                let reply_id = self.reply_to.as_ref().map(|(id, _)| *id);
                if text == "/clip" {
                    match self.client.push_clipboard(cid) {
                        Ok(_) => {
                            sent = true;
                            self.toast_msg = Some(self.i18n.t("toast-clip-pushed"));
                        }
                        Err(e) => {
                            let err = e.to_string();
                            self.toast_msg =
                                Some(self.i18n.t_vars("toast-clip-error", &[("err", &err)]));
                        }
                    }
                } else if self.client.send_text(cid, text, reply_id, vec![]).is_ok() {
                    sent = true;
                }
            }
            if !attachments.is_empty() {
                self.pending_attachments.insert(cid, attachments);
                self.toast_msg = Some(self.i18n.t("toast-attachment-failed"));
            }
            self.composer_text.clear();
            self.reply_to = None;
            self.sync_active_draft();
            self.stop_typing_if_needed();
            if sent {
                self.request_scroll_to_bottom(cid);
                self.refresh_scoped(true, true, false, true, false);
            }
        }
    }

    pub(crate) fn stage_file(&mut self, path: std::path::PathBuf) {
        let Some(cid) = self.active_conv else { return };
        let Ok(metadata) = path.metadata() else {
            self.toast_msg = Some(self.i18n.t("toast-attachment-unavailable"));
            return;
        };
        if !metadata.is_file() || path.to_str().is_none() {
            self.toast_msg = Some(self.i18n.t("toast-attachment-unavailable"));
            return;
        }
        let attachments = self.pending_attachments.entry(cid).or_default();
        if attachments.iter().any(|a| a.path == path) {
            return;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
            .to_string();
        let size_bytes = metadata.len();
        let is_image = is_image_extension(&path);
        attachments.push(PendingAttachment {
            path,
            name,
            size_bytes,
            is_image,
        });
    }

    pub(crate) fn stage_pasted_image(&mut self, png_bytes: &[u8]) {
        if png_bytes.is_empty() {
            return;
        }
        let dir = self.client.downloads_dir().join("pasted");
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let name = format!("pasted_{ts}.png");
        let path = dir.join(name);
        if std::fs::write(&path, png_bytes).is_ok() {
            self.stage_file(path);
        }
    }

    pub(crate) fn filtered_conversations(&self) -> Vec<ConversationSummary> {
        let q = self.search_query.trim().to_lowercase();
        let self_cluster_title = self.i18n.t("badge-self-cluster").to_lowercase();
        self.conversations
            .iter()
            .filter(|c| {
                q.is_empty()
                    || c.title.to_lowercase().contains(&q)
                    || (c.conv_type == blink_core::ConversationType::SelfCluster
                        && self_cluster_title.contains(&q))
                    || c.last_preview
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&q)
            })
            .cloned()
            .collect()
    }

}
