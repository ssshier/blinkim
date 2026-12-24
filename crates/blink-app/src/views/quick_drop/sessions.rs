//! Quick Drop incoming offer banners & transfer session cards.

use crate::icons::{self, BlinkIcon};
use crate::state::{format_bytes, BlinkApp, UiActions};
use crate::theme::{primary_pill_button, tonal_pill_button, DshPalette};
use blink_core::{DeviceId, DeviceInfo, PlatformOs, QuickDropDirection, QuickDropSessionView, QuickDropStatus, TrustLevel};
use cpui::{FileDialog, Ui};
use std::path::{Path, PathBuf};

pub(super) struct QuickDropSessionActions {
    pub accept_session: Option<[u8; 16]>,
    pub decline_session: Option<[u8; 16]>,
    pub cancel_session: Option<[u8; 16]>,
    pub clear_history: bool,
}

impl BlinkApp {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_quick_drop_sessions(
        &self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        incoming_offers: &[&QuickDropSessionView],
        sessions_snapshot: &[QuickDropSessionView],
        save_dir: &Path,
        qd_incoming_title: &str,
        qd_accept: &str,
        qd_decline: &str,
        qd_cancel: &str,
        qd_clear_history: &str,
        qd_sessions_title: &str,
        qd_sessions_empty: &str,
        qd_open_folder: &str,
        qd_dir_sending: &str,
        qd_dir_receiving: &str,
        qd_dir_sent: &str,
        qd_dir_received: &str,
        act: &mut UiActions,
    ) -> QuickDropSessionActions {
        let mut accept_session: Option<[u8; 16]> = None;
        let mut decline_session: Option<[u8; 16]> = None;
        let mut cancel_session: Option<[u8; 16]> = None;
        let mut clear_history = false;

        // Incoming Offer Banners
        for offer in incoming_offers {
            let from_text = self
                .i18n
                .t_vars("qd-incoming-from", &[("name", offer.peer_name.as_str())]);
            let count_str = offer.files.len().to_string();
            let files_count_text = self
                .i18n
                .t_vars("qd-files-count", &[("count", count_str.as_str())]);
            let summary = summarize_files(offer, &files_count_text);
            ui.row()
                .w_fill()
                .p(14)
                .gap(12)
                .items_center()
                .rounded(14)
                .bg(pal.primary.alpha(0.12))
                .border(1, pal.primary.alpha(0.45))
                .children(|ui| {
                    icons::show(ui, BlinkIcon::Download, pal.primary);
                    ui.column().w_fill().min_w(0).gap(3).children(|ui| {
                        ui.text(format!("{qd_incoming_title} · {from_text}"))
                            .w_fill()
                            .truncate()
                            .text_size(13)
                            .font_semibold();
                        ui.text(format!("{}  ({})", summary, format_bytes(offer.total_bytes)))
                            .w_fill()
                            .truncate()
                            .text_size(12)
                            .text_color(pal.on_surface_variant);
                    });
                    if primary_pill_button(ui, qd_accept, None, pal, true, false) {
                        accept_session = Some(offer.session_id);
                    }
                    if tonal_pill_button(ui, qd_decline, None, pal, None, false) {
                        decline_session = Some(offer.session_id);
                    }
                });
        }

        // Transfer History Header
        ui.row().w_fill().items_center().children(|ui| {
            ui.text(format!("{} ({})", qd_sessions_title, sessions_snapshot.len()))
                .text_size(14)
                .font_semibold();
            ui.spacer();
            if !sessions_snapshot.is_empty()
                && ui
                    .button(qd_clear_history)
                    .icon(&icons::bmp(BlinkIcon::Trash2, pal.on_surface_variant))
                    .ghost()
                    .clicked()
            {
                clear_history = true;
            }
        });

        // Transfer Sessions List
        ui.scroll()
            .fill()
            .children(|ui| {
                if sessions_snapshot.is_empty() {
                    ui.column()
                        .w_fill()
                        .p(28)
                        .items_center()
                        .justify_center()
                        .children(|ui| {
                            ui.text(qd_sessions_empty)
                                .text_size(13)
                                .text_color(pal.on_surface_variant);
                        });
                } else {
                    ui.column().w_fill().gap(10).children(|ui| {
                        for sess in sessions_snapshot {
                            let dir_icon = match sess.direction {
                                QuickDropDirection::Sending => BlinkIcon::ArrowUp,
                                QuickDropDirection::Receiving => BlinkIcon::ArrowDown,
                            };
                            let (status_key, status_color) = match sess.status {
                                QuickDropStatus::PendingOffer => ("qd-status-pending", pal.primary),
                                QuickDropStatus::Transferring => ("qd-status-transferring", pal.primary),
                                QuickDropStatus::Completed => ("qd-status-completed", pal.success),
                                QuickDropStatus::Declined => ("qd-status-declined", pal.on_surface_variant),
                                QuickDropStatus::Cancelled => ("qd-status-cancelled", pal.on_surface_variant),
                                QuickDropStatus::Failed => ("qd-status-failed", pal.error),
                            };
                            let status_label = self.i18n.t(status_key);
                            let count_str = sess.files.len().to_string();
                            let files_count_text = self
                                .i18n
                                .t_vars("qd-files-count", &[("count", count_str.as_str())]);
                            let file_summary = summarize_files(sess, &files_count_text);

                            ui.column()
                                .w_fill()
                                .p(14)
                                .gap(8)
                                .rounded(14)
                                .bg(pal.surface_low)
                                .border(1, pal.outline_variant)
                                .children(|ui| {
                                    ui.row().w_fill().items_center().gap(12).children(|ui| {
                                        ui.row()
                                            .w(36)
                                            .h(36)
                                            .rounded(18)
                                            .bg(status_color.alpha(0.12))
                                            .items_center()
                                            .justify_center()
                                            .children(|ui| {
                                                icons::show(ui, dir_icon, status_color);
                                            });
                                        ui.column().w_fill().min_w(0).gap(2).children(|ui| {
                                            let dir_text = match (sess.direction, sess.status) {
                                                (QuickDropDirection::Sending, QuickDropStatus::Completed) => &qd_dir_sent,
                                                (QuickDropDirection::Receiving, QuickDropStatus::Completed) => &qd_dir_received,
                                                (QuickDropDirection::Sending, _) => &qd_dir_sending,
                                                (QuickDropDirection::Receiving, _) => &qd_dir_receiving,
                                            };
                                            let size_text = if sess.status == QuickDropStatus::Completed {
                                                format_bytes(sess.total_bytes)
                                            } else {
                                                format!(
                                                    "{} / {}",
                                                    format_bytes(sess.transferred_bytes),
                                                    format_bytes(sess.total_bytes),
                                                )
                                            };
                                            ui.text(&file_summary)
                                                .w_fill()
                                                .truncate()
                                                .text_size(13)
                                                .font_semibold();
                                            ui.text(format!(
                                                "{dir_text} {}  ·  {size_text}",
                                                sess.peer_name
                                            ))
                                            .w_fill()
                                            .truncate()
                                            .text_size(11)
                                            .text_color(pal.on_surface_variant);
                                        });

                                        // Status pill badge
                                        ui.row()
                                            .px(10)
                                            .py(4)
                                            .rounded(12)
                                            .bg(status_color.alpha(0.12))
                                            .items_center()
                                            .children(|ui| {
                                                ui.text(&status_label)
                                                    .text_size(11)
                                                    .font_semibold()
                                                    .text_color(status_color);
                                            });

                                        if matches!(
                                            sess.status,
                                            QuickDropStatus::PendingOffer
                                                | QuickDropStatus::Transferring
                                        ) {
                                            if ui.button(qd_cancel).ghost().clicked() {
                                                cancel_session = Some(sess.session_id);
                                            }
                                        } else if sess.status == QuickDropStatus::Completed
                                            && sess.direction == QuickDropDirection::Receiving
                                        {
                                            let target_path = sess
                                                .saved_paths
                                                .first()
                                                .map(PathBuf::from)
                                                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                                                .or_else(|| sess.save_dir.as_ref().map(PathBuf::from))
                                                .unwrap_or_else(|| save_dir.to_path_buf());
                                            if tonal_pill_button(
                                                ui,
                                                qd_open_folder,
                                                None,
                                                pal,
                                                Some(pal.primary),
                                                false,
                                            ) {
                                                act.open_path = Some(target_path);
                                            }
                                        }
                                    });

                                    if matches!(
                                        sess.status,
                                        QuickDropStatus::Transferring
                                    ) {
                                        let pct = if sess.total_bytes > 0 {
                                            (sess.transferred_bytes as f64
                                                / sess.total_bytes as f64)
                                                .clamp(0.0, 1.0)
                                        } else {
                                            1.0
                                        };
                                        ui.progress(pct).w_fill();
                                    }
                                    if let Some(ref err) = sess.error {
                                        ui.text(err).text_size(11).text_color(pal.error);
                                    }
                                });
                        }
                    });
                }
            });

        QuickDropSessionActions {
            accept_session,
            decline_session,
            cancel_session,
            clear_history,
        }
    }
}

pub(super) fn summarize_files(session: &QuickDropSessionView, files_count_tpl: &str) -> String {
    if session.files.is_empty() {
        return String::new();
    }
    if session.files.len() == 1 {
        return session.files[0].relative_path.clone();
    }
    let first = &session.files[0].relative_path;
    format!("{first}  ·  {files_count_tpl}")
}

pub(super) struct QuickDropDeferred {
    pub new_policy: Option<blink_core::QuickDropReceivePolicy>,
    pub trigger_pick_files: bool,
    pub trigger_pick_folder: bool,
    pub accept_session: Option<[u8; 16]>,
    pub decline_session: Option<[u8; 16]>,
    pub cancel_session: Option<[u8; 16]>,
    pub clear_history: bool,
}

impl BlinkApp {
    pub(super) fn apply_quick_drop_deferred(
        &mut self,
        ui: &mut Ui<'_>,
        files_key: &str,
        folder_key: &str,
        qd_pick_files: &str,
        qd_pick_folder: &str,
        d: QuickDropDeferred,
    ) {
        if let Some(pol) = d.new_policy {
            self.client.set_quick_drop_receive_policy(pol);
        }
        if d.trigger_pick_files {
            ui.show_file_dialog(files_key, FileDialog::open_files().title(qd_pick_files));
        }
        if d.trigger_pick_folder {
            ui.show_file_dialog(folder_key, FileDialog::open_folder().title(qd_pick_folder));
        }
        if let Some(sid) = d.accept_session {
            match self.client.respond_quick_drop(sid, true, None) {
                Ok(_) => self.refresh_quick_drop(),
                Err(e) => self.toast_msg = Some(e.to_string()),
            }
        }
        if let Some(sid) = d.decline_session {
            match self.client.respond_quick_drop(sid, false, None) {
                Ok(_) => self.refresh_quick_drop(),
                Err(e) => self.toast_msg = Some(e.to_string()),
            }
        }
        if let Some(sid) = d.cancel_session {
            match self.client.cancel_quick_drop(sid) {
                Ok(()) => self.refresh_quick_drop(),
                Err(e) => self.toast_msg = Some(e.to_string()),
            }
        }
        if d.clear_history {
            self.client.clear_quick_drop_history();
            self.refresh_quick_drop();
        }
    }
}

pub(crate) fn sorted_online_quick_drop_peers(
    devices: &[DeviceInfo],
    self_id: DeviceId,
) -> Vec<&DeviceInfo> {
    let mut list: Vec<&DeviceInfo> = devices
        .iter()
        .filter(|d| d.online && d.device_id != self_id)
        .collect();
    list.sort_by(|a, b| {
        let rank = |t: TrustLevel| match t {
            TrustLevel::SelfCluster => 0u8,
            TrustLevel::Verified => 1u8,
            TrustLevel::Unverified => 2u8,
        };
        rank(a.trust_level)
            .cmp(&rank(b.trust_level))
            .then_with(|| a.nickname.to_lowercase().cmp(&b.nickname.to_lowercase()))
    });
    list
}

pub(super) fn os_icon(os: PlatformOs) -> BlinkIcon {
    match os {
        PlatformOs::Android | PlatformOs::Ios => BlinkIcon::Smartphone,
        PlatformOs::MacOs | PlatformOs::Windows | PlatformOs::Linux => BlinkIcon::Laptop,
        PlatformOs::Unknown => BlinkIcon::Monitor,
    }
}

