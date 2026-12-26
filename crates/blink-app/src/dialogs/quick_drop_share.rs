//! Mist Glass modal dialog for OS right-click / Quick Action Quick Drop sharing.

use crate::icons::{self, BlinkIcon};
use crate::state::{os_icon, BlinkApp, NavView};
use crate::theme::{primary_pill_button, tonal_pill_button, DshPalette};
use crate::views::quick_drop::sorted_online_quick_drop_peers;
use blink_core::{DeviceId, DeviceInfo, TrustLevel};
use cpui::{CursorIcon, Ui};

pub(crate) const QUICK_DROP_SHARE_DIALOG_KEY: &str = "quick_drop_share_dialog";

impl BlinkApp {
    pub(super) fn render_quick_drop_share_dialog(&mut self, ui: &mut Ui<'_>, pal: DshPalette) {
        if self.os_share_dialog_requested {
            self.os_share_dialog_requested = false;
            if !self.pending_os_share_paths.is_empty() {
                ui.open_dialog(QUICK_DROP_SHARE_DIALOG_KEY);
            }
        }

        let self_id = self.client.self_device_id();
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

        let title = self.i18n.t("share-dialog-title");
        let count_str = self.pending_os_share_paths.len().to_string();
        let files_header = self
            .i18n
            .t_vars("share-dialog-files-count", &[("count", &count_str)]);
        let select_peer_label = self.i18n.t("share-dialog-select-peer");
        let no_peers_title = self.i18n.t("qd-no-online-devices");
        let no_peers_desc = self.i18n.t("qd-no-online-desc");
        let send_label = self.i18n.t("share-dialog-send");
        let cancel_label = self.i18n.t("action-cancel");
        let self_badge = self.i18n.t("qd-self-badge");
        let verified_badge = self.i18n.t("qd-verified-badge");
        let unverified_badge = self.i18n.t("qd-unverified-badge");
        let paths_snapshot = self.pending_os_share_paths.clone();
        let mut selected_target: Option<DeviceId> = self.quick_drop_target;
        let mut do_send = false;
        let mut do_cancel = false;

        ui.dialog(QUICK_DROP_SHARE_DIALOG_KEY)
            .title(&title)
            .children(|ui| {
                let dark = pal.is_dark();
                ui.column().w_fill().gap(14).children(|ui| {
                    // Selected files summary
                    ui.column()
                        .w_fill()
                        .p(12)
                        .gap(8)
                        .rounded(14)
                        .bg(pal.surface_low)
                        .border(0.5, pal.outline_variant)
                        .children(|ui| {
                            ui.row().w_fill().items_center().gap(8).children(|ui| {
                                icons::show(ui, BlinkIcon::Zap, pal.primary);
                                ui.text(&files_header)
                                    .text_size(12.5)
                                    .font_semibold()
                                    .text_color(pal.on_surface);
                            });
                            for path in paths_snapshot.iter().take(4) {
                                let name = path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| path.to_string_lossy().into_owned());
                                let full_tip = path.to_string_lossy().into_owned();
                                let icon = if path.is_dir() {
                                    BlinkIcon::Folder
                                } else {
                                    BlinkIcon::File
                                };
                                ui.row().w_fill().min_w(0).items_center().gap(8).children(|ui| {
                                    icons::show(ui, icon, pal.on_surface_variant);
                                    ui.column().fill().min_w(0).children(|ui| {
                                        ui.text(&name)
                                            .w_fill()
                                            .truncate()
                                            .tooltip(&full_tip)
                                            .text_size(12)
                                            .text_color(pal.on_surface);
                                    });
                                });
                            }
                            if paths_snapshot.len() > 4 {
                                let more = (paths_snapshot.len() - 4).to_string();
                                ui.text(
                                    self.i18n
                                        .t_vars("share-dialog-more-files", &[("count", &more)]),
                                )
                                .text_size(11.5)
                                .text_color(pal.on_surface_variant);
                            }
                        });

                    // Peer selector
                    ui.text(&select_peer_label)
                        .text_size(12)
                        .font_semibold()
                        .text_color(pal.on_surface_variant);

                    if online_peers.is_empty() {
                        ui.column()
                            .w_fill()
                            .p(14)
                            .gap(6)
                            .rounded(14)
                            .bg(pal.surface_low)
                            .border(0.5, pal.outline_variant)
                            .children(|ui| {
                                ui.text(&no_peers_title)
                                    .text_size(13)
                                    .font_semibold()
                                    .text_color(pal.on_surface);
                                ui.text(&no_peers_desc)
                                    .text_size(11.5)
                                    .line_height(18.0)
                                    .text_color(pal.on_surface_variant);
                            });
                    } else {
                        ui.column().w_fill().gap(8).children(|ui| {
                            for dev in &online_peers {
                                let active = selected_target == Some(dev.device_id);
                                let bg = if active {
                                    pal.tint_soft(dark)
                                } else {
                                    pal.surface_low
                                };
                                let fg = if active { pal.primary } else { pal.on_surface };
                                let badge = match dev.trust_level {
                                    TrustLevel::SelfCluster => self_badge.as_str(),
                                    TrustLevel::Verified => verified_badge.as_str(),
                                    TrustLevel::Unverified => unverified_badge.as_str(),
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
                                        if active { 1.0 } else { 0.5 },
                                        if active {
                                            pal.tint_border(dark)
                                        } else {
                                            pal.outline_variant
                                        },
                                    )
                                    .children_with_response(|ui| {
                                        icons::show(
                                            ui,
                                            os_icon(dev.os),
                                            if active {
                                                pal.primary
                                            } else {
                                                pal.on_surface_variant
                                            },
                                        );
                                        ui.column().fill().min_w(0).gap(2).children(|ui| {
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
                                                .text_color(pal.on_surface_variant);
                                        });
                                        if active {
                                            icons::show(ui, BlinkIcon::Check, pal.primary);
                                        }
                                    });
                                if resp.hovered() {
                                    ui.set_cursor(CursorIcon::Pointer);
                                }
                                if resp.clicked() {
                                    selected_target = Some(dev.device_id);
                                }
                            }
                        });
                    }

                    // Action buttons
                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                        ui.spacer();
                        if tonal_pill_button(ui, &cancel_label, None, pal, None, false) {
                            do_cancel = true;
                        }
                        let can_send = selected_target.is_some() && !paths_snapshot.is_empty();
                        if primary_pill_button(
                            ui,
                            &send_label,
                            Some(BlinkIcon::Zap),
                            pal,
                            can_send,
                            false,
                        ) {
                            do_send = true;
                        }
                    });
                });
            });

        self.quick_drop_target = selected_target;

        if ui.dialog_dismissed(QUICK_DROP_SHARE_DIALOG_KEY) || do_cancel {
            self.pending_os_share_paths.clear();
            ui.close_dialog(QUICK_DROP_SHARE_DIALOG_KEY);
        }
        if do_send {
            if let Some(target) = self.quick_drop_target {
                let paths = std::mem::take(&mut self.pending_os_share_paths);
                if !paths.is_empty() {
                    self.spawn_send_quick_drop(target, paths);
                    self.nav = NavView::QuickDrop;
                }
            }
            ui.close_dialog(QUICK_DROP_SHARE_DIALOG_KEY);
        }
    }
}
