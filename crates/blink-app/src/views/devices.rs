//! VIEW 2: 局域网设备与配对 (2-Pane Floating Mist Glass)

use crate::icons::{self, BlinkIcon};
use crate::state::{os_icon, BlinkApp, UiActions};
use crate::theme::{primary_pill_button, status_badge, tonal_pill_button, DshPalette};
use blink_core::TrustLevel;
use cpui::Ui;

impl BlinkApp {
    pub(crate) fn render_devices_view(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        self_fp: &str,
        local_addr: std::net::SocketAddr,
        act: &mut UiActions,
    ) {
        let danger_fg = ui.theme().danger_foreground;
        let _ = danger_fg;
        let devices_title = self.i18n.t("devices-title");
        let devices_subtitle = self.i18n.t("devices-subtitle");
        let self_identity = self.i18n.t("self-identity");
        let manual_connect_label = self.i18n.t("manual-connect-label");
        let pair_qr_show = self.i18n.t("pair-qr-show");
        let pair_qr_manual_ph = self.i18n.t("pair-qr-manual-ph");
        let action_quic_connect = self.i18n.t("action-quic-connect");
        let protocol_version = self.i18n.t("protocol-version");
        let devices_main_title = self.i18n.t("devices-main-title");
        let devices_main_subtitle = self.i18n.t("devices-main-subtitle");
        let action_refresh = self.i18n.t("action-refresh");
        let spake_waiting = self.i18n.t("spake-waiting");
        let spake_pin_placeholder = self.i18n.t("spake-pin-placeholder");
        let action_trust_peer = self.i18n.t("action-trust-peer");
        let action_join_self = self.i18n.t("action-join-self");
        let spake_pin_label = self.i18n.t("spake-pin-label");
        let devices_empty_title = self.i18n.t("devices-empty-title");
        let devices_empty_desc = self.i18n.t("devices-empty-desc");
        let trust_verified = self.i18n.t("trust-verified");
        let trust_self = self.i18n.t("trust-self");
        let trust_unverified = self.i18n.t("trust-unverified");
        let action_start_pair = self.i18n.t("action-start-pair");
        let action_upgrade_self = self.i18n.t("action-upgrade-self");
        let action_accept_upgrade = self.i18n.t("action-accept-upgrade");
        let action_decline_upgrade = self.i18n.t("action-decline-upgrade");
        let self_upgrade_incoming_title = self.i18n.t("self-upgrade-incoming-title");
        let self_upgrade_incoming_desc = self.i18n.t("self-upgrade-incoming-desc");
        let self_upgrade_outgoing_title = self.i18n.t("self-upgrade-outgoing-title");
        let self_upgrade_outgoing_desc = self.i18n.t("self-upgrade-outgoing-desc");
        let self_upgrade_badge_wait = self.i18n.t("self-upgrade-badge-wait");
        let action_open_chat = self.i18n.t("action-open-chat");
        let action_delete_device = self.i18n.t("action-delete-device");
        let action_cancel = self.i18n.t("action-cancel");
        let status_offline = self.i18n.t("status-offline");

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
                ui.text(&devices_title).text_size(18).font_semibold();
                ui.text(&devices_subtitle)
                    .text_size(12)
                    .text_color(pal.on_surface_variant);

                ui.column()
                    .w_fill()
                    .p(12)
                    .gap(4)
                    .rounded(16)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.text(&self_identity)
                            .text_size(11)
                            .text_color(pal.on_surface_variant);
                        ui.text(self.client.device_name())
                            .truncate()
                            .font_semibold();
                        ui.text(format!("{self_fp} · :{}", local_addr.port()))
                            .mono()
                            .text_size(12)
                            .text_color(pal.on_surface_variant);
                    });

                if primary_pill_button(
                    ui,
                    &pair_qr_show,
                    Some(BlinkIcon::ScanQrCode),
                    pal,
                    true,
                    true,
                ) {
                    act.open_pairing_qr = true;
                }

                ui.column().w_fill().gap(8).children(|ui| {
                    ui.text(&manual_connect_label)
                        .text_size(12)
                        .font_semibold();
                    ui.text_input(&mut self.manual_peer_addr)
                        .placeholder(&pair_qr_manual_ph)
                        .w_fill();
                    if tonal_pill_button(
                        ui,
                        &action_quic_connect,
                        None,
                        pal,
                        Some(pal.primary),
                        true,
                    ) {
                        act.connect_manual = true;
                    }
                });

                ui.spacer();
                ui.row()
                    .w_fill()
                    .p(10)
                    .rounded(12)
                    .bg(pal.surface_container)
                    .items_center()
                    .children(|ui| {
                        ui.text(&protocol_version)
                            .text_size(11)
                            .text_color(pal.on_surface_variant);
                        ui.spacer();
                        ui.text("_blinkim._udp v0.2")
                            .mono()
                            .text_size(11)
                            .text_color(pal.primary);
                    });
            });

        ui.scroll().fill().p(16).gap(16).children(|ui| {
            ui.row().w_fill().items_center().children(|ui| {
                ui.column().gap(2).children(|ui| {
                    ui.text(&devices_main_title).text_size(20).font_semibold();
                    ui.text(&devices_main_subtitle)
                        .text_size(13)
                        .text_color(pal.on_surface_variant);
                });
                ui.spacer();
                if tonal_pill_button(
                    ui,
                    &action_refresh,
                    Some(BlinkIcon::RefreshCw),
                    pal,
                    None,
                    false,
                ) {
                    self.refresh();
                }
            });

            if let Some(target) = self.pairing_target {
                ui.row()
                    .w_fill()
                    .p(16)
                    .gap(16)
                    .items_center()
                    .rounded(18)
                    .bg_gradient(pal.glass_gradient())
                    .border(1, pal.primary)
                    .shadow(18, 4, pal.glass_shadow)
                    .children(|ui| {
                        ui.column().fill().gap(6).children(|ui| {
                            ui.row().gap(8).items_center().children(|ui| {
                                icons::show(ui, BlinkIcon::Shield, pal.warning);
                                ui.text(&spake_waiting).font_semibold();
                                ui.text(target.short_fingerprint())
                                    .mono()
                                    .text_size(12)
                                    .text_color(pal.on_surface_variant);
                            });
                            ui.text_input(&mut self.pairing_pin_input)
                                .placeholder(&spake_pin_placeholder)
                                .w_fill();
                            ui.row().gap(8).children(|ui| {
                                if primary_pill_button(
                                    ui,
                                    &action_trust_peer,
                                    None,
                                    pal,
                                    true,
                                    false,
                                ) {
                                    act.confirm_pair = Some((target, false));
                                }
                                if tonal_pill_button(
                                    ui,
                                    &action_join_self,
                                    None,
                                    pal,
                                    Some(pal.primary),
                                    false,
                                ) {
                                    act.confirm_pair = Some((target, true));
                                }
                                if tonal_pill_button(ui, &action_cancel, None, pal, None, false) {
                                    act.cancel_pair = true;
                                }
                            });
                        });

                        ui.column()
                            .p(14)
                            .gap(4)
                            .items_center()
                            .rounded(16)
                            .bg(pal.surface_container)
                            .border(1, pal.outline_variant)
                            .children(|ui| {
                                ui.text(&spake_pin_label)
                                    .text_size(11)
                                    .text_color(pal.on_surface_variant);
                                ui.text(&self.pairing_pin_display)
                                    .mono()
                                    .text_size(24)
                                    .font_semibold();
                            });
                    });
            }

            if let Some(target) = self.outgoing_self_upgrade {
                let peer_label = self
                    .discovered_devices
                    .iter()
                    .find(|d| d.device_id == target)
                    .map(|d| d.nickname.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| target.short_fingerprint());
                ui.row()
                    .w_fill()
                    .p(16)
                    .gap(16)
                    .items_center()
                    .rounded(18)
                    .bg_gradient(pal.glass_gradient())
                    .border(1, pal.tint_border(pal.is_dark()))
                    .shadow(18, 4, pal.glass_shadow)
                    .children(|ui| {
                        ui.column().fill().gap(4).children(|ui| {
                            ui.row().gap(8).items_center().children(|ui| {
                                icons::show(ui, BlinkIcon::ShieldCheck, pal.primary);
                                ui.text(&self_upgrade_outgoing_title).font_semibold();
                                ui.text(&peer_label)
                                    .text_size(12)
                                    .font_semibold()
                                    .text_color(pal.on_surface);
                                ui.text(target.short_fingerprint())
                                    .mono()
                                    .text_size(12)
                                    .text_color(pal.on_surface_variant);
                            });
                            ui.text(&self_upgrade_outgoing_desc)
                                .text_size(12)
                                .text_color(pal.on_surface_variant);
                        });
                        if ui.button(&action_cancel).ghost().clicked() {
                            act.cancel_self_upgrade = Some(target);
                        }
                    });
            }

            if let Some(target) = self.incoming_self_upgrade {
                let peer_label = self
                    .discovered_devices
                    .iter()
                    .find(|d| d.device_id == target)
                    .map(|d| d.nickname.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| target.short_fingerprint());
                ui.row()
                    .w_fill()
                    .p(16)
                    .gap(16)
                    .items_center()
                    .rounded(18)
                    .bg_gradient(pal.glass_gradient())
                    .border(1, pal.tint_border(pal.is_dark()))
                    .shadow(18, 4, pal.glass_shadow)
                    .children(|ui| {
                        ui.column().fill().gap(4).children(|ui| {
                            ui.row().gap(8).items_center().children(|ui| {
                                icons::show(ui, BlinkIcon::ShieldCheck, pal.primary);
                                ui.text(&self_upgrade_incoming_title).font_semibold();
                                ui.text(&peer_label)
                                    .text_size(12)
                                    .font_semibold()
                                    .text_color(pal.on_surface);
                                ui.text(target.short_fingerprint())
                                    .mono()
                                    .text_size(12)
                                    .text_color(pal.on_surface_variant);
                            });
                            ui.text(&self_upgrade_incoming_desc)
                                .text_size(12)
                                .text_color(pal.on_surface_variant);
                        });
                        ui.row().gap(8).children(|ui| {
                            if tonal_pill_button(
                                ui,
                                &action_decline_upgrade,
                                None,
                                pal,
                                None,
                                false,
                            ) {
                                act.respond_self_upgrade = Some((target, false));
                            }
                            if primary_pill_button(
                                ui,
                                &action_accept_upgrade,
                                None,
                                pal,
                                true,
                                false,
                            ) {
                                act.respond_self_upgrade = Some((target, true));
                            }
                        });
                    });
            }

            if self.discovered_devices.is_empty() {
                ui.column()
                    .w_fill()
                    .p(32)
                    .gap(8)
                    .items_center()
                    .rounded(18)
                    .bg_gradient(pal.glass_gradient())
                    .border(1, pal.glass_border)
                    .shadow(16, 4, pal.glass_shadow)
                    .children(|ui| {
                        icons::show(ui, BlinkIcon::Wifi, pal.on_surface_variant);
                        ui.text(&devices_empty_title).font_semibold();
                        ui.text(&devices_empty_desc)
                            .text_size(12)
                            .text_color(pal.on_surface_variant);
                    });
            } else {
                for dev in &self.discovered_devices {
                    ui.row()
                        .w_fill()
                        .p(16)
                        .gap(14)
                        .items_center()
                        .rounded(18)
                        .bg_gradient(pal.glass_gradient())
                        .border(1, pal.glass_border)
                        .shadow(16, 4, pal.glass_shadow)
                        .children(|ui| {
                            ui.column()
                                .w(44)
                                .h(44)
                                .rounded(12)
                                .bg(pal.surface_container)
                                .items_center()
                                .justify_center()
                                .children(|ui| {
                                    icons::show(ui, os_icon(dev.os), pal.on_surface);
                                });
                            ui.column().fill().gap(4).children(|ui| {
                                ui.row().gap(8).items_center().children(|ui| {
                                    ui.text(&dev.nickname).text_size(15).font_semibold();
                                    ui.text(dev.device_id.short_fingerprint())
                                        .mono()
                                        .text_size(12)
                                        .text_color(pal.on_surface_variant);
                                    let dark = pal.is_dark();
                                    match dev.trust_level {
                                        TrustLevel::Verified => {
                                            status_badge(
                                                ui,
                                                &trust_verified,
                                                pal.success,
                                                pal.badge_bg(pal.success, dark),
                                            );
                                        }
                                        TrustLevel::SelfCluster => {
                                            status_badge(
                                                ui,
                                                &trust_self,
                                                pal.success,
                                                pal.badge_bg(pal.success, dark),
                                            );
                                        }
                                        TrustLevel::Unverified => {
                                            status_badge(
                                                ui,
                                                &trust_unverified,
                                                pal.warning,
                                                pal.badge_bg(pal.warning, dark),
                                            );
                                        }
                                    }
                                });
                                let os_label = match dev.os.as_str() {
                                    "android" => "Android",
                                    "ios" => "iOS",
                                    "mac" | "macos" => "macOS",
                                    "win" | "windows" => "Windows",
                                    "linux" => "Linux",
                                    other => other,
                                };
                                let addr_line = if dev.online {
                                    format!(
                                        "{os_label} · {}:{}",
                                        dev.last_ip.as_deref().unwrap_or("LAN"),
                                        dev.port
                                    )
                                } else {
                                    format!(
                                        "{os_label} · {}:{} · {status_offline}",
                                        dev.last_ip.as_deref().unwrap_or("LAN"),
                                        dev.port
                                    )
                                };
                                ui.text(addr_line)
                                    .mono()
                                    .text_size(12)
                                    .text_color(pal.on_surface_variant);
                            });

                            match dev.trust_level {
                                TrustLevel::Unverified => {
                                    if tonal_pill_button(
                                        ui,
                                        &action_start_pair,
                                        Some(BlinkIcon::KeyRound),
                                        pal,
                                        Some(pal.primary),
                                        false,
                                    ) {
                                        act.start_pair_peer = Some(dev.device_id);
                                    }
                                }
                                TrustLevel::Verified => {
                                    let is_outgoing =
                                        self.outgoing_self_upgrade == Some(dev.device_id);
                                    let is_incoming =
                                        self.incoming_self_upgrade == Some(dev.device_id);
                                    let label = if is_outgoing {
                                        &self_upgrade_badge_wait
                                    } else {
                                        &action_upgrade_self
                                    };
                                    let can_upgrade =
                                        dev.online && !is_outgoing && !is_incoming;
                                    if can_upgrade
                                        && tonal_pill_button(
                                            ui,
                                            label,
                                            None,
                                            pal,
                                            Some(pal.primary),
                                            false,
                                        )
                                    {
                                        act.request_self_upgrade = Some(dev.device_id);
                                    }
                                }
                                TrustLevel::SelfCluster => {}
                            }
                            if primary_pill_button(
                                ui,
                                &action_open_chat,
                                None,
                                pal,
                                true,
                                false,
                            ) {
                                act.open_peer_chat = Some(dev.device_id);
                            }
                            if ui
                                .button("")
                                .icon(&icons::bmp(BlinkIcon::Trash2, pal.error))
                                .icon_only()
                                .ghost()
                                .tooltip(&action_delete_device)
                                .clicked()
                            {
                                act.remove_device = Some(dev.device_id);
                            }
                        });
                }
            }
        });
    }
}
