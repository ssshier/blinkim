//! ZONE 2: 284px Floating Glass Conversation & LAN Discovery Sidebar.

use crate::icons::{self, BlinkIcon};
use crate::state::{format_hlc_time, os_icon, short_initial, BlinkApp, UiActions};
use crate::theme::DshPalette;
use blink_core::{ConversationType, DeviceId, TrustLevel};
use cpui::{CursorIcon, Ui};

impl BlinkApp {
    pub(super) fn render_chat_sidebar(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        _self_id: DeviceId,
        act: &mut UiActions,
    ) {
        let search_placeholder = self
            .i18n
            .t_vars("search-placeholder", &[("shortcut", crate::CMD_PALETTE_SHORTCUT)]);
        let new_chat_tip = self.i18n.t("new-chat-tip");
        let e2ee_session = self.i18n.t("e2ee-session");
        let lan_discovered = self.i18n.t("lan-discovered");
        let badge_self_pane = self.i18n.t("badge-self-cluster");
        let lan_online_suffix = self.i18n.t("lan-online-suffix");
        let lan_listening = self.i18n.t("lan-listening");
        let action_connect = self.i18n.t("action-connect");
        let action_direct_connect = self.i18n.t("action-direct-connect");
        let trust_unverified_txt = self.i18n.t("trust-unverified");
        let action_delete_conv = self.i18n.t("action-delete-conv");
        let action_delete_group = self.i18n.t("action-delete-group");
        let action_invite_members = self.i18n.t("action-invite-members");
        let action_pin_conv = self.i18n.t("action-pin-conv");
        let action_unpin_conv = self.i18n.t("action-unpin-conv");
        let draft_prefix = self.i18n.t("draft-prefix");

        // ================================================================
        // ZONE 2: 284px Floating Glass Conversation & LAN Discovery Sidebar
        // ================================================================
        ui.column()
            .w(crate::theme::layout::PANEL_SIDEBAR_W)
            .h_fill()
            .rounded(crate::theme::layout::PANEL_RADIUS)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.row()
                    .w_fill()
                    .p(12)
                    .gap(8)
                    .items_center()
                    .children(|ui| {
                        ui.text_input(&mut self.search_query)
                            .icon(&icons::bmp(BlinkIcon::Search, pal.on_surface_variant))
                            .placeholder(&search_placeholder)
                            .w_fill()
                            .clearable();
                        if ui
                            .button("")
                            .icon(&icons::bmp(BlinkIcon::Plus, pal.on_surface))
                            .icon_only()
                            .ghost()
                            .tooltip(&new_chat_tip)
                            .clicked()
                        {
                            act.open_new_dialog = true;
                        }
                    });

                let convs = self.filtered_conversations();
                ui.scroll().fill().px(10).pb(10).gap(4).children(|ui| {
                    for c in &convs {
                        let dark = pal.is_dark();
                        let selected = self.active_conv == Some(c.conv_id);
                        let row_bg = if selected {
                            pal.tint_soft(dark)
                        } else {
                            pal.control_track(dark).alpha(0.0)
                        };
                        let row_hover_bg = if selected {
                            pal.tint_soft(dark)
                        } else {
                            pal.control_track(dark)
                        };
                        let border_col = if selected {
                            pal.primary.alpha(0.32)
                        } else {
                            pal.outline_variant.alpha(0.0)
                        };
                        let title_fg = if selected {
                            pal.user_bubble_fg
                        } else {
                            pal.on_surface
                        };

                        let (_, row_resp) = ui
                            .row()
                            .w_fill()
                            .p(10)
                            .gap(10)
                            .items_center()
                            .rounded(14)
                            .bg(row_bg)
                            .border(1, border_col)
                            .hover(|s| s.bg(row_hover_bg))
                            .children_with_response(|ui| {
                                let av_bg = if selected {
                                    pal.primary
                                } else {
                                    pal.surface_highest
                                };
                                let av_fg = if selected {
                                    pal.on_primary
                                } else {
                                    pal.on_surface
                                };
                                let display_title = if c.conv_type == ConversationType::SelfCluster {
                                    badge_self_pane.clone()
                                } else {
                                    c.title.clone()
                                };
                                ui.column()
                                    .w(38)
                                    .h(38)
                                    .rounded_full()
                                    .bg(av_bg)
                                    .items_center()
                                    .justify_center()
                                    .children(|ui| {
                                        if c.conv_type == ConversationType::SelfCluster {
                                            icons::show(ui, BlinkIcon::Bookmark, av_fg);
                                        } else {
                                            ui.text(short_initial(&display_title))
                                                .text_color(av_fg)
                                                .font_semibold();
                                        }
                                    });

                                ui.column().w_fill().min_w(0).gap(2).children(|ui| {
                                    ui.row().w_fill().items_center().gap(4).children(|ui| {
                                        ui.text(&display_title)
                                            .truncate()
                                            .text_size(crate::theme::typo::BODY)
                                            .font_medium()
                                            .text_color(title_fg);
                                        if c.conv_type == ConversationType::Chat {
                                            icons::show(ui, BlinkIcon::ShieldCheck, pal.success);
                                        }
                                        ui.spacer();
                                        if c.last_msg_hlc.wall_ms() > 0 {
                                            ui.text(format_hlc_time(c.last_msg_hlc.wall_ms()))
                                                .text_size(11)
                                                .tabular_nums(true)
                                                .text_color(pal.on_surface_variant);
                                        }
                                    });

                                    ui.row().w_fill().items_center().gap(4).children(|ui| {
                                        let draft_opt = if !selected {
                                            self.drafts.get(&c.conv_id).map(|s| s.trim())
                                        } else {
                                            None
                                        };
                                        if let Some(draft) = draft_opt.filter(|s| !s.is_empty()) {
                                            let one_line = draft.replace(['\n', '\r'], " ");
                                            ui.text(format!("{draft_prefix} {one_line}"))
                                                .truncate()
                                                .text_size(12)
                                                .text_color(pal.error);
                                        } else {
                                            let preview =
                                                c.last_preview.as_deref().unwrap_or(&e2ee_session);
                                            ui.text(preview)
                                                .truncate()
                                                .text_size(12)
                                                .text_color(pal.on_surface_variant);
                                        }
                                        ui.spacer();
                                        if c.pinned {
                                            icons::show(ui, BlinkIcon::Pin, pal.on_surface_variant);
                                        }
                                        if c.unread_count > 0 {
                                            ui.badge(c.unread_count);
                                        }
                                    });
                                });
                            });

                        if row_resp.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if row_resp.clicked() {
                            act.select_conv = Some(c.conv_id);
                        }
                        if c.conv_type != ConversationType::SelfCluster {
                            let del_label = if c.conv_type == ConversationType::Group {
                                &action_delete_group
                            } else {
                                &action_delete_conv
                            };
                            let pin_label = if c.pinned {
                                &action_unpin_conv
                            } else {
                                &action_pin_conv
                            };
                            ui.context_menu(&row_resp).children(|ui| {
                                if ui
                                    .menu_item(pin_label)
                                    .icon(&icons::bmp(BlinkIcon::Pin, pal.on_surface))
                                    .clicked()
                                {
                                    act.toggle_pin_conv = Some((c.conv_id, !c.pinned));
                                }
                                if c.conv_type == ConversationType::Group
                                    && ui
                                        .menu_item(&action_invite_members)
                                        .icon(&icons::bmp(BlinkIcon::UserPlus, pal.on_surface))
                                        .clicked()
                                {
                                    act.select_conv = Some(c.conv_id);
                                    act.open_invite_dialog = true;
                                }
                                if ui
                                    .menu_item(del_label)
                                    .icon(&icons::bmp(BlinkIcon::Trash2, pal.error))
                                    .danger()
                                    .clicked()
                                {
                                    act.delete_conv = Some(c.conv_id);
                                }
                            });
                        }
                    }
                });

                ui.column()
                    .w_fill()
                    .mx(10)
                    .mb(10)
                    .p(10)
                    .gap(8)
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.glass_border)
                    .children(|ui| {
                        ui.row().w_fill().items_center().children(|ui| {
                            ui.text(&lan_discovered)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                            ui.spacer();
                            ui.text(format!(
                                "● {} {lan_online_suffix}",
                                self.discovered_devices.iter().filter(|d| d.online).count()
                            ))
                            .text_size(11)
                            .tabular_nums(true)
                            .text_color(pal.success);
                        });

                        let online_devs: Vec<_> = self
                            .discovered_devices
                            .iter()
                            .filter(|d| d.online)
                            .collect();
                        let new_unverified = online_devs
                            .iter()
                            .copied()
                            .find(|d| d.trust_level == TrustLevel::Unverified);
                        if let Some(dev) = new_unverified {
                            ui.row()
                                .w_fill()
                                .p(8)
                                .gap(8)
                                .items_center()
                                .rounded(12)
                                .bg(pal.surface)
                                .border(1, pal.outline_variant)
                                .children(|ui| {
                                    icons::show(ui, os_icon(dev.os), pal.on_surface_variant);
                                    ui.column().w_fill().min_w(0).gap(1).children(|ui| {
                                        ui.text(&dev.nickname)
                                            .truncate()
                                            .text_size(12)
                                            .font_semibold();
                                        ui.text(format!(
                                            "{} · {trust_unverified_txt}",
                                            dev.device_id.short_fingerprint()
                                        ))
                                        .truncate()
                                        .mono()
                                        .text_size(11)
                                        .text_color(pal.warning);
                                    });
                                    if ui.button(&action_connect).small().primary().clicked() {
                                        act.open_peer_chat = Some(dev.device_id);
                                    }
                                });
                        } else if !online_devs.is_empty() {
                            let names = online_devs
                                .iter()
                                .take(2)
                                .map(|d| d.nickname.as_str())
                                .collect::<Vec<_>>()
                                .join(" · ");
                            let (_, resp) = ui
                                .row()
                                .w_fill()
                                .px(10)
                                .py(8)
                                .gap(8)
                                .items_center()
                                .rounded(12)
                                .bg(pal.surface)
                                .border(1, pal.outline_variant)
                                .children_with_response(|ui| {
                                    icons::show(ui, BlinkIcon::Wifi, pal.success);
                                    ui.text(&names)
                                        .truncate()
                                        .text_size(12)
                                        .text_color(pal.on_surface_variant);
                                    ui.spacer();
                                    ui.text("›")
                                        .text_size(15)
                                        .text_color(pal.on_surface_variant);
                                });
                            if resp.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if resp.clicked() {
                                act.open_devices_nav = true;
                            }
                        } else {
                            ui.row()
                                .w_fill()
                                .p(8)
                                .gap(8)
                                .items_center()
                                .rounded(12)
                                .bg(pal.surface)
                                .border(1, pal.outline_variant)
                                .children(|ui| {
                                    icons::show(ui, BlinkIcon::Wifi, pal.on_surface_variant);
                                    ui.text(&lan_listening)
                                        .truncate()
                                        .text_size(12)
                                        .text_color(pal.on_surface_variant);
                                    ui.spacer();
                                    if ui.button(&action_direct_connect).small().ghost().clicked() {
                                        act.open_new_dialog = true;
                                    }
                                });
                        }
                    });
            });

    }
}
