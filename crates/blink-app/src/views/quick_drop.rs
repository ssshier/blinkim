//! VIEW: 局域网快传 (Quick Drop — 2-Pane Floating Mist Glass)

use crate::icons::{self, BlinkIcon};
use crate::state::{format_bytes, BlinkApp, UiActions};
use crate::theme::{primary_pill_button, tonal_pill_button, DshPalette};
use blink_core::{
    DeviceId, DeviceInfo, PlatformOs, QuickDropDirection, QuickDropReceivePolicy,
    QuickDropSessionView, QuickDropStatus, TrustLevel,
};
use cpui::{CursorIcon, FileDialog, FileDialogOutcome, Ui};
use std::path::PathBuf;

const QD_FILES_DIALOG_KEY: &str = "quick_drop_open_files";
const QD_FOLDER_DIALOG_KEY: &str = "quick_drop_open_folder";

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

fn os_icon(os: PlatformOs) -> BlinkIcon {
    match os {
        PlatformOs::Android | PlatformOs::Ios => BlinkIcon::Smartphone,
        PlatformOs::MacOs | PlatformOs::Windows | PlatformOs::Linux => BlinkIcon::Laptop,
        PlatformOs::Unknown => BlinkIcon::Monitor,
    }
}

fn summarize_files(session: &QuickDropSessionView, files_count_tpl: &str) -> String {
    if session.files.is_empty() {
        return String::new();
    }
    if session.files.len() == 1 {
        return session.files[0].relative_path.clone();
    }
    let first = &session.files[0].relative_path;
    format!("{first}  ·  {files_count_tpl}")
}

impl BlinkApp {
    pub(crate) fn render_quick_drop_view(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        self_id: DeviceId,
        files_hovering: bool,
        act: &mut UiActions,
    ) {
        // Consume native file/folder dialog outcomes if any
        let mut chosen_paths: Vec<PathBuf> = Vec::new();
        for key in [QD_FILES_DIALOG_KEY, QD_FOLDER_DIALOG_KEY] {
            match ui.file_dialog_outcome(key) {
                Some(FileDialogOutcome::Chosen(paths)) => {
                    chosen_paths.extend(paths.iter().cloned());
                }
                Some(FileDialogOutcome::Unavailable) => {
                    self.toast_msg = Some("File dialog unavailable".into());
                }
                _ => {}
            }
        }
        if !chosen_paths.is_empty() {
            if let Some(target) = self.resolve_quick_drop_target(self_id) {
                self.spawn_send_quick_drop(target, chosen_paths);
            } else {
                self.toast_msg = Some(self.i18n.t("qd-select-device-first"));
            }
        }

        // Prepare localized labels
        let qd_title = self.i18n.t("qd-title");
        let qd_subtitle = self.i18n.t("qd-subtitle");
        let qd_online_devices = self.i18n.t("qd-online-devices");
        let qd_no_online_devices = self.i18n.t("qd-no-online-devices");
        let qd_no_online_desc = self.i18n.t("qd-no-online-desc");
        let qd_self_badge = self.i18n.t("qd-self-badge");
        let qd_verified_badge = self.i18n.t("qd-verified-badge");
        let qd_unverified_badge = self.i18n.t("qd-unverified-badge");
        let qd_policy_label = self.i18n.t("qd-policy-label");
        let qd_policy_auto_self = self.i18n.t("qd-policy-auto-self");
        let qd_policy_auto_all = self.i18n.t("qd-policy-auto-all");
        let qd_policy_always_ask = self.i18n.t("qd-policy-always-ask");
        let qd_save_dir_label = self.i18n.t("qd-save-dir-label");
        let qd_open_save_dir = self.i18n.t("qd-open-save-dir");
        let qd_pick_files = self.i18n.t("qd-pick-files");
        let qd_pick_folder = self.i18n.t("qd-pick-folder");
        let qd_drop_hint = self.i18n.t("qd-drop-hint");
        let qd_drop_active = self.i18n.t("qd-drop-active");
        let qd_select_device_first = self.i18n.t("qd-select-device-first");
        let qd_incoming_title = self.i18n.t("qd-incoming-title");
        let qd_accept = self.i18n.t("qd-accept");
        let qd_decline = self.i18n.t("qd-decline");
        let qd_cancel = self.i18n.t("qd-cancel");
        let qd_clear_history = self.i18n.t("qd-clear-history");
        let qd_sessions_title = self.i18n.t("qd-sessions-title");
        let qd_sessions_empty = self.i18n.t("qd-sessions-empty");
        let qd_open_folder = self.i18n.t("qd-open-folder");
        let qd_dir_sending = self.i18n.t("qd-dir-sending");
        let qd_dir_receiving = self.i18n.t("qd-dir-receiving");
        let qd_dir_sent = self.i18n.t("qd-dir-sent");
        let qd_dir_received = self.i18n.t("qd-dir-received");

        // Ensure selected target is still online; otherwise auto-pick first online peer
        let online_peers: Vec<DeviceInfo> =
            sorted_online_quick_drop_peers(&self.discovered_devices, self_id)
                .into_iter()
                .cloned()
                .collect();
        if let Some(sel) = self.quick_drop_target {
            if !online_peers.iter().any(|d| d.device_id == sel) {
                self.quick_drop_target = online_peers.first().map(|d| d.device_id);
            }
        } else {
            self.quick_drop_target = online_peers.first().map(|d| d.device_id);
        }

        let current_policy = self.client.quick_drop_receive_policy();
        let save_dir = self.client.default_quick_drop_dir();
        let save_dir_display = save_dir.to_string_lossy().into_owned();

        let mut accept_session: Option<[u8; 16]> = None;
        let mut decline_session: Option<[u8; 16]> = None;
        let mut cancel_session: Option<[u8; 16]> = None;
        let mut clear_history = false;
        let mut new_policy: Option<QuickDropReceivePolicy> = None;
        let mut trigger_pick_files = false;
        let mut trigger_pick_folder = false;

        // =====================================================================
        // LEFT PANE: Online Devices + Receive Policy + Save Directory
        // =====================================================================
        ui.column()
            .w(292)
            .h_fill()
            .overflow_hidden()
            .p(16)
            .gap(14)
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.text(&qd_title).text_size(18).font_semibold();
                ui.text(&qd_subtitle)
                    .text_size(12)
                    .text_color(pal.on_surface_variant);

                ui.row().w_fill().items_center().children(|ui| {
                    ui.text(format!("{} ({})", qd_online_devices, online_peers.len()))
                        .text_size(11)
                        .font_semibold()
                        .text_color(pal.on_surface_variant);
                });

                ui.scroll()
                    .fill()
                    .children(|ui| {
                        if online_peers.is_empty() {
                            ui.column()
                                .w_fill()
                                .p(14)
                                .gap(6)
                                .rounded(14)
                                .bg(pal.surface_low)
                                .border(1, pal.outline_variant)
                                .children(|ui| {
                                    ui.text(&qd_no_online_devices).text_size(13).font_semibold();
                                    ui.text(&qd_no_online_desc)
                                        .text_size(11)
                                        .text_color(pal.on_surface_variant);
                                });
                        } else {
                            ui.column().w_fill().gap(8).children(|ui| {
                                for dev in &online_peers {
                                    let active = self.quick_drop_target == Some(dev.device_id);
                                    let bg = if active {
                                        pal.primary.alpha(0.10)
                                    } else {
                                        pal.surface_low
                                    };
                                    let icon_bg = if active {
                                        pal.primary.alpha(0.15)
                                    } else {
                                        pal.surface_container
                                    };
                                    let icon_fg = if active {
                                        pal.primary
                                    } else {
                                        pal.on_surface_variant
                                    };
                                    let fg = if active {
                                        pal.primary
                                    } else {
                                        pal.on_surface
                                    };
                                    let sub_fg = pal.on_surface_variant;
                                    let badge = match dev.trust_level {
                                        TrustLevel::SelfCluster => qd_self_badge.as_str(),
                                        TrustLevel::Verified => qd_verified_badge.as_str(),
                                        TrustLevel::Unverified => qd_unverified_badge.as_str(),
                                    };
                                    let (_, resp) = ui
                                        .row()
                                        .w_fill()
                                        .px(12)
                                        .py(10)
                                        .gap(10)
                                        .items_center()
                                        .rounded(14)
                                        .bg(bg)
                                        .border(
                                            1,
                                            if active {
                                                pal.primary.alpha(0.42)
                                            } else {
                                                pal.outline_variant
                                            },
                                        )
                                        .children_with_response(|ui| {
                                            ui.row()
                                                .w(34)
                                                .h(34)
                                                .rounded(17)
                                                .bg(icon_bg)
                                                .items_center()
                                                .justify_center()
                                                .children(|ui| {
                                                    icons::show(ui, os_icon(dev.os), icon_fg);
                                                });
                                            ui.column().w_fill().gap(2).children(|ui| {
                                                ui.text(&dev.nickname)
                                                    .text_size(13)
                                                    .font_semibold()
                                                    .text_color(fg);
                                                let meta = match dev.last_ip.as_deref() {
                                                    Some(ip) => format!("{badge} · {ip}"),
                                                    None => badge.to_string(),
                                                };
                                                ui.text(meta).text_size(11).text_color(sub_fg);
                                            });
                                            if active {
                                                icons::show(ui, BlinkIcon::Check, pal.primary);
                                            }
                                        });
                                    if resp.hovered() {
                                        ui.set_cursor(CursorIcon::Pointer);
                                    }
                                    if resp.clicked() {
                                        self.quick_drop_target = Some(dev.device_id);
                                    }
                                }
                            });
                        }
                    });

                // Receive Policy selector
                ui.column()
                    .w_fill()
                    .p(12)
                    .gap(8)
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.text(&qd_policy_label)
                            .text_size(11)
                            .font_semibold()
                            .text_color(pal.on_surface_variant);
                        let policies = [
                            (QuickDropReceivePolicy::AutoAcceptSelf, qd_policy_auto_self.as_str()),
                            (QuickDropReceivePolicy::AutoAcceptAll, qd_policy_auto_all.as_str()),
                            (QuickDropReceivePolicy::AlwaysAsk, qd_policy_always_ask.as_str()),
                        ];
                        for (pol, label) in policies {
                            let active = current_policy == pol;
                            let row_bg = if active {
                                pal.primary.alpha(0.16)
                            } else {
                                pal.surface.alpha(0.0)
                            };
                            let fg = if active { pal.primary } else { pal.on_surface };
                            let (_, resp) = ui
                                .row()
                                .w_fill()
                                .px(10)
                                .py(6)
                                .gap(8)
                                .items_center()
                                .rounded(10)
                                .bg(row_bg)
                                .children_with_response(|ui| {
                                    icons::show(
                                        ui,
                                        if active {
                                            BlinkIcon::Check
                                        } else {
                                            BlinkIcon::Shield
                                        },
                                        fg,
                                    );
                                    ui.text(label)
                                        .text_size(12)
                                        .font_semibold()
                                        .text_color(fg);
                                });
                            if resp.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if resp.clicked() {
                                new_policy = Some(pol);
                            }
                        }
                    });

                // Default Save Directory footer
                ui.column()
                    .w_fill()
                    .p(10)
                    .gap(6)
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.row().w_fill().items_center().children(|ui| {
                            ui.text(&qd_save_dir_label)
                                .text_size(11)
                                .font_semibold()
                                .text_color(pal.on_surface_variant);
                            ui.spacer();
                            if tonal_pill_button(
                                ui,
                                &qd_open_save_dir,
                                None,
                                pal,
                                Some(pal.primary),
                                false,
                            ) {
                                act.open_path = Some(save_dir.clone());
                            }
                        });
                        ui.text(&save_dir_display)
                            .text_size(11)
                            .text_color(pal.on_surface_variant);
                    });
            });

        // =====================================================================
        // RIGHT PANE: Drop Zone + Incoming Offers + Transfer Sessions
        // =====================================================================
        let selected_device = self
            .quick_drop_target
            .and_then(|id| online_peers.iter().find(|d| d.device_id == id))
            .cloned();
        let sessions_snapshot = self.quick_drop_sessions.clone();
        let incoming_offers: Vec<&QuickDropSessionView> = sessions_snapshot
            .iter()
            .filter(|s| {
                s.direction == QuickDropDirection::Receiving
                    && s.status == QuickDropStatus::PendingOffer
            })
            .collect();

        ui.column()
            .fill()
            .overflow_hidden()
            .p(20)
            .gap(16)
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                // Drop Zone & Send Controls
                let drop_border = if files_hovering {
                    pal.primary
                } else {
                    pal.primary.alpha(0.20)
                };
                let drop_bg = if files_hovering {
                    pal.primary.alpha(0.11)
                } else {
                    pal.primary.alpha(0.035)
                };
                ui.row()
                    .w_fill()
                    .p(20)
                    .gap(14)
                    .items_center()
                    .rounded(16)
                    .bg(drop_bg)
                    .border(if files_hovering { 2 } else { 1 }, drop_border)
                    .children(|ui| {
                        ui.row()
                            .w(44)
                            .h(44)
                            .rounded(22)
                            .bg(pal.primary.alpha(0.13))
                            .items_center()
                            .justify_center()
                            .children(|ui| {
                                icons::show(ui, BlinkIcon::Forward, pal.primary);
                            });
                        ui.column().w_fill().gap(4).children(|ui| {
                            if let Some(ref target) = selected_device {
                                ui.text(format!("{} · {}", qd_dir_sending, target.nickname))
                                    .text_size(15)
                                    .font_semibold();
                            } else {
                                ui.text(&qd_select_device_first)
                                    .text_size(14)
                                    .text_color(pal.on_surface_variant);
                            }
                            ui.text(if files_hovering {
                                &qd_drop_active
                            } else {
                                &qd_drop_hint
                            })
                            .text_size(12)
                            .text_color(if files_hovering {
                                pal.primary
                            } else {
                                pal.on_surface_variant
                            });
                        });
                        let has_target = selected_device.is_some();
                        if primary_pill_button(
                            ui,
                            &qd_pick_files,
                            Some(BlinkIcon::File),
                            pal,
                            has_target,
                            false,
                        ) {
                            trigger_pick_files = true;
                        }
                        if has_target
                            && tonal_pill_button(
                                ui,
                                &qd_pick_folder,
                                Some(BlinkIcon::FolderOpen),
                                pal,
                                None,
                                false,
                            )
                        {
                            trigger_pick_folder = true;
                        }
                    });

                // Incoming Offer Banners
                for offer in &incoming_offers {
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
                            ui.column().w_fill().gap(3).children(|ui| {
                                ui.text(format!("{qd_incoming_title} · {from_text}"))
                                    .text_size(13)
                                    .font_semibold();
                                ui.text(format!("{}  ({})", summary, format_bytes(offer.total_bytes)))
                                    .text_size(12)
                                    .text_color(pal.on_surface_variant);
                            });
                            if primary_pill_button(ui, &qd_accept, None, pal, true, false) {
                                accept_session = Some(offer.session_id);
                            }
                            if tonal_pill_button(ui, &qd_decline, None, pal, None, false) {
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
                            .button(&qd_clear_history)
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
                                    ui.text(&qd_sessions_empty)
                                        .text_size(13)
                                        .text_color(pal.on_surface_variant);
                                });
                        } else {
                            ui.column().w_fill().gap(10).children(|ui| {
                                for sess in &sessions_snapshot {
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
                                                ui.column().w_fill().gap(2).children(|ui| {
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
                                                        .text_size(13)
                                                        .font_semibold();
                                                    ui.text(format!(
                                                        "{dir_text} {}  ·  {size_text}",
                                                        sess.peer_name
                                                    ))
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
                                                    if ui.button(&qd_cancel).ghost().clicked() {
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
                                                        .unwrap_or_else(|| save_dir.clone());
                                                    if tonal_pill_button(
                                                        ui,
                                                        &qd_open_folder,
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
            });

        // Apply deferred actions
        if let Some(pol) = new_policy {
            self.client.set_quick_drop_receive_policy(pol);
        }
        if trigger_pick_files {
            ui.show_file_dialog(
                QD_FILES_DIALOG_KEY,
                FileDialog::open_files().title(&qd_pick_files),
            );
        }
        if trigger_pick_folder {
            ui.show_file_dialog(
                QD_FOLDER_DIALOG_KEY,
                FileDialog::open_folder().title(&qd_pick_folder),
            );
        }
        if let Some(sid) = accept_session {
            match self.client.respond_quick_drop(sid, true, None) {
                Ok(_) => self.refresh_quick_drop(),
                Err(e) => self.toast_msg = Some(e.to_string()),
            }
        }
        if let Some(sid) = decline_session {
            match self.client.respond_quick_drop(sid, false, None) {
                Ok(_) => self.refresh_quick_drop(),
                Err(e) => self.toast_msg = Some(e.to_string()),
            }
        }
        if let Some(sid) = cancel_session {
            match self.client.cancel_quick_drop(sid) {
                Ok(()) => self.refresh_quick_drop(),
                Err(e) => self.toast_msg = Some(e.to_string()),
            }
        }
        if clear_history {
            self.client.clear_quick_drop_history();
            self.refresh_quick_drop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blink_core::QuickDropFileMeta;

    fn make_dev(id: u8, name: &str, trust: TrustLevel, online: bool) -> DeviceInfo {
        DeviceInfo {
            device_id: DeviceId::from_slice(&[id; 32]).unwrap(),
            nickname: name.into(),
            ed25519_pub: [id; 32],
            x25519_pub: [id; 32],
            os: PlatformOs::MacOs,
            trust_level: trust,
            is_self: false,
            last_ip: Some("192.168.1.10".into()),
            port: 4433,
            last_seen_at: 0,
            online,
        }
    }

    #[test]
    fn online_peers_pins_self_cluster_and_excludes_self_and_offline() {
        let self_id = DeviceId::from_slice(&[1; 32]).unwrap();
        let devs = vec![
            make_dev(1, "Me", TrustLevel::SelfCluster, true),
            make_dev(2, "Guest", TrustLevel::Unverified, true),
            make_dev(3, "OfflineSelf", TrustLevel::SelfCluster, false),
            make_dev(4, "Friend", TrustLevel::Verified, true),
            make_dev(5, "MyPhone", TrustLevel::SelfCluster, true),
        ];
        let sorted = sorted_online_quick_drop_peers(&devs, self_id);
        let names: Vec<&str> = sorted.iter().map(|d| d.nickname.as_str()).collect();
        assert_eq!(names, vec!["MyPhone", "Friend", "Guest"]);
    }

    #[test]
    fn summarize_files_formats_single_and_multi() {
        let make_file = |name: &str| QuickDropFileMeta {
            transfer_id: [0; 32],
            relative_path: name.into(),
            size_bytes: 128,
            mime_type: "text/plain".into(),
            total_chunks: 1,
            file_key: [0; 32],
            blake3_verified: true,
        };
        let mut sess = QuickDropSessionView {
            session_id: [0; 16],
            peer_id: DeviceId::from_slice(&[2; 32]).unwrap(),
            peer_name: "Phone".into(),
            peer_trust: TrustLevel::SelfCluster,
            direction: QuickDropDirection::Sending,
            status: QuickDropStatus::Transferring,
            files: vec![make_file("report.pdf")],
            total_bytes: 128,
            transferred_bytes: 0,
            completed_files: 0,
            save_dir: None,
            saved_paths: vec![],
            error: None,
            created_at_ms: 0,
            updated_at_ms: 0,
        };
        assert_eq!(summarize_files(&sess, "1 个文件"), "report.pdf");
        sess.files.push(make_file("photo.jpg"));
        assert_eq!(summarize_files(&sess, "2 个文件"), "report.pdf  ·  2 个文件");
    }
}
