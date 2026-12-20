//! ZONE 3 Header: Active conversation bar, trust/epoch badge, drop & toast banners.

use crate::icons::{self, BlinkIcon};
use crate::state::{short_initial, BlinkApp, UiActions};
use crate::theme::DshPalette;
use blink_core::{ConversationType, DeviceId, TrustLevel};
use cpui::Ui;

impl BlinkApp {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_chat_header(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        self_id: DeviceId,
        self_fp: &str,
        files_hovering: bool,
        act: &mut UiActions,
    ) {
        let badge_self = self.i18n.t("badge-self-cluster");
        let peer_verified = self.discovered_devices.iter().any(|device| {
            device.device_id != self_id
                && self.active_members.contains(&device.device_id)
                && matches!(
                    device.trust_level,
                    TrustLevel::Verified | TrustLevel::SelfCluster
                )
        });
        let badge_group = self.i18n.t("badge-group-epoch");
        let trust_verified_txt = self.i18n.t("trust-verified");
        let trust_unverified_txt = self.i18n.t("trust-unverified");
        let lan_online_suffix = self.i18n.t("lan-online-suffix");
        let action_invite_members = self.i18n.t("action-invite-members");
        let search_chat_tip = self.i18n.t("search-chat-tip");
        let drawer_hide_tip = self.i18n.t("drawer-hide-tip");
        let drawer_show_tip = self.i18n.t("drawer-show-tip");
        let drop_banner = self.i18n.t("drop-banner");
        let status_typing = self.i18n.t("status-typing");

        let active_summary = self
            .conversations
            .iter()
            .find(|c| Some(c.conv_id) == self.active_conv)
            .cloned();
        let header_title_owned = match active_summary.as_ref() {
            Some(c) if c.conv_type == ConversationType::SelfCluster => badge_self.clone(),
            Some(c) => c.title.clone(),
            None => "BlinkIM".to_string(),
        };
        let header_title = header_title_owned.as_str();
        let e2ee_badge = match active_summary.as_ref().map(|c| c.conv_type) {
            Some(ConversationType::Group) => format!(
                "{badge_group} · {}",
                self.active_members.len().max(1)
            ),
            Some(ConversationType::SelfCluster) => badge_self.clone(),
            Some(ConversationType::Chat) if peer_verified => trust_verified_txt.clone(),
            _ => trust_unverified_txt.clone(),
        };
        let is_typing_now = active_summary
            .as_ref()
            .is_some_and(|c| self.is_conv_typing(c.conv_id));
        let header_sub = if is_typing_now {
            status_typing.clone()
        } else {
            match active_summary.as_ref().map(|c| c.conv_type) {
                Some(ConversationType::Chat) => {
                    let peer_dev = self
                        .discovered_devices
                        .iter()
                        .find(|d| d.device_id != self_id && self.active_members.contains(&d.device_id));
                    if let Some(d) = peer_dev {
                        let peer_fp = d.device_id.short_fingerprint();
                        if d.online {
                            if let Some(ip) = d.last_ip.as_deref() {
                                format!("{peer_fp} · {ip}:{}", d.port)
                            } else {
                                format!("{peer_fp} · {}", self.i18n.t("totp-online"))
                            }
                        } else {
                            format!("{peer_fp} · {}", self.i18n.t("status-offline"))
                        }
                    } else {
                        self.i18n.t("e2ee-session")
                    }
                }
                Some(ConversationType::SelfCluster) => {
                    let synced = self
                        .discovered_devices
                        .iter()
                        .filter(|d| !d.is_self && d.trust_level == TrustLevel::SelfCluster)
                        .count();
                    format!("{} · {synced} {lan_online_suffix}", self_fp)
                }
                Some(ConversationType::Group) => {
                    format!(
                        "{} · Epoch {}",
                        self.i18n.t("e2ee-session"),
                        active_summary.as_ref().map(|c| c.current_epoch).unwrap_or(1)
                    )
                }
                None => self.i18n.t("e2ee-session"),
            }
        };

        ui.row()
            .w_fill()
            .px(16)
            .py(12)
            .gap(12)
            .items_center()
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.column()
                    .w(38)
                    .h(38)
                    .rounded_full()
                    .bg(pal.primary)
                    .items_center()
                    .justify_center()
                    .children(|ui| {
                        ui.text(short_initial(header_title))
                            .text_color(pal.on_primary)
                            .font_semibold();
                    });

                ui.column().w_fill().min_w(0).gap(2).children(|ui| {
                    ui.row().gap(8).items_center().children(|ui| {
                        ui.text(header_title)
                            .truncate()
                            .text_size(16)
                            .font_semibold()
                            .text_color(pal.on_surface);
                        ui.row()
                            .px(8)
                            .py(2)
                            .gap(4)
                            .items_center()
                            .rounded_full()
                            .bg(pal.surface_container)
                            .border(1, pal.outline_variant)
                            .children(|ui| {
                                icons::show(ui, BlinkIcon::Lock, pal.success);
                                ui.text(&e2ee_badge)
                                    .text_size(11)
                                    .text_color(pal.on_surface);
                            });
                    });
                    ui.text(header_sub)
                        .truncate()
                        .text_size(11)
                        .tabular_nums(true)
                        .text_color(pal.primary);
                });

                if active_summary.as_ref().map(|c| c.conv_type) == Some(ConversationType::Group)
                {
                    if ui
                        .button("")
                        .icon(&icons::bmp(BlinkIcon::UserPlus, pal.on_surface))
                        .icon_only()
                        .ghost()
                        .tooltip(&action_invite_members)
                        .clicked()
                    {
                        act.open_invite_dialog = true;
                    }
                }

                if ui
                    .button("")
                    .icon(&icons::bmp(BlinkIcon::Search, pal.on_surface))
                    .icon_only()
                    .ghost()
                    .tooltip(&search_chat_tip)
                    .clicked()
                {
                    act.open_cmd_palette = true;
                }

                let drawer_btn = if self.drawer_open {
                    ui.button("")
                        .icon(&icons::bmp(BlinkIcon::PanelRight, pal.on_primary))
                        .icon_only()
                        .primary()
                        .tooltip(&drawer_hide_tip)
                } else {
                    ui.button("")
                        .icon(&icons::bmp(BlinkIcon::PanelRight, pal.on_surface))
                        .icon_only()
                        .ghost()
                        .tooltip(&drawer_show_tip)
                };
                if drawer_btn.clicked() {
                    self.drawer_open = !self.drawer_open;
                }
            });

        if files_hovering {
            ui.row()
                .w_fill()
                .px(14)
                .py(8)
                .gap(8)
                .items_center()
                .rounded(14)
                .bg(pal.primary)
                .children(|ui| {
                    icons::show(ui, BlinkIcon::Paperclip, pal.on_primary);
                    ui.text(&drop_banner).text_color(pal.on_primary);
                });
        } else if let Some((msg, _)) = &self.active_toast {
            ui.row()
                .w_fill()
                .px(14)
                .py(6)
                .gap(8)
                .items_center()
                .rounded(14)
                .bg(pal.surface_high)
                .border(1, pal.glass_border)
                .children(|ui| {
                    ui.text(msg)
                        .truncate()
                        .text_size(12)
                        .text_color(pal.on_surface);
                    ui.spacer();
                    if ui.button("×").small().ghost().clicked() {
                        act.clear_toast = true;
                    }
                });
        }

    }
}
