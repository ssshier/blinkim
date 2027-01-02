//! Desktop UI action dispatcher (composer, clipboard, TOTP, settings, theme).

use crate::desktop_os;
use crate::state::{
    format_bytes, open_external_url, open_in_file_manager, read_system_clipboard_files,
    BlinkApp, NavView, UiActions,
};
use crate::theme::dsh_theme;
use crate::to_cpui_locale;
use blink_core::BlinkError;
use blink_i18n::I18n;
use cpui::{TextScale, Ui};

impl BlinkApp {
    pub(super) fn apply_composer_and_tool_actions(&mut self, ui: &mut Ui<'_>, act: UiActions) {
        if let Some(paste) = act.handle_composer_paste {
            let pasted_files = read_system_clipboard_files();
            if !pasted_files.is_empty() {
                // Undo any bare filename text inserted by OS pasteboard alongside file URLs
                self.composer_text = paste.prev_composer;
                self.sync_active_draft();
                for path in pasted_files {
                    self.stage_file(path);
                }
            } else if let Some(png_bytes) = paste.clip_image_png.filter(|b| !b.is_empty()) {
                self.composer_text = paste.prev_composer;
                self.sync_active_draft();
                self.stage_pasted_image(&png_bytes);
            } else if !paste.shift_held {
                if let Some(html) = self.client.read_clipboard_html() {
                    let plain = paste.clip_plain.unwrap_or_default();
                    let md = blink_core::html_to_markdown(&html, &plain);
                    if !md.is_empty() && md != plain {
                        if let Some(updated) = replace_pasted_segment(
                            &paste.prev_composer,
                            &self.composer_text,
                            &plain,
                            &md,
                        ) {
                            self.composer_text = updated;
                            self.sync_active_draft();
                        }
                    }
                }
            }
        }
        if let Some((cid, idx)) = act.remove_attachment {
            if let Some(files) = self.pending_attachments.get_mut(&cid) {
                if idx < files.len() {
                    files.remove(idx);
                }
                if files.is_empty() {
                    self.pending_attachments.remove(&cid);
                }
            }
        }
        if act.trigger_send {
            self.send_composer();
        }
        if self.pending_clip != self.active_conv || self.nav != NavView::Chat {
            self.pending_clip = None;
        }
        if act.request_clip_confirmation {
            self.pending_clip = self.active_conv;
            self.nav = NavView::Chat;
        }
        if let Some(cid) = act.send_clip {
            if self.nav == NavView::Chat && self.active_conv == Some(cid) {
                self.pending_clip = None;
                match self.client.push_clipboard(cid) {
                    Ok(_) => {
                        self.toast_msg = Some(self.i18n.t("toast-clip-pushed"));
                        self.request_scroll_to_bottom(cid);
                    }
                    Err(BlinkError::Clipboard(_)) => {
                        self.toast_msg = Some(self.i18n.t("toast-clip-unavailable"));
                    }
                    Err(e) => {
                        let err = e.to_string();
                        self.toast_msg =
                            Some(self.i18n.t_vars("toast-clip-error", &[("err", &err)]));
                    }
                }
                self.refresh();
            }
        }
        if let Some((blob_hash, fallback)) = act.forward_clip_text {
            if let Some(cid) = self.active_conv {
                let full = blob_hash
                    .and_then(|h| self.client.read_clipboard_full_text(&h).ok().flatten())
                    .unwrap_or(fallback);
                match self.client.send_text(cid, full, None, vec![]) {
                    Ok(_) => {
                        self.request_scroll_to_bottom(cid);
                        self.nav = NavView::Chat;
                        self.toast_msg = Some(self.i18n.t("toast-forwarded"));
                        self.refresh();
                    }
                    Err(e) => {
                        let err = e.to_string();
                        self.toast_msg =
                            Some(self.i18n.t_vars("toast-forward-failed", &[("err", &err)]));
                    }
                }
            }
        }
        if let Some(txt) = act.copy_text {
            ui.copy_text(&txt);
            let _ = self.client.write_clipboard_text(&txt);
            self.toast_msg = Some(self.i18n.t("toast-copied"));
        }
        if let Some((hash, fallback)) = act.copy_clip_blob {
            let full = self
                .client
                .read_clipboard_full_text(&hash)
                .ok()
                .flatten()
                .unwrap_or(fallback);
            ui.copy_text(&full);
            let _ = self.client.write_clipboard_text(&full);
            self.toast_msg = Some(self.i18n.t("toast-copied"));
        }
        if act.sync_keys {
            let self_id = self.client.self_device_id();
            let mut requested = 0usize;
            if let Some(cid) = self.active_conv {
                for &member_id in &self.active_members {
                    if member_id != self_id && self.client.request_sync(member_id, cid).is_ok() {
                        requested += 1;
                    }
                }
            }
            self.client.on_network_changed();
            self.refresh();
            self.toast_msg = Some(if requested > 0 {
                let count = requested.to_string();
                self.i18n
                    .t_vars("toast-sync-keys-requested", &[("count", &count)])
            } else {
                self.i18n.t("toast-sync-keys-no-peer")
            });
        }
        if let Some(mid) = act.toggle_clip_msg {
            if !self.expanded_clip_msgs.remove(&mid) {
                self.expanded_clip_msgs.insert(mid);
            }
        }
        if let Some(cid) = act.toggle_clip_item {
            if !self.expanded_clip_items.remove(&cid) {
                self.expanded_clip_items.insert(cid);
            }
        }
        if let Some((id, code)) = act.copy_totp_code {
            self.client.suppress_clipboard_sync_text(&code);
            let _ = self.client.write_sensitive_clipboard_text(&code);
            ui.copy_text(&code);
            self.totp_copied_id = Some((id, std::time::Instant::now() + std::time::Duration::from_millis(1600)));
            self.toast_msg = Some(self.i18n.t("totp-toast-copied"));
        }
        if let Some((id, pinned)) = act.toggle_pin_totp {
            if let Some(existing) = self.totp_codes.iter().find(|c| c.id == id).cloned() {
                match self.client.update_totp_entry(
                    id,
                    existing.issuer,
                    existing.account,
                    existing.note,
                    pinned,
                ) {
                    Ok(_) => {
                        self.refresh_totp();
                        self.toast_msg = Some(self.i18n.t("totp-toast-updated"));
                    }
                    Err(e) => self.toast_msg = Some(e.to_string()),
                }
            }
        }
        if act.sync_totp_now {
            self.client.sync_totp_vault_now();
            self.toast_msg = Some(self.i18n.t("totp-toast-synced"));
        }
        if let Some(hash) = act.copy_image_blob {
            match self.copy_preview_image(&hash) {
                Ok(_) => self.toast_msg = Some(self.i18n.t("toast-image-copied")),
                Err(e) => {
                    let err = e.to_string();
                    self.toast_msg =
                        Some(self.i18n.t_vars("toast-copy-image-failed", &[("err", &err)]));
                }
            }
        }
        if let Some((peer_id, hash)) = act.download_clip_image {
            match self
                .client
                .request_clipboard_image_download(peer_id, hash, false)
            {
                Ok(_) => {
                    self.toast_msg = Some(self.i18n.t("image-loading"));
                    self.refresh();
                }
                Err(e) => {
                    let err = e.to_string();
                    self.toast_msg =
                        Some(self.i18n.t_vars("toast-download-failed", &[("err", &err)]));
                }
            }
        }
        if let Some(mid) = act.recall_msg {
            let _ = self.client.recall_message(mid);
            self.refresh();
        }
        if let Some((mid, emoji)) = act.react_msg {
            let _ = self.client.add_reaction(mid, emoji);
            self.refresh();
        }
        if let Some(rep) = act.set_reply {
            self.reply_to = Some(rep);
        }
        if let Some(dark) = act.set_dark_mode {
            if self.dark_mode != dark {
                self.dark_mode = dark;
                ui.set_theme(dsh_theme(dark, self.accent));
                self.save_prefs();
            }
        }
        if let Some(acc) = act.set_accent {
            if self.accent != acc {
                self.accent = acc;
                ui.set_theme(dsh_theme(self.dark_mode, acc));
                self.save_prefs();
            }
        }
        if let Some(scale) = act.set_font_scale {
            if self.font_scale != scale {
                self.font_scale = scale;
                ui.set_text_scale(TextScale::Fixed(scale.factor()));
                self.save_prefs();
            }
        }
        if let Some(loc) = act.set_locale {
            self.i18n = I18n::new(loc);
            self.client.set_update_locale(loc.tag().to_string());
            ui.set_locale(to_cpui_locale(loc));
            if self.prefs_file.is_some() {
                desktop_os::update_tray_labels(&self.i18n.t("tray-open"), &self.i18n.t("tray-quit"));
            }
            self.save_prefs();
        }
        if let Some(enabled) = act.set_auto_sync_clip {
            self.auto_sync_clip = enabled;
            self.client.set_auto_clipboard_sync(enabled);
            self.save_prefs();
        }
        if let Some(enabled) = act.set_notifications {
            self.notifications_enabled = enabled;
            self.save_prefs();
            if enabled && self.prefs_file.is_some() {
                desktop_os::request_notification_permission();
            }
        }
        if let Some(enabled) = act.set_close_to_bg {
            self.close_to_background = enabled;
            self.save_prefs();
        }
        if let Some(enabled) = act.set_launch_at_login {
            let res = if self.prefs_file.is_some() {
                desktop_os::set_launch_at_login(enabled)
            } else {
                Ok(())
            };
            match res {
                Ok(()) => {
                    self.launch_at_login = enabled;
                    self.save_prefs();
                }
                Err(e) => {
                    self.toast_msg = Some(format!("{}: {e}", self.i18n.t("toast-launch-login-failed")));
                }
            }
        }
        if let Some(enabled) = act.set_os_share_menu {
            let menu_label = self.i18n.t("settings-os-share-menu-label");
            let res = if self.prefs_file.is_some() {
                desktop_os::share_menu::set_os_share_menu_installed(enabled, &menu_label)
            } else {
                Ok(())
            };
            match res {
                Ok(()) => {
                    self.os_share_menu_installed = enabled;
                    self.toast_msg = Some(self.i18n.t(if enabled {
                        "toast-os-share-enabled"
                    } else {
                        "toast-os-share-disabled"
                    }));
                }
                Err(e) => {
                    self.toast_msg = Some(format!("{}: {e}", self.i18n.t("toast-os-share-failed")));
                }
            }
        }
        if let Some(p) = act.open_path {
            open_in_file_manager(&p);
        }
        if let Some(url) = act.open_url {
            open_external_url(&url);
        }
        if let Some((peer_id, hash, fname, size, chunks, fkey)) = act.download_file {
            match self.client.request_file_download(
                peer_id,
                hash,
                fname.clone(),
                size,
                chunks,
                fkey,
                self.client.downloads_dir(),
            ) {
                Ok(dest) => {
                    self.active_downloads.insert(hash);
                    self.toast_msg = Some(format!("{} → {}", fname, dest.display()));
                    self.refresh();
                }
                Err(e) => {
                    let err = e.to_string();
                    self.toast_msg =
                        Some(self.i18n.t_vars("toast-download-failed", &[("err", &err)]));
                }
            }
        }
        if let Some(hash) = act.cancel_download {
            let _ = self.client.cancel_download(hash, true);
            self.active_downloads.remove(&hash);
            self.transfer_stats.remove(&hash);
            self.blob_cache.remove(&hash);
            self.toast_msg = Some(self.i18n.t("toast-download-cancelled"));
            self.refresh();
        }
        if act.run_blob_gc {
            match self.client.run_blob_gc(0, 0) {
                Ok(report) => {
                    self.blob_cache.clear();
                    self.storage_stats = self.client.blob_storage_stats().ok();
                    self.storage_stats_refreshed_at = Some(std::time::Instant::now());
                    let removed = report.removed_orphan_blobs
                        + report.evicted_quota_blobs
                        + report.removed_part_files
                        + report.removed_thumb_files;
                    if report.freed_bytes > 0 || removed > 0 {
                        self.toast_msg = Some(format!(
                            "{} {}",
                            self.i18n.t("toast-cache-cleaned"),
                            format_bytes(report.freed_bytes),
                        ));
                    } else {
                        self.toast_msg = Some(self.i18n.t("toast-cache-nothing"));
                    }
                }
                Err(e) => {
                    let err = e.to_string();
                    self.toast_msg =
                        Some(self.i18n.t_vars("toast-cache-clean-failed", &[("err", &err)]));
                }
            }
        }
        if act.clear_toast {
            self.active_toast = None;
        }
        // Actions can post a new notice after the banner has already been drawn.
        if act.clear_toast || self.toast_msg.is_some() {
            ui.request_repaint();
        }
    }
}

/// Replaces the newly pasted plain-text slice between `prev` and `current` with converted Markdown.
pub(crate) fn replace_pasted_segment(
    prev: &str,
    current: &str,
    plain: &str,
    markdown: &str,
) -> Option<String> {
    if prev == current {
        return None;
    }
    let mut prefix = 0usize;
    for (a, b) in prev.chars().zip(current.chars()) {
        if a != b {
            break;
        }
        prefix += a.len_utf8();
    }
    let mut suffix = 0usize;
    for (a, b) in prev[prefix..].chars().rev().zip(current[prefix..].chars().rev()) {
        if a != b {
            break;
        }
        suffix += a.len_utf8();
    }
    let ins_end = current.len().saturating_sub(suffix);
    let inserted = &current[prefix..ins_end];
    if inserted.is_empty() {
        return None;
    }
    let norm_ins = inserted.replace("\r\n", "\n").replace('\r', "\n");
    let norm_plain = plain.replace("\r\n", "\n").replace('\r', "\n");
    let (rep_start, rep_end) = if norm_plain.is_empty() || norm_ins == norm_plain {
        (prefix, ins_end)
    } else if norm_ins.trim() == norm_plain.trim() {
        let lead = inserted.len() - inserted.trim_start().len();
        let trail = inserted.len() - inserted.trim_end().len();
        (prefix + lead, ins_end.saturating_sub(trail))
    } else {
        return None;
    };
    let mut out = String::with_capacity(current.len() - (rep_end - rep_start) + markdown.len());
    out.push_str(&current[..rep_start]);
    out.push_str(markdown);
    out.push_str(&current[rep_end..]);
    Some(out)
}

#[cfg(test)]
mod paste_tests {
    use super::replace_pasted_segment;

    #[test]
    fn replaces_pasted_rich_segment_in_empty_middle_and_selection() {
        assert_eq!(
            replace_pasted_segment("", "Hello bold", "Hello bold", "Hello **bold**"),
            Some("Hello **bold**".into())
        );
        assert_eq!(
            replace_pasted_segment("前面 后面", "前面 粗体 后面", "粗体", "**粗体**"),
            Some("前面 **粗体** 后面".into())
        );
        assert_eq!(
            replace_pasted_segment("old text!", "new bold!", "new bold", "**new bold**"),
            Some("**new bold**!".into())
        );
        assert_eq!(
            replace_pasted_segment("abc", "abc", "x", "**x**"),
            None
        );
    }
}
