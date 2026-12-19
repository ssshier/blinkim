//! VIEW 1: 主对话工作台 (Floating Mist Glass 4-Zone Layout)

use crate::icons::{self, BlinkIcon};
use crate::state::{
    current_local_day_and_year, file_extension_badge, fit_image_size, format_bytes,
    format_hlc_date, format_hlc_time, format_sender_parts, format_speed, hlc_day_key,
    is_image_extension, os_icon, short_initial, should_group_messages, BlinkApp, DrawerTab,
    ImagePreviewState, NavView, SavedScroll, UiActions,
};
use crate::theme::{primary_pill_button, tonal_pill_button, DshPalette};
use blink_core::{
    ClipboardContentType, ConversationType, DeliveryState, DeviceId, MessageBody, MessageId,
    TrustLevel,
};
use cpui::{
    Color, CursorIcon, FileDialog, FileDialogOutcome, FillRule, Key, LineCap, Path, Rect, Response,
    Shortcut, StrokeStyle, Ui,
};
use std::collections::HashMap;
use std::path::PathBuf;

impl BlinkApp {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_chat_workspace(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        self_id: DeviceId,
        self_fp: &str,
        _local_addr: std::net::SocketAddr,
        files_hovering: bool,
        act: &mut UiActions,
    ) {
        // The native picker returns in a later frame. Only accept it in the originating chat.
        let attachment_dialog = ("chat-attachments", self.active_conv);
        match ui.file_dialog_outcome(attachment_dialog) {
            Some(FileDialogOutcome::Chosen(paths)) => {
                for path in paths {
                    self.stage_file(path.clone());
                }
            }
            Some(FileDialogOutcome::Unavailable) => {
                self.toast_msg = Some(self.i18n.t("toast-drag-hint"));
            }
            _ => {}
        }

        let search_placeholder = self.i18n.t("search-placeholder");
        let new_chat_tip = self.i18n.t("new-chat-tip");
        let e2ee_session = self.i18n.t("e2ee-session");
        let lan_discovered = self.i18n.t("lan-discovered");
        let badge_self_pane = self.i18n.t("badge-self-cluster");
        let lan_online_suffix = self.i18n.t("lan-online-suffix");
        let lan_listening = self.i18n.t("lan-listening");
        let action_connect = self.i18n.t("action-connect");
        let action_direct_connect = self.i18n.t("action-direct-connect");
        let trust_verified_txt = self.i18n.t("trust-verified");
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
            .w(284)
            .h_fill()
            .overflow_hidden()
            .rounded(18)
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
                        let selected = self.active_conv == Some(c.conv_id);
                        let row_bg = if selected {
                            pal.tint_soft(pal.is_dark())
                        } else {
                            pal.surface.alpha(0.0)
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
                                        let title_el = ui
                                            .text(&display_title)
                                            .truncate()
                                            .text_size(crate::theme::typo::BODY)
                                            .text_color(title_fg);
                                        if selected || c.unread_count > 0 {
                                            title_el.font_semibold();
                                        } else {
                                            title_el.font_medium();
                                        }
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

        // ================================================================
        // ZONE 3: Elastic Center Main Chat Area (Floating Glass Cards)
        // ================================================================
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
        let search_chat_tip = self.i18n.t("search-chat-tip");
        let drawer_hide_tip = self.i18n.t("drawer-hide-tip");
        let drawer_show_tip = self.i18n.t("drawer-show-tip");
        let drop_banner = self.i18n.t("drop-banner");
        let hlc_divider = self.i18n.t("hlc-divider");
        let empty_chat = self.i18n.t("empty-chat");
        let action_open_file = self.i18n.t("action-open-file");
        let action_download_file = self.i18n.t("action-download-file");
        let action_cancel_download = self.i18n.t("action-cancel-download");
        let action_copy_image = self.i18n.t("action-copy-image");
        let clip_snapshot = self.i18n.t("clip-snapshot");
        let action_write_clip = self.i18n.t("action-write-clip-short");
        let action_copy_msg = self.i18n.t("action-copy-msg");
        let action_reply = self.i18n.t("action-reply");
        let action_react = self.i18n.t("action-react");
        let action_forward = self.i18n.t("action-forward");
        let action_search_msg = self.i18n.t("action-search-msg");
        let action_recall = self.i18n.t("action-recall");
        let status_typing = self.i18n.t("status-typing");
        let action_cancel = self.i18n.t("action-cancel");
        let reply_prefix = self.i18n.t("reply-prefix");
        let attach_tip = self.i18n.t("attach-tip");
        let clip_push_tip = self.i18n.t("clip-push-tip");
        let composer_placeholder = self.i18n.t("composer-placeholder");
        let send_tip = self.i18n.t("send-tip");

        ui.column().fill().gap(10).children(|ui| {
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

            let active_conv = self.active_conv;
            let mut load_older_clicked = false;
            let load_older_label = self.i18n.t("chat-load-older");
            let has_more_messages = self.has_more_messages;
            let (_, scroll_resp) = ui.key(("chat-messages", active_conv), |ui| {
                ui.scroll().fill().px(18).py(10).gap(0).stick_to_end().children_with_response(|ui| {
                let (today_key, current_year) = current_local_day_and_year();
                let locale = self.i18n.locale();
                let dark_mode = self.dark_mode;
                let image_loading = self.i18n.t("image-loading");
                let image_click_preview = self.i18n.t("image-click-preview");
                let messages = self.messages.clone();
                let first_day = messages
                    .first()
                    .and_then(|m| hlc_day_key(m.hlc_ts.wall_ms()));

                if has_more_messages && !messages.is_empty() {
                    ui.row().w_fill().pb(8).justify_center().children(|ui| {
                        if ui.button(&load_older_label).small().ghost().clicked() {
                            load_older_clicked = true;
                        }
                    });
                }

                if messages.is_empty() || first_day.map_or(true, |d| d == today_key) {
                    ui.row().w_fill().pb(6).justify_center().children(|ui| {
                        ui.row()
                            .px(10)
                            .py(3)
                            .rounded_full()
                            .bg(pal.surface.alpha(0.75))
                            .children(|ui| {
                                ui.text(&hlc_divider)
                                    .text_size(11)
                                    .text_color(pal.on_surface_variant);
                            });
                    });
                }

                if messages.is_empty() {
                    ui.column()
                        .w_fill()
                        .py(48)
                        .items_center()
                        .gap(8)
                        .children(|ui| {
                            icons::show(ui, BlinkIcon::Lock, pal.on_surface_variant);
                            ui.text(&empty_chat)
                                .text_size(13)
                                .text_color(pal.on_surface_variant);
                        });
                }

                let self_name = self.client.device_name();
                let peer_names: HashMap<DeviceId, String> = self
                    .discovered_devices
                    .iter()
                    .map(|d| (d.device_id, d.nickname.clone()))
                    .collect();
                let is_group = active_summary.as_ref().map(|c| c.conv_type)
                    == Some(ConversationType::Group);
                let direct_peer_title = active_summary
                    .as_ref()
                    .filter(|c| c.conv_type == ConversationType::Chat)
                    .map(|c| c.title.clone());
                let resolve_name = |sender_id: DeviceId| -> &str {
                    if sender_id == self_id {
                        self_name.as_str()
                    } else if let Some(nick) = peer_names.get(&sender_id) {
                        nick.as_str()
                    } else {
                        direct_peer_title.as_deref().unwrap_or("")
                    }
                };

                let mut mention_names: Vec<String> = peer_names.values().cloned().collect();
                mention_names.push(self_name.clone());
                if let Some(title) = &direct_peer_title {
                    mention_names.push(title.clone());
                }
                mention_names.extend(["所有人", "全体成员", "everyone", "all"].map(str::to_owned));
                mention_names.retain(|name| !name.trim().is_empty());
                mention_names.sort_by_key(|name| std::cmp::Reverse(name.len()));
                mention_names.dedup();

                let mut last_seen_day: Option<i64> = None;
                for (idx, m) in messages.iter().enumerate() {
                    let is_self = m.sender_id == self_id;
                    let is_recalled = matches!(m.body, MessageBody::Recalled);
                    let is_system = matches!(m.body, MessageBody::System { .. });
                    let wall_ms = m.hlc_ts.wall_ms();
                    let plain_text = m.body.plain_text();

                    let curr_day = hlc_day_key(wall_ms);
                    let show_date_divider = match (last_seen_day, curr_day) {
                        (None, Some(d)) => d != today_key,
                        (Some(prev_d), Some(d)) => d != prev_d,
                        _ => false,
                    };
                    if curr_day.is_some() {
                        last_seen_day = curr_day;
                    }
                    if show_date_divider {
                        if let Some(date_label) = format_hlc_date(wall_ms, locale, current_year) {
                            ui.row()
                                .w_fill()
                                .pt(if idx == 0 { 2 } else { 14 })
                                .pb(4)
                                .justify_center()
                                .children(|ui| {
                                    ui.row()
                                        .px(10)
                                        .py(2)
                                        .rounded_full()
                                        .bg(pal.on_surface_variant.alpha(0.14))
                                        .children(|ui| {
                                            ui.text(date_label)
                                                .text_size(11)
                                                .text_color(pal.on_surface_variant);
                                        });
                                });
                        }
                    }

                    if is_system {
                        ui.row()
                            .w_fill()
                            .pt(if idx == 0 || show_date_divider { 4 } else { 12 })
                            .pb(2)
                            .justify_center()
                            .children(|ui| {
                                ui.row()
                                    .px(10)
                                    .py(3)
                                    .rounded_full()
                                    .bg(pal.surface_container.alpha(0.72))
                                    .children(|ui| {
                                        ui.text(&plain_text)
                                            .text_size(11)
                                            .text_color(pal.on_surface_variant);
                                    });
                            });
                        continue;
                    }

                    let prev = idx.checked_sub(1).and_then(|i| messages.get(i));
                    let next = messages.get(idx + 1);
                    let grouped_with_prev = prev.is_some_and(|p| {
                        should_group_messages(
                            p.sender_id,
                            p.hlc_ts.wall_ms(),
                            matches!(p.body, MessageBody::System { .. }),
                            m.sender_id,
                            wall_ms,
                            false,
                        )
                    });
                    let grouped_with_next = next.is_some_and(|n| {
                        should_group_messages(
                            m.sender_id,
                            wall_ms,
                            false,
                            n.sender_id,
                            n.hlc_ts.wall_ms(),
                            matches!(n.body, MessageBody::System { .. }),
                        )
                    });
                    let is_group_start = !grouped_with_prev;
                    let is_group_end = !grouped_with_next;
                    let top_pad = if show_date_divider || idx == 0 {
                        4
                    } else if grouped_with_prev {
                        3
                    } else {
                        14
                    };

                    let fp = m.sender_id.short_fingerprint();
                    let raw_name = resolve_name(m.sender_id);
                    let (primary_label, _) = format_sender_parts(raw_name, &fp);
                    let time_str = format_hlc_time(wall_ms);
                    let show_inner_header = !is_self && is_group_start && is_group;
                    let sender_color = sender_name_color(m.sender_id, pal, is_group, is_self);
                    let (r_tl, r_tr, r_br, r_bl) =
                        bubble_corner_radii(is_self, is_group_start, is_group_end);

                    let reply_info: Option<ReplyInfo> = m.reply_to_id.and_then(|rid| {
                        messages.iter().find(|cand| cand.msg_id == rid).map(|cand| {
                            let r_fp = cand.sender_id.short_fingerprint();
                            let (r_name, _) =
                                format_sender_parts(resolve_name(cand.sender_id), &r_fp);
                            let thumb_hash = match &cand.body {
                                MessageBody::Image { blake3_hash, .. } => Some(*blake3_hash),
                                MessageBody::File {
                                    file_name,
                                    blake3_hash,
                                    ..
                                } if is_image_extension(std::path::Path::new(file_name)) => {
                                    Some(*blake3_hash)
                                }
                                MessageBody::Clipboard {
                                    content_type,
                                    blake3_hash,
                                    blob_hash,
                                    ..
                                } if *content_type == ClipboardContentType::Image => {
                                    Some(blob_hash.unwrap_or(*blake3_hash))
                                }
                                _ => None,
                            };
                            let thumb = thumb_hash.and_then(|h| self.get_or_load_bitmap(&h));
                            ReplyInfo {
                                sender_id: cand.sender_id,
                                sender_label: r_name.to_string(),
                                snippet: cand.body.plain_text(),
                                thumb,
                            }
                        })
                    });

                    let peer_bubble_bg = if dark_mode {
                        pal.surface_container
                    } else {
                        pal.surface_high
                    };
                    let bubble_bg = if is_self {
                        pal.tint_soft(pal.is_dark())
                    } else {
                        peer_bubble_bg
                    };
                    let bubble_border = if is_self {
                        pal.primary.alpha(0.16)
                    } else {
                        pal.outline_variant
                    };
                    let bubble_fg = if is_self {
                        pal.user_bubble_fg
                    } else {
                        pal.on_surface
                    };
                    let meta_fg = if is_self {
                        pal.user_bubble_fg.alpha(0.68)
                    } else {
                        pal.on_surface_variant
                    };
                    let time_color = if is_self {
                        pal.primary.alpha(if dark_mode { 0.82 } else { 0.78 })
                    } else {
                        pal.on_surface_variant.alpha(0.68)
                    };
                    let card_divider_col = if is_self {
                        pal.primary.alpha(0.18)
                    } else {
                        pal.outline_variant
                    };
                    let status_color = match m.state {
                        DeliveryState::Failed => pal.error,
                        _ => time_color,
                    };

                    let reaction_pills: Vec<ReactionPill> = if is_recalled {
                        Vec::new()
                    } else {
                        m.reactions
                            .iter()
                            .map(|(emoji, users)| {
                                let single_reactor = if users.len() == 1 {
                                    let uid = users[0];
                                    let ufp = uid.short_fingerprint();
                                    let (uname, _) = format_sender_parts(resolve_name(uid), &ufp);
                                    Some((uid, short_initial(uname)))
                                } else {
                                    None
                                };
                                ReactionPill {
                                    emoji: emoji.clone(),
                                    count: users.len(),
                                    reacted_by_me: users.contains(&self_id),
                                    single_reactor,
                                }
                            })
                            .collect()
                    };
                    let has_reactions = !reaction_pills.is_empty();

                    // Pre-resolve media/blob state before entering layout closures.
                    enum PreparedBody {
                        BareImage {
                            bmp: cpui::Bitmap,
                            preview: ImagePreviewState,
                        },
                        FileCard {
                            file_name: String,
                            size_label: String,
                            is_transferring: bool,
                            progress_pct: Option<u64>,
                            speed_label: Option<String>,
                            local_ready: Option<PathBuf>,
                            download_args: (DeviceId, [u8; 32], String, u64, u32, [u8; 32]),
                        },
                        PendingImage {
                            label: String,
                            clip_download: Option<(DeviceId, [u8; 32])>,
                        },
                        ClipboardText {
                            display: String,
                            raw: String,
                            is_empty: bool,
                        },
                        Recalled,
                        Text,
                    }

                    let mut ctx_extras = MsgContextExtras::default();
                    let prepared = match &m.body {
                        MessageBody::File {
                            file_name,
                            size_bytes,
                            blake3_hash,
                            total_chunks,
                            file_key,
                            ..
                        } => {
                            let blob_info = self.cached_blob(blake3_hash);
                            let local_ready = blob_info.as_ref().and_then(|b| {
                                if b.total_chunks > 0 && b.received_chunks >= b.total_chunks {
                                    b.local_path.clone().map(PathBuf::from)
                                } else {
                                    None
                                }
                            });
                            let stat = self.transfer_stats.get(blake3_hash).copied();
                            let is_active_dl = self.active_downloads.contains(blake3_hash);
                            let (progress_pct, speed_label) = if local_ready.is_some() {
                                (None, None)
                            } else if let Some(st) = stat.filter(|s| s.total_chunks > 0) {
                                let pct = ((st.received_chunks as u64 * 100)
                                    / st.total_chunks as u64)
                                    .min(99);
                                (Some(pct), st.bytes_per_sec.map(format_speed))
                            } else if let Some(b) = blob_info.as_ref().filter(|b| {
                                b.total_chunks > 0
                                    && b.received_chunks > 0
                                    && b.received_chunks < b.total_chunks
                            }) {
                                let pct =
                                    ((b.received_chunks as u64 * 100) / b.total_chunks as u64)
                                        .min(99);
                                (Some(pct), None)
                            } else {
                                (None, None)
                            };
                            let is_transferring =
                                local_ready.is_none() && (progress_pct.is_some() || is_active_dl);
                            let is_img = is_image_extension(std::path::Path::new(file_name));
                            let decoded = if is_img && local_ready.is_some() {
                                self.get_or_load_bitmap(blake3_hash)
                            } else {
                                None
                            };
                            if let Some(bmp) = decoded {
                                ctx_extras.copy_image = Some(*blake3_hash);
                                ctx_extras.open_path = local_ready.clone();
                                PreparedBody::BareImage {
                                    bmp,
                                    preview: ImagePreviewState {
                                        blake3_hash: *blake3_hash,
                                        title: file_name.clone(),
                                        local_path: local_ready,
                                        is_clipboard_image: false,
                                    },
                                }
                            } else {
                                let download_args = (
                                    m.sender_id,
                                    *blake3_hash,
                                    file_name.clone(),
                                    *size_bytes,
                                    *total_chunks,
                                    *file_key,
                                );
                                if let Some(ref lp) = local_ready {
                                    ctx_extras.open_path = Some(lp.clone());
                                } else {
                                    ctx_extras.download_file = Some(download_args.clone());
                                }
                                PreparedBody::FileCard {
                                    file_name: file_name.clone(),
                                    size_label: format_bytes(*size_bytes),
                                    is_transferring,
                                    progress_pct,
                                    speed_label,
                                    local_ready,
                                    download_args,
                                }
                            }
                        }
                        MessageBody::Image {
                            blake3_hash,
                            file_name,
                            size_bytes,
                            ..
                        } => {
                            let local_ready = self
                                .cached_blob(blake3_hash)
                                .and_then(|b| {
                                    if b.total_chunks > 0 && b.received_chunks >= b.total_chunks {
                                        b.local_path.map(PathBuf::from)
                                    } else {
                                        None
                                    }
                                });
                            if let Some(bmp) = self.get_or_load_bitmap(blake3_hash) {
                                ctx_extras.copy_image = Some(*blake3_hash);
                                ctx_extras.open_path = local_ready.clone();
                                PreparedBody::BareImage {
                                    bmp,
                                    preview: ImagePreviewState {
                                        blake3_hash: *blake3_hash,
                                        title: file_name.clone(),
                                        local_path: local_ready,
                                        is_clipboard_image: false,
                                    },
                                }
                            } else {
                                let label = if *size_bytes > 0 {
                                    format!("{image_loading} · {}", format_bytes(*size_bytes))
                                } else {
                                    image_loading.clone()
                                };
                                PreparedBody::PendingImage {
                                    label,
                                    clip_download: None,
                                }
                            }
                        }
                        MessageBody::Clipboard {
                            content_type,
                            preview_text,
                            blake3_hash,
                            blob_hash,
                        } => {
                            if *content_type == ClipboardContentType::Image {
                                let target_hash = blob_hash.unwrap_or(*blake3_hash);
                                let local_ready =
                                    self.cached_blob(&target_hash).and_then(
                                        |b| {
                                            if b.total_chunks > 0
                                                && b.received_chunks >= b.total_chunks
                                            {
                                                b.local_path.map(PathBuf::from)
                                            } else {
                                                None
                                            }
                                        },
                                    );
                                let decoded = if local_ready.is_some() {
                                    self.get_or_load_bitmap(&target_hash)
                                } else {
                                    None
                                };
                                if let Some(bmp) = decoded {
                                    ctx_extras.copy_image = Some(target_hash);
                                    ctx_extras.open_path = local_ready.clone();
                                    let trimmed = preview_text.trim();
                                    let title = if trimmed.is_empty() {
                                        clip_snapshot.clone()
                                    } else {
                                        format!("{clip_snapshot} · {trimmed}")
                                    };
                                    PreparedBody::BareImage {
                                        bmp,
                                        preview: ImagePreviewState {
                                            blake3_hash: target_hash,
                                            title,
                                            local_path: local_ready,
                                            is_clipboard_image: true,
                                        },
                                    }
                                } else {
                                    ctx_extras.download_clip_image =
                                        Some((m.sender_id, target_hash));
                                    PreparedBody::PendingImage {
                                        label: image_loading.clone(),
                                        clip_download: Some((m.sender_id, target_hash)),
                                    }
                                }
                            } else {
                                let trimmed = preview_text.trim();
                                let is_empty = trimmed.is_empty();
                                PreparedBody::ClipboardText {
                                    display: if is_empty {
                                        "—".to_string()
                                    } else {
                                        trimmed.to_string()
                                    },
                                    raw: preview_text.clone(),
                                    is_empty,
                                }
                            }
                        }
                        MessageBody::Recalled => PreparedBody::Recalled,
                        _ => PreparedBody::Text,
                    };

                    let copy_payload = match &prepared {
                        PreparedBody::ClipboardText { raw, .. } => raw.as_str(),
                        PreparedBody::FileCard { file_name, .. } => file_name.as_str(),
                        _ => plain_text.as_str(),
                    };

                    // Left/right split message row: peer on left with top avatar, self on right without avatar.
                    let row_container = ui.row().w_fill().pt(top_pad).items_start();
                    let row_container = if is_self {
                        row_container.justify_end()
                    } else {
                        row_container.gap(8)
                    };
                    row_container.children(|ui| {
                        if !is_self {
                            if is_group_start {
                                let (av_bg, av_fg) =
                                    avatar_colors(m.sender_id, pal, dark_mode, is_group);
                                ui.column()
                                    .w(32)
                                    .h(32)
                                    .rounded_full()
                                    .bg(av_bg)
                                    .border(1, av_fg.alpha(if dark_mode { 0.22 } else { 0.14 }))
                                    .items_center()
                                    .justify_center()
                                    .children(|ui| {
                                        ui.text(short_initial(primary_label))
                                            .text_size(12)
                                            .font_semibold()
                                            .text_color(av_fg);
                                    });
                            } else {
                                ui.column().w(32).h(1).children(|_| {});
                            }
                        }

                        let col_container = ui.column().min_w(0).gap(4);
                        let col_container = if is_self {
                            col_container.items_end()
                        } else {
                            col_container.items_start()
                        };
                        col_container.children(|ui| {
                            let mut menu_targets: Vec<Response> = Vec::new();

                            match &prepared {
                                PreparedBody::BareImage { bmp, preview } => {
                                    let (sw, sh) = bmp.size();
                                    let (w, h) = fit_image_size(sw, sh, 280.0, 240.0);
                                    let img_col = ui
                                        .column()
                                        .max_w(304)
                                        .p(6)
                                        .gap(4)
                                        .rounded_tl(r_tl)
                                        .rounded_tr(r_tr)
                                        .rounded_br(r_br)
                                        .rounded_bl(r_bl)
                                        .bg(bubble_bg)
                                        .border(1, bubble_border);
                                    let img_col = if is_self {
                                        img_col.items_end()
                                    } else {
                                        img_col.items_start()
                                    };
                                    let (_, card_resp) = img_col.children_with_response(|ui| {
                                        if show_inner_header {
                                            render_inner_sender_header(ui, primary_label, sender_color);
                                        }
                                        if let Some(ref info) = reply_info {
                                            render_reply_quote(
                                                ui,
                                                pal,
                                                dark_mode,
                                                is_self,
                                                is_group,
                                                self_id,
                                                info,
                                                w.max(220.0),
                                                true,
                                            );
                                        }
                                        let show_pill = !time_str.is_empty() || is_self;
                                        let ((leaf_resp, pill_resp), wrap_resp) = ui
                                            .stack()
                                            .w(w)
                                            .h(h)
                                            .rounded(12)
                                            .overflow_hidden()
                                            .children_with_response(|ui| {
                                                let lr = ui
                                                    .image(bmp)
                                                    .size(w, h)
                                                    .alt(&image_click_preview)
                                                    .tooltip(&image_click_preview)
                                                    .response();
                                                let pr = if show_pill {
                                                    let (_, r) = ui
                                                        .row()
                                                        .absolute()
                                                        .bottom(6)
                                                        .right(6)
                                                        .px(7)
                                                        .py(2)
                                                        .gap(3)
                                                        .items_center()
                                                        .rounded_full()
                                                        .bg(Color::hex(0x000000).alpha(0.50))
                                                        .children_with_response(|ui| {
                                                            render_msg_meta(
                                                                ui,
                                                                &time_str,
                                                                is_self,
                                                                m.state,
                                                                Color::hex(0xFFFFFF),
                                                                Color::hex(0xFFFFFF),
                                                                true,
                                                            );
                                                        });
                                                    Some(r)
                                                } else {
                                                    None
                                                };
                                                (lr, pr)
                                            });
                                        let hovered = wrap_resp.hovered()
                                            || leaf_resp.hovered()
                                            || pill_resp.as_ref().is_some_and(Response::hovered);
                                        let clicked = wrap_resp.clicked()
                                            || leaf_resp.clicked()
                                            || pill_resp.as_ref().is_some_and(Response::clicked);
                                        if hovered {
                                            ui.set_cursor(CursorIcon::Pointer);
                                        }
                                        if clicked {
                                            act.open_image_preview = Some(preview.clone());
                                        }
                                        menu_targets.push(wrap_resp);
                                        menu_targets.push(leaf_resp);
                                        if let Some(pr) = pill_resp {
                                            menu_targets.push(pr);
                                        }
                                        if has_reactions {
                                            render_reactions_row(
                                                ui,
                                                &reaction_pills,
                                                m.msg_id,
                                                is_self,
                                                is_group,
                                                dark_mode,
                                                pal,
                                                self_id,
                                                act,
                                            );
                                        }
                                    });
                                    menu_targets.push(card_resp);
                                }
                                PreparedBody::FileCard {
                                    file_name,
                                    size_label,
                                    is_transferring,
                                    progress_pct,
                                    speed_label,
                                    local_ready,
                                    download_args,
                                } => {
                                    let badge = file_extension_badge(file_name);
                                    let progress_frac = progress_pct.map(|p| p as f32 / 100.0);
                                    let (name_resp, card_resp) = ui
                                        .column()
                                        .min_w(MSG_CARD_MIN_W)
                                        .max_w(MSG_CARD_MAX_W)
                                        .px(12)
                                        .py(10)
                                        .gap(6)
                                        .rounded_tl(r_tl)
                                        .rounded_tr(r_tr)
                                        .rounded_br(r_br)
                                        .rounded_bl(r_bl)
                                        .bg(bubble_bg)
                                        .border(1, bubble_border)
                                        .children_with_response(|ui| {
                                            if show_inner_header {
                                                render_inner_sender_header(
                                                    ui,
                                                    primary_label,
                                                    sender_color,
                                                );
                                            }
                                            if let Some(ref info) = reply_info {
                                                render_reply_quote(
                                                    ui,
                                                    pal,
                                                    dark_mode,
                                                    is_self,
                                                    is_group,
                                                    self_id,
                                                    info,
                                                    MSG_CARD_MAX_W - 24.0,
                                                    true,
                                                );
                                            }
                                            let mut nr: Option<Response> = None;
                                            ui.row().w_fill().gap(10).items_center().children(
                                                |ui| {
                                                    render_file_badge(ui, &badge, pal, dark_mode);
                                                    ui.column()
                                                        .w_fill()
                                                        .min_w(0)
                                                        .max_w(MSG_CARD_BODY_MAX_W)
                                                        .gap(3)
                                                        .children(|ui| {
                                                            nr = Some(
                                                                ui.text(file_name)
                                                                    .w_fill()
                                                                    .truncate()
                                                                    .selectable()
                                                                    .text_size(MSG_BODY_FONT_SIZE)
                                                                    .font_medium()
                                                                    .text_color(bubble_fg)
                                                                    .response(),
                                                            );
                                                            ui.row()
                                                                .gap(6)
                                                                .items_center()
                                                                .children(|ui| {
                                                                    if *is_transferring {
                                                                        let status = match progress_pct {
                                                                            Some(pct) => format!("{pct} %"),
                                                                            None => format!("{action_download_file}…"),
                                                                        };
                                                                        ui.text(status)
                                                                            .text_size(11.5)
                                                                            .tabular_nums(true)
                                                                            .text_color(pal.accent_blue);
                                                                        if let Some(ref spd) = speed_label {
                                                                            ui.text(format!("↓{spd}"))
                                                                                .text_size(11.5)
                                                                                .tabular_nums(true)
                                                                                .text_color(pal.accent_blue);
                                                                        }
                                                                        let cancel_resp = ui
                                                                            .text(&action_cancel_download)
                                                                            .text_size(11.5)
                                                                            .font_medium()
                                                                            .text_color(pal.error)
                                                                            .response();
                                                                        if cancel_resp.hovered() {
                                                                            ui.set_cursor(CursorIcon::Pointer);
                                                                        }
                                                                        if cancel_resp.clicked() {
                                                                            act.cancel_download = Some(download_args.1);
                                                                        }
                                                                    } else {
                                                                        ui.text(size_label)
                                                                            .text_size(11.5)
                                                                            .tabular_nums(true)
                                                                            .text_color(meta_fg);
                                                                        let link_label = if local_ready.is_some() {
                                                                            action_open_file.as_str()
                                                                        } else {
                                                                            action_download_file.as_str()
                                                                        };
                                                                        let link_resp = ui
                                                                            .text(link_label)
                                                                            .text_size(11.5)
                                                                            .font_medium()
                                                                            .text_color(pal.accent_blue)
                                                                            .response();
                                                                        if link_resp.hovered() {
                                                                            ui.set_cursor(CursorIcon::Pointer);
                                                                        }
                                                                        if link_resp.clicked() {
                                                                            if let Some(lp) = local_ready {
                                                                                act.open_path = Some(lp.clone());
                                                                            } else {
                                                                                act.download_file = Some(download_args.clone());
                                                                            }
                                                                        }
                                                                    }
                                                                });
                                                        });
                                                    ui.column()
                                                        .w(1)
                                                        .h(26)
                                                        .bg(card_divider_col)
                                                        .children(|_| {});
                                                    render_file_action_circle(
                                                        ui,
                                                        pal,
                                                        *is_transferring,
                                                        progress_frac,
                                                        local_ready.as_ref(),
                                                        download_args,
                                                        &action_open_file,
                                                        &action_download_file,
                                                        &action_cancel_download,
                                                        act,
                                                    );
                                                },
                                            );
                                            render_bubble_footer(
                                                ui,
                                                &reaction_pills,
                                                m.msg_id,
                                                &time_str,
                                                is_self,
                                                is_group,
                                                m.state,
                                                time_color,
                                                status_color,
                                                dark_mode,
                                                pal,
                                                self_id,
                                                act,
                                            );
                                            nr
                                        });
                                    menu_targets.push(card_resp);
                                    if let Some(r) = name_resp {
                                        menu_targets.push(r);
                                    }
                                }
                                PreparedBody::PendingImage {
                                    label,
                                    clip_download,
                                } => {
                                    let (_, card_resp) = ui
                                        .column()
                                        .max_w(320)
                                        .px(12)
                                        .py(8)
                                        .gap(5)
                                        .rounded_tl(r_tl)
                                        .rounded_tr(r_tr)
                                        .rounded_br(r_br)
                                        .rounded_bl(r_bl)
                                        .bg(bubble_bg)
                                        .border(1, bubble_border)
                                        .children_with_response(|ui| {
                                            if show_inner_header {
                                                render_inner_sender_header(
                                                    ui,
                                                    primary_label,
                                                    sender_color,
                                                );
                                            }
                                            if let Some(ref info) = reply_info {
                                                render_reply_quote(
                                                    ui, pal, dark_mode, is_self, is_group, self_id,
                                                    info, 296.0, true,
                                                );
                                            }
                                            ui.row().gap(8).items_center().children(|ui| {
                                                icons::show(
                                                    ui,
                                                    BlinkIcon::Image,
                                                    pal.on_surface_variant,
                                                );
                                                ui.text(label)
                                                    .truncate()
                                                    .text_size(12)
                                                    .text_color(meta_fg);
                                                if let Some((peer, hash)) = *clip_download {
                                                    if ui
                                                        .button("")
                                                        .icon(&icons::bmp(
                                                            BlinkIcon::Download,
                                                            pal.on_primary,
                                                        ))
                                                        .icon_only()
                                                        .small()
                                                        .primary()
                                                        .tooltip(&action_download_file)
                                                        .clicked()
                                                    {
                                                        act.download_clip_image =
                                                            Some((peer, hash));
                                                    }
                                                }
                                            });
                                            render_bubble_footer(
                                                ui,
                                                &reaction_pills,
                                                m.msg_id,
                                                &time_str,
                                                is_self,
                                                is_group,
                                                m.state,
                                                time_color,
                                                status_color,
                                                dark_mode,
                                                pal,
                                                self_id,
                                                act,
                                            );
                                        });
                                    menu_targets.push(card_resp);
                                }
                                PreparedBody::ClipboardText {
                                    display,
                                    raw,
                                    is_empty,
                                } => {
                                    let (text_resp, card_resp) = ui
                                        .column()
                                        .min_w(MSG_CARD_MIN_W)
                                        .max_w(MSG_CARD_MAX_W)
                                        .px(12)
                                        .py(10)
                                        .gap(6)
                                        .rounded_tl(r_tl)
                                        .rounded_tr(r_tr)
                                        .rounded_br(r_br)
                                        .rounded_bl(r_bl)
                                        .bg(bubble_bg)
                                        .border(1, bubble_border)
                                        .children_with_response(|ui| {
                                            if show_inner_header {
                                                render_inner_sender_header(
                                                    ui,
                                                    primary_label,
                                                    sender_color,
                                                );
                                            }
                                            if let Some(ref info) = reply_info {
                                                render_reply_quote(
                                                    ui,
                                                    pal,
                                                    dark_mode,
                                                    is_self,
                                                    is_group,
                                                    self_id,
                                                    info,
                                                    MSG_CARD_MAX_W - 24.0,
                                                    true,
                                                );
                                            }
                                            let mut tr: Option<Response> = None;
                                            ui.row().w_fill().gap(10).items_center().children(
                                                |ui| {
                                                    render_clipboard_badge(ui, pal, dark_mode);
                                                    ui.column()
                                                        .w_fill()
                                                        .min_w(0)
                                                        .max_w(MSG_CARD_BODY_MAX_W)
                                                        .gap(3)
                                                        .children(|ui| {
                                                            tr = Some(
                                                                ui.text(display)
                                                                    .w_fill()
                                                                    .line_clamp(6)
                                                                    .selectable()
                                                                    .text_size(MSG_BODY_FONT_SIZE)
                                                                    .text_color(if *is_empty {
                                                                        meta_fg
                                                                    } else {
                                                                        bubble_fg
                                                                    })
                                                                    .response(),
                                                            );
                                                            ui.row()
                                                                .w_fill()
                                                                .min_w(0)
                                                                .gap(6)
                                                                .items_center()
                                                                .children(|ui| {
                                                                    ui.text(&clip_snapshot)
                                                                        .truncate()
                                                                        .text_size(11.5)
                                                                        .text_color(meta_fg);
                                                                    if !*is_empty {
                                                                        let link_resp = ui
                                                                            .text(&action_write_clip)
                                                                            .text_size(11.5)
                                                                            .font_medium()
                                                                            .text_color(pal.accent_blue)
                                                                            .response();
                                                                        if link_resp.hovered() {
                                                                            ui.set_cursor(CursorIcon::Pointer);
                                                                        }
                                                                        if link_resp.clicked() {
                                                                            act.copy_text = Some(raw.clone());
                                                                        }
                                                                    }
                                                                });
                                                        });
                                                    ui.column()
                                                        .w(1)
                                                        .h(26)
                                                        .bg(card_divider_col)
                                                        .children(|_| {});
                                                    if render_card_action_circle(
                                                        ui,
                                                        pal,
                                                        BlinkIcon::Copy,
                                                        &action_write_clip,
                                                    )
                                                    .clicked()
                                                        && !*is_empty
                                                    {
                                                        act.copy_text = Some(raw.clone());
                                                    }
                                                },
                                            );
                                            render_bubble_footer(
                                                ui,
                                                &reaction_pills,
                                                m.msg_id,
                                                &time_str,
                                                is_self,
                                                is_group,
                                                m.state,
                                                time_color,
                                                status_color,
                                                dark_mode,
                                                pal,
                                                self_id,
                                                act,
                                            );
                                            tr
                                        });
                                    menu_targets.push(card_resp);
                                    if let Some(r) = text_resp {
                                        menu_targets.push(r);
                                    }
                                }
                                PreparedBody::Recalled => {
                                    ui.row().py(2).children(|ui| {
                                        ui.text(&plain_text)
                                            .italic()
                                            .text_size(12)
                                            .text_color(pal.on_surface_variant.alpha(0.68));
                                    });
                                }
                                PreparedBody::Text => {
                                    let inline_meta = !has_reactions
                                        && !plain_text.contains('\n')
                                        && approx_display_units(&plain_text) <= 22.0;
                                    let (text_resp, bubble_resp) = ui
                                        .column()
                                        .max_w(460)
                                        .px(12)
                                        .py(8)
                                        .gap(if inline_meta && !show_inner_header && reply_info.is_none() {
                                            0
                                        } else {
                                            4
                                        })
                                        .rounded_tl(r_tl)
                                        .rounded_tr(r_tr)
                                        .rounded_br(r_br)
                                        .rounded_bl(r_bl)
                                        .bg(bubble_bg)
                                        .border(1, bubble_border)
                                        .children_with_response(|ui| {
                                            if show_inner_header {
                                                render_inner_sender_header(
                                                    ui,
                                                    primary_label,
                                                    sender_color,
                                                );
                                            }
                                            if let Some(ref info) = reply_info {
                                                render_reply_quote(
                                                    ui, pal, dark_mode, is_self, is_group, self_id,
                                                    info, 436.0, true,
                                                );
                                            }
                                            if inline_meta {
                                                let (tr, _) = ui
                                                    .row()
                                                    .w_fill()
                                                    .gap(10)
                                                    .items_end()
                                                    .justify_between()
                                                    .children_with_response(|ui| {
                                                        let r = render_message_text(ui, &plain_text, &mention_names, bubble_fg, pal.primary);
                                                        ui.row().pb(1).children(|ui| {
                                                            render_msg_meta(
                                                                ui,
                                                                &time_str,
                                                                is_self,
                                                                m.state,
                                                                time_color,
                                                                status_color,
                                                                false,
                                                            );
                                                        });
                                                        r
                                                    });
                                                tr
                                            } else {
                                                let tr = render_message_text(ui, &plain_text, &mention_names, bubble_fg, pal.primary);
                                                render_bubble_footer(
                                                    ui,
                                                    &reaction_pills,
                                                    m.msg_id,
                                                    &time_str,
                                                    is_self,
                                                    is_group,
                                                    m.state,
                                                    time_color,
                                                    status_color,
                                                    dark_mode,
                                                    pal,
                                                    self_id,
                                                    act,
                                                );
                                                tr
                                            }
                                        });
                                    menu_targets.push(bubble_resp);
                                    menu_targets.push(text_resp);
                                }
                            }

                            if !is_recalled {
                                for target in &menu_targets {
                                    render_msg_context_menu(
                                        ui,
                                        target,
                                        m.msg_id,
                                        is_self,
                                        copy_payload,
                                        &plain_text,
                                        &ctx_extras,
                                        &action_reply,
                                        &action_react,
                                        &action_forward,
                                        &action_copy_image,
                                        &action_open_file,
                                        &action_download_file,
                                        &action_copy_msg,
                                        &action_search_msg,
                                        &action_recall,
                                        act,
                                    );
                                }
                            }
                        });
                    });
                }
                })
            });

            let current_metrics = ui.scroll_metrics(&scroll_resp);
            #[cfg(test)]
            {
                self.last_chat_scroll = current_metrics;
            }
            if let Some(cid) = active_conv {
                if let Some(metrics) = current_metrics {
                    self.last_chat_scroll_metrics = Some((cid, metrics.offset, metrics.extent));
                }
                if self.scroll_to_bottom_conv == Some(cid) {
                    self.scroll_to_bottom_conv = None;
                    self.pending_prepend_anchor = None;
                    self.conv_scroll.insert(cid, SavedScroll::Bottom);
                    ui.scroll_to_end(&scroll_resp);
                } else if let Some(metrics) = current_metrics {
                    if let Some((a_cid, old_offset, old_extent)) = self.pending_prepend_anchor {
                        if a_cid == cid && (metrics.extent - old_extent).abs() > 0.5 {
                            self.pending_prepend_anchor = None;
                            let new_offset = old_offset + (metrics.extent - old_extent).max(0.0);
                            ui.set_scroll_offset(&scroll_resp, new_offset);
                            self.conv_scroll.insert(cid, SavedScroll::Offset(new_offset));
                        } else if a_cid != cid {
                            self.pending_prepend_anchor = None;
                        }
                    } else {
                        let saved = if ui.is_scrolled_to_end(&scroll_resp) {
                            SavedScroll::Bottom
                        } else {
                            SavedScroll::Offset(metrics.offset)
                        };
                        self.conv_scroll.insert(cid, saved);
                    }
                } else {
                    match self
                        .conv_scroll
                        .get(&cid)
                        .copied()
                        .unwrap_or(SavedScroll::Bottom)
                    {
                        SavedScroll::Bottom => ui.scroll_to_end(&scroll_resp),
                        SavedScroll::Offset(offset) => ui.set_scroll_offset(&scroll_resp, offset),
                    }
                }
                if load_older_clicked {
                    self.load_older_messages();
                }
            }

            if let Some(cid) = self.pending_clip.filter(|id| Some(*id) == self.active_conv) {
                ui.row().w_fill().gap(8).items_center().children(|ui| {
                    ui.text(format!(
                        "{} {header_title}",
                        self.i18n.t("clip-confirm-target")
                    ))
                    .truncate()
                    .text_size(13)
                    .text_color(pal.on_surface);
                    ui.spacer();
                    if ui.button(&action_cancel).small().ghost().clicked() {
                        self.pending_clip = None;
                    }
                    if ui
                        .button(self.i18n.t("action-push-clip"))
                        .small()
                        .primary()
                        .clicked()
                    {
                        act.send_clip = Some(cid);
                    }
                });
            }
            if let Some((_, snippet)) = self.reply_to.clone() {
                ui.row()
                    .w_fill()
                    .overflow_hidden()
                    .px(14)
                    .py(6)
                    .gap(8)
                    .items_center()
                    .rounded(12)
                    .bg(pal.surface_low)
                    .border(1, pal.glass_border)
                    .children(|ui| {
                        ui.text(format!("{reply_prefix} {snippet}"))
                            .truncate()
                            .text_size(12)
                            .text_color(pal.on_surface);
                        ui.spacer();
                        if ui.button(&action_cancel).small().ghost().clicked() {
                            self.reply_to = None;
                        }
                    });
            }

            if let Some((cid, attachments)) = self
                .active_conv
                .and_then(|cid| self.pending_attachments.get_key_value(&cid))
            {
                ui.scroll()
                    .flex_row()
                    .w_fill()
                    .h(54)
                    .px(12)
                    .py(6)
                    .gap(8)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.glass_border)
                    .children(|ui| {
                        for (idx, att) in attachments.iter().enumerate() {
                            ui.row()
                                .max_w(260)
                                .overflow_hidden()
                                .px(10)
                                .py(4)
                                .gap(6)
                                .items_center()
                                .rounded_full()
                                .bg(pal.surface_high)
                                .border(1, pal.outline_variant)
                                .children(|ui| {
                                    icons::show(
                                        ui,
                                        if att.is_image {
                                            BlinkIcon::Image
                                        } else {
                                            BlinkIcon::File
                                        },
                                        pal.accent_blue,
                                    );
                                    ui.text(&att.name)
                                        .truncate()
                                        .tooltip(&att.name)
                                        .text_size(12)
                                        .font_semibold()
                                        .text_color(pal.on_surface);
                                    ui.text(format_bytes(att.size_bytes))
                                        .mono()
                                        .text_size(10)
                                        .text_color(pal.on_surface_variant);
                                    if ui.button("×").small().ghost().clicked() {
                                        act.remove_attachment = Some((*cid, idx));
                                    }
                                });
                        }
                    });
            }

            ui.row()
                .w_fill()
                .p(8)
                .gap(8)
                .items_center()
                .rounded(18)
                .bg_gradient(pal.glass_gradient())
                .border(1, pal.glass_border)
                .shadow(18, 4, pal.glass_shadow)
                .children(|ui| {
                    if ui
                        .button("")
                        .icon(&icons::bmp(BlinkIcon::Paperclip, pal.on_surface))
                        .icon_only()
                        .ghost()
                        .disabled(self.active_conv.is_none())
                        .tooltip(&attach_tip)
                        .clicked()
                    {
                        ui.show_file_dialog(
                            attachment_dialog,
                            FileDialog::open_files().title(&attach_tip),
                        );
                    }

                    if clipboard_send_button(ui, pal, &clip_push_tip, self.active_conv.is_some()) {
                        act.send_clip = self.active_conv;
                    }

                    let prev_composer = self.composer_text.clone();
                    let input_resp = ui
                        .text_input(&mut self.composer_text)
                        .placeholder(&composer_placeholder)
                        .w_fill()
                        .response();
                    let composer_changed = self.composer_text != prev_composer;
                    if input_resp.pasted() {
                        let clip_image_png = ui.clipboard_image().map(|img| img.png().to_vec());
                        act.handle_composer_paste = Some((prev_composer, clip_image_png));
                    }
                    if composer_changed {
                        self.sync_active_draft();
                        self.notify_typing_activity();
                    }
                    if ui.key_pressed_on(&input_resp, Key::Enter) {
                        act.trigger_send = true;
                    }

                    if ui
                        .button("")
                        .icon(&icons::bmp(BlinkIcon::ArrowUp, pal.on_primary))
                        .icon_only()
                        .primary()
                        .tooltip(&send_tip)
                        .clicked()
                    {
                        act.trigger_send = true;
                    }
                });
        });

        // ================================================================
        // ZONE 4: Collapsible 300px Floating Glass Right Context Drawer
        // ================================================================
        if self.drawer_open {
            let tab_files = self.i18n.t("tab-files");
            let tab_clipboard = self.i18n.t("tab-clipboard");
            let tab_security = self.i18n.t("tab-security");
            let e2ee_channel_status = self.i18n.t("e2ee-channel-status");
            let e2ee_channel_desc = self.i18n.t("e2ee-channel-desc");
            let recent_files = self.i18n.t("recent-files");
            let items_suffix = self.i18n.t("items-suffix");
            let empty_files = self.i18n.t("empty-files");
            let chunks_suffix = self.i18n.t("chunks-suffix");
            let empty_clip_drawer = self.i18n.t("empty-clip-drawer");
            let action_write_clip_short = self.i18n.t("action-write-clip-short");
            let conv_members = self.i18n.t("conv-members");
            let badge_self_label = self.i18n.t("badge-self");
            let action_go_devices = self.i18n.t("action-go-devices");

            ui.column()
                .w(300)
                .h_fill()
                .overflow_hidden()
                .p(14)
                .gap(12)
                .rounded(18)
                .bg_gradient(pal.glass_gradient())
                .border(1, pal.glass_border)
                .shadow(18, 4, pal.glass_shadow)
                .children(|ui| {
                    ui.row()
                        .w_fill()
                        .p(4)
                        .gap(4)
                        .rounded_full()
                        .bg(pal.surface_container)
                        .border(1, pal.outline_variant)
                        .children(|ui| {
                            let tabs = [
                                (DrawerTab::Files, tab_files.as_str()),
                                (DrawerTab::Clipboard, tab_clipboard.as_str()),
                                (DrawerTab::Security, tab_security.as_str()),
                            ];
                            for (tab, label) in tabs {
                                let b = if self.drawer_tab == tab {
                                    ui.button(label).small().primary()
                                } else {
                                    ui.button(label).small().ghost()
                                };
                                if b.clicked() {
                                    self.drawer_tab = tab;
                                }
                            }
                        });

                    ui.scroll()
                        .fill()
                        .gap(8)
                        .children(|ui| match self.drawer_tab {
                            DrawerTab::Files => {
                                ui.row().w_fill().items_center().children(|ui| {
                                    ui.text(&recent_files).text_size(13).font_semibold();
                                    ui.spacer();
                                    ui.text(format!("{} {items_suffix}", self.blobs.len()))
                                        .text_size(11)
                                        .tabular_nums(true)
                                        .text_color(pal.on_surface_variant);
                                });
                                if self.blobs.is_empty() {
                                    ui.text(&empty_files)
                                        .text_size(12)
                                        .text_color(pal.on_surface_variant);
                                } else {
                                    for b in &self.blobs {
                                        ui.row()
                                            .w_fill()
                                            .p(10)
                                            .gap(10)
                                            .items_center()
                                            .rounded(12)
                                            .bg(pal.surface)
                                            .border(1, pal.outline_variant)
                                            .children(|ui| {
                                                ui.column()
                                                    .w(34)
                                                    .h(34)
                                                    .rounded(10)
                                                    .bg(pal.surface_container)
                                                    .items_center()
                                                    .justify_center()
                                                    .children(|ui| {
                                                        icons::show(
                                                            ui,
                                                            BlinkIcon::FileText,
                                                            pal.on_surface,
                                                        );
                                                    });
                                                ui.column().w_fill().min_w(0).gap(2).children(
                                                    |ui| {
                                                        ui.text(&b.file_name)
                                                            .truncate()
                                                            .text_size(13)
                                                            .font_semibold();
                                                        ui.text(format!(
                                                            "{} · {}/{} {chunks_suffix}",
                                                            format_bytes(b.size_bytes),
                                                            b.received_chunks,
                                                            b.total_chunks
                                                        ))
                                                        .truncate()
                                                        .mono()
                                                        .text_size(11)
                                                        .tabular_nums(true)
                                                        .text_color(pal.on_surface_variant);
                                                    },
                                                );
                                                if let Some(lp) = &b.local_path {
                                                    if ui
                                                        .button("")
                                                        .icon(&icons::bmp(
                                                            BlinkIcon::Folder,
                                                            pal.on_surface,
                                                        ))
                                                        .icon_only()
                                                        .small()
                                                        .ghost()
                                                        .tooltip(&action_open_file)
                                                        .clicked()
                                                    {
                                                        act.open_path =
                                                            Some(std::path::PathBuf::from(lp));
                                                    }
                                                }
                                            });
                                    }
                                }
                            }
                            DrawerTab::Clipboard => {
                                if self.clipboard_items.is_empty() {
                                    ui.text(&empty_clip_drawer)
                                        .text_size(12)
                                        .text_color(pal.on_surface_variant);
                                } else {
                                    for c in &self.clipboard_items {
                                        ui.column()
                                            .w_fill()
                                            .min_w(0)
                                            .p(10)
                                            .gap(6)
                                            .rounded(12)
                                            .bg(pal.surface)
                                            .border(1, pal.outline_variant)
                                            .children(|ui| {
                                                ui.text(&c.preview_text)
                                                    .w_fill()
                                                    .line_clamp(3)
                                                    .mono()
                                                    .selectable()
                                                    .text_size(12);
                                                ui.row().w_fill().items_center().children(|ui| {
                                                    ui.text(c.source_device.short_fingerprint())
                                                        .mono()
                                                        .text_size(11)
                                                        .text_color(pal.on_surface_variant);
                                                    ui.spacer();
                                                    if ui
                                                        .button(&action_write_clip_short)
                                                        .small()
                                                        .ghost()
                                                        .clicked()
                                                    {
                                                        act.copy_text =
                                                            Some(c.preview_text.clone());
                                                    }
                                                });
                                            });
                                    }
                                }
                            }
                            DrawerTab::Security => {
                                ui.column()
                                    .w_fill()
                                    .p(12)
                                    .gap(4)
                                    .rounded(14)
                                    .bg(pal.surface_low)
                                    .border(1, pal.outline_variant)
                                    .children(|ui| {
                                        ui.row().w_fill().items_center().children(|ui| {
                                            ui.text(&e2ee_channel_status)
                                                .text_size(13)
                                                .font_semibold()
                                                .text_color(pal.on_surface);
                                            ui.spacer();
                                            icons::show(ui, BlinkIcon::ShieldCheck, pal.success);
                                        });
                                        ui.text(format!("Ed25519 · {self_fp}"))
                                            .mono()
                                            .text_size(11)
                                            .text_color(pal.on_surface_variant);
                                        ui.text(&e2ee_channel_desc)
                                            .text_size(12)
                                            .text_color(pal.on_surface_variant);
                                    });
                                let action_remove_member = self.i18n.t("action-remove-member");
                                let action_rotate_key = self.i18n.t("action-rotate-key");
                                let action_leave_group = self.i18n.t("action-leave-group");
                                let active_conv_info = self
                                    .conversations
                                    .iter()
                                    .find(|c| Some(c.conv_id) == self.active_conv)
                                    .cloned();
                                let is_group_conv = active_conv_info
                                    .as_ref()
                                    .is_some_and(|c| c.conv_type == ConversationType::Group);
                                ui.text(format!(
                                    "{conv_members} ({})",
                                    self.active_members.len().max(1)
                                ))
                                .text_size(13)
                                .font_semibold();
                                for m in &self.active_members {
                                    let member_id = *m;
                                    let member_name = if member_id == self_id {
                                        self.client.device_name()
                                    } else {
                                        self.discovered_devices
                                            .iter()
                                            .find(|d| d.device_id == member_id)
                                            .map(|d| d.nickname.clone())
                                            .unwrap_or_else(|| member_id.short_fingerprint())
                                    };
                                    ui.row()
                                        .w_fill()
                                        .p(8)
                                        .gap(8)
                                        .items_center()
                                        .rounded(12)
                                        .bg(pal.surface_low)
                                        .border(1, pal.outline_variant)
                                        .children(|ui| {
                                            icons::show(ui, BlinkIcon::User, pal.on_surface);
                                            ui.column().fill().min_w(0).gap(1).children(|ui| {
                                                ui.text(&member_name)
                                                    .truncate()
                                                    .text_size(12)
                                                    .font_semibold();
                                                ui.text(member_id.short_fingerprint())
                                                    .mono()
                                                    .text_size(10)
                                                    .text_color(pal.on_surface_variant);
                                            });
                                            if member_id == self_id {
                                                ui.badge(&badge_self_label);
                                            } else if is_group_conv {
                                                if let Some(ref conv) = active_conv_info {
                                                    if ui
                                                        .button("")
                                                        .icon(&icons::bmp(BlinkIcon::X, pal.error))
                                                        .icon_only()
                                                        .small()
                                                        .ghost()
                                                        .tooltip(&action_remove_member)
                                                        .clicked()
                                                    {
                                                        act.remove_group_member =
                                                            Some((conv.conv_id, member_id));
                                                    }
                                                }
                                            }
                                        });
                                }
                                if let Some(ref conv) = active_conv_info {
                                    if conv.conv_type == ConversationType::Group {
                                        if primary_pill_button(
                                            ui,
                                            &action_invite_members,
                                            Some(BlinkIcon::UserPlus),
                                            pal,
                                            true,
                                            true,
                                        ) {
                                            act.open_invite_dialog = true;
                                        }
                                        if tonal_pill_button(
                                            ui,
                                            &action_rotate_key,
                                            Some(BlinkIcon::RefreshCw),
                                            pal,
                                            Some(pal.primary),
                                            true,
                                        ) {
                                            act.rotate_group_key = Some(conv.conv_id);
                                        }
                                        if tonal_pill_button(
                                            ui,
                                            &action_leave_group,
                                            Some(BlinkIcon::ArrowLeft),
                                            pal,
                                            Some(pal.error),
                                            true,
                                        ) {
                                            act.leave_group = Some(conv.conv_id);
                                        }
                                    }
                                }
                                if tonal_pill_button(
                                    ui,
                                    &action_go_devices,
                                    Some(BlinkIcon::Shield),
                                    pal,
                                    None,
                                    true,
                                ) {
                                    self.nav = NavView::Devices;
                                }
                                if let Some(conv) = active_conv_info {
                                    if conv.conv_type != ConversationType::SelfCluster {
                                        let del_label = if conv.conv_type == ConversationType::Group
                                        {
                                            &action_delete_group
                                        } else {
                                            &action_delete_conv
                                        };
                                        let danger_fg = ui.theme().danger_foreground;
                                        if ui
                                            .button(del_label)
                                            .icon(&icons::bmp(BlinkIcon::Trash2, danger_fg))
                                            .w_fill()
                                            .danger()
                                            .clicked()
                                        {
                                            act.delete_conv = Some(conv.conv_id);
                                        }
                                    }
                                }
                            }
                        });
                });
        }
    }
}

#[derive(Default)]
struct MsgContextExtras {
    copy_image: Option<[u8; 32]>,
    open_path: Option<PathBuf>,
    download_file: Option<(DeviceId, [u8; 32], String, u64, u32, [u8; 32])>,
    download_clip_image: Option<(DeviceId, [u8; 32])>,
}

struct ReplyInfo {
    sender_id: DeviceId,
    sender_label: String,
    snippet: String,
    thumb: Option<cpui::Bitmap>,
}

struct ReactionPill {
    emoji: String,
    count: usize,
    reacted_by_me: bool,
    single_reactor: Option<(DeviceId, String)>,
}

const MSG_BODY_FONT_SIZE: f32 = crate::theme::typo::BODY;
const MSG_BODY_LINE_HEIGHT: f32 = crate::theme::typo::BODY_LH;
const MSG_CARD_MIN_W: f32 = 268.0;
const MSG_CARD_MAX_W: f32 = 380.0;
// Max width of the middle text column inside a message card:
// card max width minus px(12)*2, 34px badge, 1px divider, 36px action circle, and gap(10)*3.
const MSG_CARD_BODY_MAX_W: f32 = MSG_CARD_MAX_W - 24.0 - 34.0 - 1.0 - 36.0 - 30.0;

fn bubble_corner_radii(is_self: bool, is_group_start: bool, is_group_end: bool) -> (f32, f32, f32, f32) {
    const R: f32 = 12.0;
    const S: f32 = 4.0;
    let tl = if !is_self && !is_group_start { S } else { R };
    let bl = if !is_self && !is_group_end { S } else { R };
    let tr = if is_self && !is_group_start { S } else { R };
    let br = if is_self && !is_group_end { S } else { R };
    (tl, tr, br, bl)
}

fn approx_display_units(text: &str) -> f32 {
    text.chars()
        .map(|c| if c.is_ascii() { 0.56 } else { 1.0 })
        .sum()
}

fn sender_name_color(
    sender_id: DeviceId,
    pal: DshPalette,
    is_group: bool,
    is_self_sender: bool,
) -> Color {
    if !is_group || is_self_sender {
        return pal.primary;
    }
    match (sender_id.as_bytes()[0] as usize) % 6 {
        0 => pal.primary,
        1 => pal.purple,
        2 => pal.success,
        3 => pal.warning,
        4 => pal.primary.mix(pal.success, 0.50),
        _ => pal.error.mix(pal.purple, 0.35),
    }
}

fn avatar_colors(
    sender_id: DeviceId,
    pal: DshPalette,
    dark_mode: bool,
    is_group: bool,
) -> (Color, Color) {
    if !is_group {
        return (pal.tint_soft(pal.is_dark()), pal.primary);
    }
    let accent = sender_name_color(sender_id, pal, true, false);
    (accent.alpha(if dark_mode { 0.24 } else { 0.15 }), accent)
}

fn render_inner_sender_header(
    ui: &mut Ui<'_>,
    primary_label: &str,
    sender_color: Color,
) {
    ui.column().max_w(260).min_w(0).children(|ui| {
        ui.text(primary_label)
            .truncate()
            .text_size(12.5)
            .font_semibold()
            .text_color(sender_color);
    });
}

fn mention_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

fn mention_segments<'a>(text: &'a str, names: &[String]) -> Vec<(&'a str, bool)> {
    let mut parts = Vec::new();
    let mut scan = 0;
    let mut emitted = 0;
    while let Some(relative) = text[scan..].find('@') {
        let start = scan + relative;
        scan = start + 1;
        if text[..start].chars().next_back().is_some_and(mention_word_char) {
            continue;
        }
        let remainder = &text[scan..];
        let named = names.iter().find(|name| {
            remainder.starts_with(name.as_str())
                && remainder[name.len()..].chars().next().map_or(true, |c| !mention_word_char(c))
        });
        let length = named.map_or_else(
            || remainder.char_indices().take_while(|(_, c)| mention_word_char(*c))
                .last().map_or(0, |(i, c)| i + c.len_utf8()),
            |name| name.len(),
        );
        if length == 0 {
            continue;
        }
        if emitted < start {
            parts.push((&text[emitted..start], false));
        }
        scan += length;
        parts.push((&text[start..scan], true));
        emitted = scan;
    }
    if emitted < text.len() {
        parts.push((&text[emitted..], false));
    }
    parts
}

fn render_message_text(
    ui: &mut Ui<'_>,
    text: &str,
    names: &[String],
    color: Color,
    mention_color: Color,
) -> Response {
    ui.rich_text::<()>(|runs| {
        for (part, mention) in mention_segments(text, names) {
            if mention {
                runs.bold(part).text_color(mention_color);
            } else {
                runs.text(part);
            }
        }
    })
    .selectable()
    .text_size(MSG_BODY_FONT_SIZE)
    .line_height(MSG_BODY_LINE_HEIGHT)
    .text_color(color)
    .response()
}

fn render_msg_meta(
    ui: &mut Ui<'_>,
    time_str: &str,
    is_self: bool,
    state: DeliveryState,
    time_color: Color,
    status_color: Color,
    on_image: bool,
) {
    if time_str.is_empty() && !is_self {
        return;
    }
    ui.row().gap(3).items_center().children(|ui| {
        if !time_str.is_empty() {
            ui.text(time_str)
                .text_size(10.5)
                .tabular_nums(true)
                .text_color(time_color);
        }
        if is_self {
            match state {
                DeliveryState::Sending => {
                    icons::draw(ui, BlinkIcon::Clock, 11.0, status_color);
                }
                DeliveryState::Sent => {
                    icons::draw(ui, BlinkIcon::Check, 11.0, status_color);
                }
                DeliveryState::Delivered | DeliveryState::Read => {
                    icons::draw(ui, BlinkIcon::CheckCheck, 13.0, status_color);
                }
                DeliveryState::Failed => {
                    let err_col = if on_image {
                        Color::hex(0xFFB4AB)
                    } else {
                        status_color
                    };
                    icons::draw(ui, BlinkIcon::CircleAlert, 11.0, err_col);
                }
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn render_reactions_row(
    ui: &mut Ui<'_>,
    pills: &[ReactionPill],
    msg_id: MessageId,
    is_self: bool,
    is_group: bool,
    dark_mode: bool,
    pal: DshPalette,
    self_id: DeviceId,
    act: &mut UiActions,
) {
    ui.flow().gap(4).children(|ui| {
        for pill in pills {
            let bg = if pill.reacted_by_me {
                pal.primary.alpha(if is_self { 0.22 } else { 0.14 })
            } else if is_self {
                pal.primary.alpha(0.11)
            } else {
                pal.on_surface.alpha(if dark_mode { 0.08 } else { 0.06 })
            };
            let (_, resp) = ui
                .row()
                .px(7)
                .py(2)
                .gap(4)
                .items_center()
                .rounded_full()
                .bg(bg)
                .children_with_response(|ui| {
                    ui.text(&pill.emoji).text_size(12.5);
                    if let Some((uid, ref initial)) = pill.single_reactor {
                        let (av_bg, av_fg) = if uid == self_id {
                            (pal.primary, pal.on_primary)
                        } else {
                            avatar_colors(uid, pal, dark_mode, is_group)
                        };
                        ui.column()
                            .w(16)
                            .h(16)
                            .rounded_full()
                            .bg(av_bg)
                            .items_center()
                            .justify_center()
                            .children(|ui| {
                                ui.text(initial)
                                    .text_size(9)
                                    .font_semibold()
                                    .text_color(av_fg);
                            });
                    } else {
                        ui.text(pill.count.to_string())
                            .text_size(11)
                            .font_medium()
                            .tabular_nums(true)
                            .text_color(if pill.reacted_by_me {
                                pal.accent_blue
                            } else {
                                pal.on_surface_variant
                            });
                    }
                });
            if resp.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if resp.clicked() {
                act.react_msg = Some((msg_id, pill.emoji.clone()));
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn render_bubble_footer(
    ui: &mut Ui<'_>,
    pills: &[ReactionPill],
    msg_id: MessageId,
    time_str: &str,
    is_self: bool,
    is_group: bool,
    state: DeliveryState,
    time_color: Color,
    status_color: Color,
    dark_mode: bool,
    pal: DshPalette,
    self_id: DeviceId,
    act: &mut UiActions,
) {
    if pills.is_empty() {
        if !time_str.is_empty() || is_self {
            ui.row().w_fill().justify_end().children(|ui| {
                render_msg_meta(ui, time_str, is_self, state, time_color, status_color, false);
            });
        }
    } else {
        ui.row()
            .w_fill()
            .pt(2)
            .gap(10)
            .items_end()
            .justify_between()
            .children(|ui| {
                ui.column().min_w(0).children(|ui| {
                    render_reactions_row(
                        ui, pills, msg_id, is_self, is_group, dark_mode, pal, self_id, act,
                    );
                });
                ui.row().pb(2).children(|ui| {
                    render_msg_meta(ui, time_str, is_self, state, time_color, status_color, false);
                });
            });
    }
}

fn render_file_badge(ui: &mut Ui<'_>, badge: &str, pal: DshPalette, dark_mode: bool) {
    let body_col = if dark_mode {
        pal.surface_highest.mix(pal.primary, 0.30)
    } else {
        pal.on_surface_variant
            .mix(pal.primary, 0.24)
            .mix(pal.surface_high, 0.16)
    };
    let fold_col = Color::hex(0xFFFFFF).alpha(if dark_mode { 0.26 } else { 0.44 });
    let label = badge.to_string();
    let font_sz = if label.len() >= 4 { 8.0 } else { 9.0 };
    ui.stack().w(34).h(40).children(|ui| {
        ui.canvas(34, 40).pointer_events_none().paint(move |p| {
            let mut body = Path::new();
            body.move_to(4.0, 2.0)
                .line_to(22.0, 2.0)
                .line_to(31.0, 11.0)
                .line_to(31.0, 35.0)
                .line_to(28.0, 38.0)
                .line_to(6.0, 38.0)
                .line_to(3.0, 35.0)
                .line_to(3.0, 5.0)
                .close();
            p.fill_path(&body, FillRule::NonZero, body_col);
            let mut fold = Path::new();
            fold.move_to(22.0, 2.0)
                .line_to(31.0, 11.0)
                .line_to(22.0, 11.0)
                .close();
            p.fill_path(&fold, FillRule::NonZero, fold_col);
        });
        ui.column()
            .w(34)
            .h(40)
            .pt(12)
            .items_center()
            .justify_center()
            .children(|ui| {
                ui.text(label)
                    .text_size(font_sz)
                    .font_semibold()
                    .text_color(Color::hex(0xFFFFFF));
            });
    });
}

fn clipboard_send_button(ui: &mut Ui<'_>, pal: DshPalette, tip: &str, enabled: bool) -> bool {
    ui.button("")
        .icon(&icons::bmp(BlinkIcon::ClipboardPaste, pal.on_surface))
        .icon_only()
        .ghost()
        .disabled(!enabled)
        .tooltip(tip)
        .clicked()
}

fn render_clipboard_badge(ui: &mut Ui<'_>, pal: DshPalette, dark_mode: bool) {
    let body_col = if dark_mode {
        pal.primary.mix(pal.surface_container, 0.20)
    } else {
        pal.primary.mix(pal.surface_high, 0.08)
    };
    let clip_col = if dark_mode {
        pal.primary.mix(pal.on_primary, 0.24)
    } else {
        pal.primary.mix(pal.on_surface, 0.24)
    };
    let fg = pal.on_primary;
    ui.stack().w(34).h(40).children(|ui| {
        ui.canvas(34, 40).pointer_events_none().paint(move |p| {
            p.rounded(Rect::new(3.0, 6.0, 28.0, 32.0), 3.0, body_col);
            p.rounded(Rect::new(10.0, 2.0, 14.0, 8.0), 2.5, clip_col);
            p.rounded(Rect::new(14.0, 4.5, 6.0, 2.0), 1.0, fg.alpha(0.65));
        });
        ui.column()
            .w(34)
            .h(40)
            .pt(11)
            .items_center()
            .justify_center()
            .children(|ui| {
                ui.text("CLIP")
                    .text_size(8.0)
                    .font_semibold()
                    .text_color(fg);
            });
    });
}

fn render_card_action_circle(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    icon: BlinkIcon,
    tip: &str,
) -> Response {
    let (_, resp) = ui
        .column()
        .w(36)
        .h(36)
        .rounded_full()
        .bg(pal.primary)
        .items_center()
        .justify_center()
        .children_with_response(|ui| {
            icons::draw(ui, icon, 17.0, pal.on_primary);
        });
    ui.tooltip_with(&resp, tip);
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp
}

#[allow(clippy::too_many_arguments)]
fn render_file_action_circle(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    is_transferring: bool,
    progress_frac: Option<f32>,
    local_ready: Option<&PathBuf>,
    download_args: &(DeviceId, [u8; 32], String, u64, u32, [u8; 32]),
    action_open_file: &str,
    action_download_file: &str,
    action_cancel_download: &str,
    act: &mut UiActions,
) {
    if is_transferring {
        let (_, resp) = ui
            .stack()
            .w(36)
            .h(36)
            .rounded_full()
            .bg(pal.primary)
            .children_with_response(|ui| {
                let fg = pal.on_primary;
                ui.canvas(36, 36).pointer_events_none().paint(move |p| {
                    p.circle((18.0, 18.0), 13.5, 2.0, fg.alpha(0.28));
                    if let Some(frac) = progress_frac {
                        let start = -std::f32::consts::FRAC_PI_2;
                        let sweep = frac.clamp(0.05, 1.0) * std::f32::consts::TAU;
                        let mut arc = Path::new();
                        arc.arc((18.0, 18.0), 13.5, start, start + sweep);
                        p.stroke_path(&arc, StrokeStyle::new(2.2).cap(LineCap::Round), fg);
                    }
                });
                ui.column()
                    .w(36)
                    .h(36)
                    .items_center()
                    .justify_center()
                    .children(|ui| {
                        icons::draw(ui, BlinkIcon::X, 14.0, pal.on_primary);
                    });
            });
        ui.tooltip_with(&resp, action_cancel_download);
        if resp.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        if resp.clicked() {
            act.cancel_download = Some(download_args.1);
        }
        return;
    }
    let icon = if local_ready.is_some() {
        BlinkIcon::FolderOpen
    } else {
        BlinkIcon::Download
    };
    let tip = if local_ready.is_some() {
        action_open_file
    } else {
        action_download_file
    };
    if render_card_action_circle(ui, pal, icon, tip).clicked() {
        if let Some(lp) = local_ready {
            act.open_path = Some(lp.clone());
        } else {
            act.download_file = Some(download_args.clone());
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_reply_quote(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    dark_mode: bool,
    is_self: bool,
    is_group: bool,
    self_id: DeviceId,
    info: &ReplyInfo,
    max_width: f32,
    inside_bubble: bool,
) {
    let quote_bg = match (dark_mode, is_self, inside_bubble) {
        (true, true, true) => pal.surface.alpha(0.55),
        (true, _, _) => pal.surface_high.alpha(0.68),
        (false, true, true) => pal.surface_high.alpha(0.76),
        (false, false, true) => pal.bg_top.mix(pal.surface_high, 0.35),
        (false, _, false) => pal.surface_high.alpha(0.92),
    };
    let accent = sender_name_color(info.sender_id, pal, is_group, info.sender_id == self_id);
    let row = ui.row().max_w(max_width);
    let row = if inside_bubble { row.w_fill() } else { row };
    row.px(8)
        .py(5)
        .gap(7)
        .items_center()
        .rounded(6)
        .bg(quote_bg)
        .children(|ui| {
            ui.column()
                .w(2.5)
                .h(if info.sender_label.is_empty() { 16.0 } else { 30.0 })
                .rounded_full()
                .bg(accent)
                .children(|_| {});
            if let Some(ref bmp) = info.thumb {
                ui.column()
                    .w(28)
                    .h(28)
                    .rounded(4)
                    .overflow_hidden()
                    .children(|ui| {
                        ui.image(bmp).size(28.0, 28.0);
                    });
            }
            ui.column().min_w(0).gap(1).children(|ui| {
                if !info.sender_label.is_empty() {
                    ui.text(&info.sender_label)
                        .truncate()
                        .text_size(11.5)
                        .font_semibold()
                        .text_color(accent);
                }
                ui.text(&info.snippet)
                    .truncate()
                    .text_size(12)
                    .text_color(pal.on_surface.alpha(0.84));
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn render_msg_context_menu(
    ui: &mut Ui<'_>,
    target: &Response,
    msg_id: MessageId,
    is_self: bool,
    copy_payload: &str,
    reply_snippet: &str,
    extras: &MsgContextExtras,
    action_reply: &str,
    action_react: &str,
    action_forward: &str,
    action_copy_image: &str,
    action_open_file: &str,
    action_download_file: &str,
    action_copy_msg: &str,
    action_search_msg: &str,
    action_recall: &str,
    act: &mut UiActions,
) {
    let fg = ui.theme().foreground;
    let danger = ui.theme().danger;
    ui.context_menu(target).children(|ui| {
        if ui
            .menu_item(action_reply)
            .icon(&icons::bmp(BlinkIcon::Reply, fg))
            .clicked()
        {
            act.set_reply = Some((msg_id, reply_snippet.to_string()));
        }
        if ui
            .menu_item(action_forward)
            .icon(&icons::bmp(BlinkIcon::Forward, fg))
            .clicked()
        {
            act.open_forward_msg = Some(msg_id);
        }
        ui.submenu(action_react)
            .icon(&icons::bmp(BlinkIcon::Heart, fg))
            .children(|ui| {
                for emoji in ["👍", "❤️", "😂", "🔥", "🎉", "👏"] {
                    if ui.menu_item(emoji).clicked() {
                        act.react_msg = Some((msg_id, emoji.to_string()));
                    }
                }
            });

        ui.menu_separator();

        if let Some(hash) = extras.copy_image {
            if ui
                .menu_item(action_copy_image)
                .icon(&icons::bmp(BlinkIcon::Image, fg))
                .clicked()
            {
                act.copy_image_blob = Some(hash);
            }
        } else if ui
            .menu_item(action_copy_msg)
            .icon(&icons::bmp(BlinkIcon::Copy, fg))
            .shortcut(Shortcut::command('c'))
            .clicked()
        {
            act.copy_text = Some(copy_payload.to_string());
        }

        if let Some(ref path) = extras.open_path {
            if ui
                .menu_item(action_open_file)
                .icon(&icons::bmp(BlinkIcon::FolderOpen, fg))
                .clicked()
            {
                act.open_path = Some(path.clone());
            }
        } else if let Some(ref dl) = extras.download_file {
            if ui
                .menu_item(action_download_file)
                .icon(&icons::bmp(BlinkIcon::Download, fg))
                .clicked()
            {
                act.download_file = Some(dl.clone());
            }
        } else if let Some(dl) = extras.download_clip_image {
            if ui
                .menu_item(action_download_file)
                .icon(&icons::bmp(BlinkIcon::Download, fg))
                .clicked()
            {
                act.download_clip_image = Some(dl);
            }
        }

        if ui
            .menu_item(action_search_msg)
            .icon(&icons::bmp(BlinkIcon::Search, fg))
            .shortcut(Shortcut::command('k'))
            .clicked()
        {
            act.open_cmd_palette = true;
        }

        if is_self {
            ui.menu_separator();
            if ui
                .menu_item(action_recall)
                .icon(&icons::bmp(BlinkIcon::Trash2, danger))
                .danger()
                .clicked()
            {
                act.recall_msg = Some(msg_id);
            }
        }
    });
}
