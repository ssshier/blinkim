//! VIEW: 局域网快传 (Quick Drop — 2-Pane Floating Mist Glass)

use crate::icons::{self, BlinkIcon};
use crate::state::{BlinkApp, UiActions};
use crate::theme::{primary_pill_button, tonal_pill_button, DshPalette};
use blink_core::{
    DeviceId, DeviceInfo, QuickDropDirection, QuickDropReceivePolicy,
    QuickDropSessionView, QuickDropStatus, TrustLevel,
};
use cpui::{CursorIcon, FileDialogOutcome, Ui};
mod sessions;
pub(crate) use sessions::sorted_online_quick_drop_peers;
use sessions::{os_icon, QuickDropDeferred};

use std::path::PathBuf;

const QD_FILES_DIALOG_KEY: &str = "quick_drop_open_files";
const QD_FOLDER_DIALOG_KEY: &str = "quick_drop_open_folder";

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
                    self.toast_msg = Some(self.i18n.t("toast-file-dialog-unavailable"));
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
            .w(crate::theme::layout::PANEL_SIDEBAR_W)
            .h_fill()
            .p(16)
            .gap(14)
            .rounded(crate::theme::layout::PANEL_RADIUS)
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
                                            ui.column().w_fill().min_w(0).gap(2).children(|ui| {
                                                ui.text(&dev.nickname)
                                                    .truncate()
                                                    .text_size(13)
                                                    .font_semibold()
                                                    .text_color(fg);
                                                let meta = match dev.last_ip.as_deref() {
                                                    Some(ip) => format!("{badge} · {ip}"),
                                                    None => badge.to_string(),
                                                };
                                                ui.text(meta)
                                                    .truncate()
                                                    .text_size(11)
                                                    .text_color(sub_fg);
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
                            .truncate()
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
            .p(20)
            .gap(16)
            .rounded(crate::theme::layout::PANEL_RADIUS)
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
                                icons::show(ui, BlinkIcon::Zap, pal.primary);
                            });
                        ui.column().w_fill().min_w(0).gap(4).children(|ui| {
                            if let Some(ref target) = selected_device {
                                let label = format!("{} · {}", qd_dir_sending, target.nickname);
                                ui.text(&label)
                                    .truncate()
                                    .tooltip(&label)
                                    .text_size(15)
                                    .font_semibold();
                            } else {
                                ui.text(&qd_select_device_first)
                                    .truncate()
                                    .text_size(14)
                                    .text_color(pal.on_surface_variant);
                            }
                            ui.text(if files_hovering {
                                &qd_drop_active
                            } else {
                                &qd_drop_hint
                            })
                            .truncate()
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

                let sess_act = self.render_quick_drop_sessions(
                    ui,
                    pal,
                    &incoming_offers,
                    &sessions_snapshot,
                    &save_dir,
                    &qd_incoming_title,
                    &qd_accept,
                    &qd_decline,
                    &qd_cancel,
                    &qd_clear_history,
                    &qd_sessions_title,
                    &qd_sessions_empty,
                    &qd_open_folder,
                    &qd_dir_sending,
                    &qd_dir_receiving,
                    &qd_dir_sent,
                    &qd_dir_received,
                    act,
                );
                if sess_act.accept_session.is_some() {
                    accept_session = sess_act.accept_session;
                }
                if sess_act.decline_session.is_some() {
                    decline_session = sess_act.decline_session;
                }
                if sess_act.cancel_session.is_some() {
                    cancel_session = sess_act.cancel_session;
                }
                if sess_act.clear_history {
                    clear_history = true;
                }
            });

        self.apply_quick_drop_deferred(
            ui,
            QD_FILES_DIALOG_KEY,
            QD_FOLDER_DIALOG_KEY,
            &qd_pick_files,
            &qd_pick_folder,
            QuickDropDeferred {
                new_policy,
                trigger_pick_files,
                trigger_pick_folder,
                accept_session,
                decline_session,
                cancel_session,
                clear_history,
            },
        );
    }
}

#[cfg(test)]
mod tests;
