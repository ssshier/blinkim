//! VIEW 1: 主对话工作台 (Floating Mist Glass 4-Zone Layout)

use crate::state::{
    current_utc_day_and_year, file_type_icon, fit_image_size, format_bytes, format_hlc_date,
    format_hlc_time, format_sender_parts, hlc_day_key, is_image_extension, os_icon, short_initial,
    should_group_messages, BlinkApp, DrawerTab, ImagePreviewState, NavView, UiActions,
};
use crate::theme::DshPalette;
use blink_core::{
    ClipboardContentType, ConversationType, DeliveryState, DeviceId, MessageBody, MessageId,
    TrustLevel,
};
use cpui::{Color, CursorIcon, IconName, Key, Response, Shortcut, Ui};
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
        local_addr: std::net::SocketAddr,
        files_hovering: bool,
        act: &mut UiActions,
    ) {
        let search_placeholder = self.i18n.t("search-placeholder");
        let new_chat_tip = self.i18n.t("new-chat-tip");
        let e2ee_session = self.i18n.t("e2ee-session");
        let lan_discovered = self.i18n.t("lan-discovered");
        let lan_online_suffix = self.i18n.t("lan-online-suffix");
        let lan_listening = self.i18n.t("lan-listening");
        let action_connect = self.i18n.t("action-connect");
        let action_direct_connect = self.i18n.t("action-direct-connect");
        let trust_verified_txt = self.i18n.t("trust-verified");
        let trust_unverified_txt = self.i18n.t("trust-unverified");
        let action_delete_conv = self.i18n.t("action-delete-conv");
        let action_delete_group = self.i18n.t("action-delete-group");
        let action_invite_members = self.i18n.t("action-invite-members");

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
                            .icon(IconName::Search)
                            .placeholder(&search_placeholder)
                            .w_fill()
                            .clearable();
                        if ui
                            .button("")
                            .icon(IconName::Plus)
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
                            pal.primary_container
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
                                ui.column()
                                    .w(38)
                                    .h(38)
                                    .rounded_full()
                                    .bg(av_bg)
                                    .items_center()
                                    .justify_center()
                                    .children(|ui| {
                                        if c.conv_type == ConversationType::SelfCluster {
                                            ui.icon(IconName::Bookmark).text_color(av_fg);
                                        } else {
                                            ui.text(short_initial(&c.title))
                                                .text_color(av_fg)
                                                .font_semibold();
                                        }
                                    });

                                ui.column().w_fill().min_w(0).gap(2).children(|ui| {
                                    ui.row().w_fill().items_center().gap(4).children(|ui| {
                                        ui.text(&c.title)
                                            .truncate()
                                            .font_semibold()
                                            .text_size(14)
                                            .text_color(title_fg);
                                        if c.conv_type == ConversationType::Chat {
                                            ui.icon(IconName::ShieldCheck).text_color(pal.success);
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
                                        let preview =
                                            c.last_preview.as_deref().unwrap_or(&e2ee_session);
                                        ui.text(preview)
                                            .truncate()
                                            .text_size(12)
                                            .text_color(pal.on_surface_variant);
                                        ui.spacer();
                                        if c.pinned {
                                            ui.icon(IconName::Pin)
                                                .text_color(pal.on_surface_variant);
                                        } else if c.unread_count > 0 {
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
                            ui.context_menu(&row_resp).children(|ui| {
                                if c.conv_type == ConversationType::Group
                                    && ui
                                        .menu_item(&action_invite_members)
                                        .icon(IconName::UserPlus)
                                        .clicked()
                                {
                                    act.select_conv = Some(c.conv_id);
                                    act.open_invite_dialog = true;
                                }
                                if ui
                                    .menu_item(del_label)
                                    .icon(IconName::Trash)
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
                            .mono()
                            .text_size(11)
                            .tabular_nums(true)
                            .text_color(pal.success);
                        });

                        if let Some(dev) = self.discovered_devices.iter().find(|d| d.online) {
                            ui.row()
                                .w_fill()
                                .p(8)
                                .gap(8)
                                .items_center()
                                .rounded(12)
                                .bg(pal.surface)
                                .border(1, pal.outline_variant)
                                .children(|ui| {
                                    ui.icon(os_icon(dev.os)).text_color(pal.on_surface_variant);
                                    ui.column().w_fill().min_w(0).gap(1).children(|ui| {
                                        ui.text(&dev.nickname)
                                            .truncate()
                                            .text_size(12)
                                            .font_semibold();
                                        let status = match dev.trust_level {
                                            TrustLevel::Verified | TrustLevel::SelfCluster => {
                                                trust_verified_txt.as_str()
                                            }
                                            TrustLevel::Unverified => trust_unverified_txt.as_str(),
                                        };
                                        ui.text(format!(
                                            "{} · {status}",
                                            dev.device_id.short_fingerprint()
                                        ))
                                        .truncate()
                                        .mono()
                                        .text_size(11)
                                        .text_color(pal.on_surface_variant);
                                    });
                                    if ui.button(&action_connect).small().primary().clicked() {
                                        act.open_peer_chat = Some(dev.device_id);
                                    }
                                });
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
                                    ui.icon(IconName::Wifi).text_color(pal.on_surface_variant);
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
        let action_copy_image = self.i18n.t("action-copy-image");
        let clip_snapshot = self.i18n.t("clip-snapshot");
        let action_write_clip = self.i18n.t("action-write-clip-short");
        let action_copy_msg = self.i18n.t("action-copy-msg");
        let action_reply = self.i18n.t("action-reply");
        let action_react = self.i18n.t("action-react");
        let action_search_msg = self.i18n.t("action-search-msg");
        let action_recall = self.i18n.t("action-recall");
        let action_cancel = self.i18n.t("action-cancel");
        let reply_prefix = self.i18n.t("reply-prefix");
        let attach_tip = self.i18n.t("attach-tip");
        let toast_drag_hint = self.i18n.t("toast-drag-hint");
        let clip_push_tip = self.i18n.t("clip-push-tip");
        let composer_placeholder = self.i18n.t("composer-placeholder");
        let send_tip = self.i18n.t("send-tip");

        ui.column().fill().gap(10).children(|ui| {
            let active_summary = self
                .conversations
                .iter()
                .find(|c| Some(c.conv_id) == self.active_conv)
                .cloned();
            let header_title = active_summary
                .as_ref()
                .map(|c| c.title.as_str())
                .unwrap_or("BlinkIM");
            let e2ee_badge = match active_summary.as_ref().map(|c| c.conv_type) {
                Some(ConversationType::Group) => format!(
                    "Epoch {} {badge_group}",
                    active_summary
                        .as_ref()
                        .map(|c| c.current_epoch)
                        .unwrap_or(1)
                ),
                Some(ConversationType::SelfCluster) => badge_self.clone(),
                Some(ConversationType::Chat) if peer_verified => trust_verified_txt.clone(),
                _ => trust_unverified_txt.clone(),
            };
            let header_sub = format!("{self_fp} · QUIC :{} (0-RTT LAN)", local_addr.port());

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
                                    ui.icon(IconName::Lock).text_color(pal.success);
                                    ui.text(&e2ee_badge)
                                        .text_size(11)
                                        .text_color(pal.on_surface);
                                });
                        });
                        ui.text(header_sub)
                            .truncate()
                            .mono()
                            .text_size(11)
                            .tabular_nums(true)
                            .text_color(pal.accent_blue);
                    });

                    if active_summary.as_ref().map(|c| c.conv_type) == Some(ConversationType::Group)
                    {
                        if ui
                            .button("")
                            .icon(IconName::UserPlus)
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
                        .icon(IconName::Search)
                        .icon_only()
                        .ghost()
                        .tooltip(&search_chat_tip)
                        .clicked()
                    {
                        act.open_cmd_palette = true;
                    }

                    let drawer_btn = if self.drawer_open {
                        ui.button("")
                            .icon(IconName::PanelRight)
                            .icon_only()
                            .primary()
                            .tooltip(&drawer_hide_tip)
                    } else {
                        ui.button("")
                            .icon(IconName::PanelRight)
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
                        ui.icon(IconName::Paperclip).text_color(pal.on_primary);
                        ui.text(&drop_banner).text_color(pal.on_primary);
                    });
            } else if let Some(msg) = self.toast_msg.clone() {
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

            ui.scroll().fill().px(18).py(10).gap(0).children(|ui| {
                let (today_key, current_year) = current_utc_day_and_year();
                let locale = self.i18n.locale();
                let dark_mode = self.dark_mode;
                let image_loading = self.i18n.t("image-loading");
                let image_click_preview = self.i18n.t("image-click-preview");
                let messages = self.messages.clone();
                let first_day = messages
                    .first()
                    .and_then(|m| hlc_day_key(m.hlc_ts.wall_ms()));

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
                            ui.icon(IconName::Lock).text_color(pal.on_surface_variant);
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
                    let (primary_label, code_label) = format_sender_parts(raw_name, &fp);
                    let time_str = format_hlc_time(wall_ms);
                    let prev_time_str = prev
                        .map(|p| format_hlc_time(p.hlc_ts.wall_ms()))
                        .unwrap_or_default();
                    let show_cont_time =
                        grouped_with_prev && !time_str.is_empty() && time_str != prev_time_str;

                    let reply_info: Option<(String, String)> = m.reply_to_id.and_then(|rid| {
                        messages.iter().find(|cand| cand.msg_id == rid).map(|cand| {
                            let r_fp = cand.sender_id.short_fingerprint();
                            let (r_name, _) =
                                format_sender_parts(resolve_name(cand.sender_id), &r_fp);
                            (r_name.to_string(), cand.body.plain_text())
                        })
                    });

                    let peer_bubble_bg = if dark_mode {
                        pal.surface_container
                    } else {
                        pal.surface_high
                    };
                    let bubble_bg = if is_self {
                        pal.primary_container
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
                        pal.user_bubble_meta
                    } else {
                        pal.on_surface_variant
                    };

                    let tick = match m.state {
                        DeliveryState::Sending => "…",
                        DeliveryState::Sent => "✓",
                        DeliveryState::Delivered | DeliveryState::Read => "✓✓",
                        DeliveryState::Failed => "!",
                    };
                    let show_tick = is_self
                        && !is_recalled
                        && (is_group_end
                            || matches!(m.state, DeliveryState::Sending | DeliveryState::Failed));
                    let tick_color = match m.state {
                        DeliveryState::Failed => pal.error,
                        DeliveryState::Delivered | DeliveryState::Read => {
                            pal.accent_blue.alpha(0.85)
                        }
                        _ => pal.on_surface_variant.alpha(0.65),
                    };

                    // Pre-resolve media/blob state before entering layout closures.
                    enum PreparedBody {
                        BareImage {
                            bmp: cpui::Bitmap,
                            preview: ImagePreviewState,
                        },
                        FileCard {
                            file_name: String,
                            meta: String,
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
                            let blob_info = self.client.find_blob(blake3_hash).ok().flatten();
                            let local_ready = blob_info.as_ref().and_then(|b| {
                                if b.total_chunks > 0 && b.received_chunks >= b.total_chunks {
                                    b.local_path.clone().map(PathBuf::from)
                                } else {
                                    None
                                }
                            });
                            let progress_pct = blob_info.as_ref().and_then(|b| {
                                if b.total_chunks > 0
                                    && b.received_chunks > 0
                                    && b.received_chunks < b.total_chunks
                                {
                                    Some(
                                        ((b.received_chunks as u64 * 100) / b.total_chunks as u64)
                                            .min(99),
                                    )
                                } else {
                                    None
                                }
                            });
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
                                let meta = match progress_pct {
                                    Some(pct) => format!("{} · {pct}%", format_bytes(*size_bytes)),
                                    None => format_bytes(*size_bytes),
                                };
                                PreparedBody::FileCard {
                                    file_name: file_name.clone(),
                                    meta,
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
                                .client
                                .find_blob(blake3_hash)
                                .ok()
                                .flatten()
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
                                    self.client.find_blob(&target_hash).ok().flatten().and_then(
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

                    // Lark-style all-left-aligned message row.
                    ui.row()
                        .w_fill()
                        .pt(top_pad)
                        .gap(10)
                        .items_start()
                        .children(|ui| {
                            if is_group_start {
                                let (av_bg, av_fg) = avatar_colors(is_self, m.sender_id, pal);
                                ui.column()
                                    .w(32)
                                    .h(32)
                                    .rounded_full()
                                    .bg(av_bg)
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

                            ui.column()
                                .w_fill()
                                .min_w(0)
                                .gap(4)
                                .items_start()
                                .children(|ui| {
                                    if is_group_start {
                                        ui.row().gap(6).items_center().children(|ui| {
                                            ui.column().max_w(280).min_w(0).children(|ui| {
                                                ui.text(primary_label)
                                                    .truncate()
                                                    .text_size(12)
                                                    .font_medium()
                                                    .text_color(pal.on_surface_variant);
                                            });
                                            if let Some(code) = code_label {
                                                ui.column()
                                                    .w(1)
                                                    .h(10)
                                                    .bg(pal.on_surface_variant.alpha(0.28))
                                                    .children(|_| {});
                                                ui.text(code)
                                                    .mono()
                                                    .text_size(11)
                                                    .text_color(pal.on_surface_variant.alpha(0.70));
                                            }
                                            if !time_str.is_empty() {
                                                ui.text(&time_str)
                                                    .mono()
                                                    .text_size(10)
                                                    .tabular_nums(true)
                                                    .text_color(pal.on_surface_variant.alpha(0.56));
                                            }
                                        });
                                    }

                                    let mut menu_targets: Vec<Response> = Vec::new();

                                    ui.row().gap(6).items_end().children(|ui| {
                                        match &prepared {
                                            PreparedBody::BareImage { bmp, preview } => {
                                                let (sw, sh) = bmp.size();
                                                let (w, h) = fit_image_size(sw, sh, 280.0, 240.0);
                                                ui.column().gap(4).items_start().children(|ui| {
                                                    if let Some((ref r_sender, ref r_snippet)) =
                                                        reply_info
                                                    {
                                                        render_reply_quote(
                                                            ui,
                                                            pal,
                                                            dark_mode,
                                                            r_sender,
                                                            r_snippet,
                                                            w.max(220.0),
                                                        );
                                                    }
                                                    let (leaf_resp, wrap_resp) = ui
                                                        .column()
                                                        .w(w)
                                                        .h(h)
                                                        .rounded(8)
                                                        .overflow_hidden()
                                                        .children_with_response(|ui| {
                                                            ui.image(bmp)
                                                                .size(w, h)
                                                                .alt(&image_click_preview)
                                                                .tooltip(&image_click_preview)
                                                                .response()
                                                        });
                                                    if wrap_resp.hovered() || leaf_resp.hovered() {
                                                        ui.set_cursor(CursorIcon::Pointer);
                                                    }
                                                    if wrap_resp.clicked() || leaf_resp.clicked() {
                                                        act.open_image_preview =
                                                            Some(preview.clone());
                                                    }
                                                    menu_targets.push(wrap_resp);
                                                    menu_targets.push(leaf_resp);
                                                });
                                            }
                                            PreparedBody::FileCard {
                                                file_name,
                                                meta,
                                                local_ready,
                                                download_args,
                                            } => {
                                                let (name_resp, card_resp) = ui
                                                    .column()
                                                    .min_w(220)
                                                    .max_w(340)
                                                    .px(10)
                                                    .py(8)
                                                    .gap(6)
                                                    .rounded(10)
                                                    .bg(bubble_bg)
                                                    .border(1, bubble_border)
                                                    .children_with_response(|ui| {
                                                        if let Some((ref r_sender, ref r_snippet)) =
                                                            reply_info
                                                        {
                                                            render_reply_quote(
                                                                ui, pal, dark_mode, r_sender,
                                                                r_snippet, 320.0,
                                                            );
                                                        }
                                                        let mut nr: Option<Response> = None;
                                                        ui.row()
                                                            .w_fill()
                                                            .gap(10)
                                                            .items_center()
                                                            .children(|ui| {
                                                                ui.column()
                                                                    .w(34)
                                                                    .h(34)
                                                                    .rounded(8)
                                                                    .bg(if is_self {
                                                                        pal.primary.alpha(0.14)
                                                                    } else {
                                                                        pal.surface_container
                                                                    })
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .children(|ui| {
                                                                        ui.icon(file_type_icon(
                                                                        file_name,
                                                                    ))
                                                                    .text_color(pal.accent_blue);
                                                                    });
                                                                ui.column()
                                                                    .w_fill()
                                                                    .min_w(0)
                                                                    .gap(1)
                                                                    .children(|ui| {
                                                                        nr = Some(
                                                                            ui.text(file_name)
                                                                                .truncate()
                                                                                .selectable()
                                                                                .text_size(13)
                                                                                .font_medium()
                                                                                .text_color(
                                                                                    bubble_fg,
                                                                                )
                                                                                .response(),
                                                                        );
                                                                        ui.text(meta)
                                                                            .truncate()
                                                                            .mono()
                                                                            .text_size(11)
                                                                            .tabular_nums(true)
                                                                            .text_color(meta_fg);
                                                                    });
                                                                if let Some(lp) = local_ready {
                                                                    if ui
                                                                        .button("")
                                                                        .icon(IconName::FolderOpen)
                                                                        .icon_only()
                                                                        .small()
                                                                        .ghost()
                                                                        .tooltip(&action_open_file)
                                                                        .clicked()
                                                                    {
                                                                        act.open_path =
                                                                            Some(lp.clone());
                                                                    }
                                                                } else if ui
                                                                    .button("")
                                                                    .icon(IconName::Download)
                                                                    .icon_only()
                                                                    .small()
                                                                    .primary()
                                                                    .tooltip(&action_download_file)
                                                                    .clicked()
                                                                {
                                                                    act.download_file =
                                                                        Some(download_args.clone());
                                                                }
                                                            });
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
                                                    .row()
                                                    .max_w(320)
                                                    .px(10)
                                                    .py(8)
                                                    .gap(8)
                                                    .items_center()
                                                    .rounded(10)
                                                    .bg(bubble_bg)
                                                    .border(1, bubble_border)
                                                    .children_with_response(|ui| {
                                                        ui.icon(IconName::Image)
                                                            .text_color(pal.on_surface_variant);
                                                        ui.text(label)
                                                            .truncate()
                                                            .text_size(12)
                                                            .text_color(meta_fg);
                                                        if let Some((peer, hash)) = *clip_download {
                                                            if ui
                                                                .button("")
                                                                .icon(IconName::Download)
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
                                                menu_targets.push(card_resp);
                                            }
                                            PreparedBody::ClipboardText {
                                                display,
                                                raw,
                                                is_empty,
                                            } => {
                                                let (text_resp, card_resp) = ui
                                                    .column()
                                                    .max_w(460)
                                                    .px(10)
                                                    .py(8)
                                                    .gap(6)
                                                    .rounded(10)
                                                    .bg(bubble_bg)
                                                    .border(1, bubble_border)
                                                    .children_with_response(|ui| {
                                                        if let Some((ref r_sender, ref r_snippet)) =
                                                            reply_info
                                                        {
                                                            render_reply_quote(
                                                                ui, pal, dark_mode, r_sender,
                                                                r_snippet, 440.0,
                                                            );
                                                        }
                                                        let mut tr: Option<Response> = None;
                                                        ui.row()
                                                            .max_w(440)
                                                            .gap(8)
                                                            .items_start()
                                                            .children(|ui| {
                                                                ui.column().pt(2).children(|ui| {
                                                                    ui.icon(IconName::Clipboard)
                                                                        .text_color(
                                                                            pal.accent_blue,
                                                                        );
                                                                });
                                                                ui.column()
                                                                    .min_w(0)
                                                                    .max_w(360)
                                                                    .children(|ui| {
                                                                        tr = Some(
                                                                            ui.text(display)
                                                                                .line_clamp(6)
                                                                                .mono()
                                                                                .selectable()
                                                                                .text_size(12)
                                                                                .text_color(
                                                                                    if *is_empty {
                                                                                        meta_fg
                                                                                    } else {
                                                                                        bubble_fg
                                                                                    },
                                                                                )
                                                                                .response(),
                                                                        );
                                                                    });
                                                                if ui
                                                                    .button("")
                                                                    .icon(IconName::Copy)
                                                                    .icon_only()
                                                                    .small()
                                                                    .ghost()
                                                                    .tooltip(&action_write_clip)
                                                                    .clicked()
                                                                {
                                                                    act.copy_text =
                                                                        Some(raw.clone());
                                                                }
                                                            });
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
                                                        .text_color(
                                                            pal.on_surface_variant.alpha(0.68),
                                                        );
                                                });
                                            }
                                            PreparedBody::Text => {
                                                let (text_resp, bubble_resp) = ui
                                                    .column()
                                                    .max_w(480)
                                                    .px(12)
                                                    .py(8)
                                                    .gap(6)
                                                    .rounded(10)
                                                    .bg(bubble_bg)
                                                    .border(1, bubble_border)
                                                    .children_with_response(|ui| {
                                                        if let Some((ref r_sender, ref r_snippet)) =
                                                            reply_info
                                                        {
                                                            render_reply_quote(
                                                                ui, pal, dark_mode, r_sender,
                                                                r_snippet, 456.0,
                                                            );
                                                        }
                                                        ui.text(&plain_text)
                                                            .selectable()
                                                            .text_size(14)
                                                            .text_color(bubble_fg)
                                                            .response()
                                                    });
                                                menu_targets.push(bubble_resp);
                                                menu_targets.push(text_resp);
                                            }
                                        }
                                        if show_cont_time || show_tick {
                                            ui.row().pb(2).gap(4).items_center().children(|ui| {
                                                if show_cont_time {
                                                    ui.text(&time_str)
                                                        .mono()
                                                        .text_size(10)
                                                        .tabular_nums(true)
                                                        .text_color(
                                                            pal.on_surface_variant.alpha(0.55),
                                                        );
                                                }
                                                if show_tick {
                                                    ui.text(tick)
                                                        .mono()
                                                        .text_size(10)
                                                        .text_color(tick_color);
                                                }
                                            });
                                        }
                                    });

                                    if !is_recalled && !m.reactions.is_empty() {
                                        ui.row().gap(4).items_center().children(|ui| {
                                            for (emoji, users) in &m.reactions {
                                                ui.row()
                                                    .px(6)
                                                    .py(1)
                                                    .rounded_full()
                                                    .bg(pal.surface_container)
                                                    .border(1, pal.outline_variant)
                                                    .children(|ui| {
                                                        ui.text(format!("{emoji} {}", users.len()))
                                                            .text_size(11)
                                                            .text_color(pal.on_surface);
                                                    });
                                            }
                                        });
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
            });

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
                        act.confirm_clip = Some(cid);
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

            if !self.pending_attachments.is_empty() {
                ui.row()
                    .w_fill()
                    .overflow_hidden()
                    .px(12)
                    .py(6)
                    .gap(8)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.glass_border)
                    .children(|ui| {
                        for (idx, att) in self.pending_attachments.iter().enumerate() {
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
                                    ui.icon(if att.is_image {
                                        IconName::Image
                                    } else {
                                        IconName::File
                                    })
                                    .text_color(pal.accent_blue);
                                    ui.text(&att.name)
                                        .truncate()
                                        .text_size(12)
                                        .font_semibold()
                                        .text_color(pal.on_surface);
                                    ui.text(format_bytes(att.size_bytes))
                                        .mono()
                                        .text_size(10)
                                        .text_color(pal.on_surface_variant);
                                    if ui.button("×").small().ghost().clicked() {
                                        act.remove_attachment = Some(idx);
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
                        .icon(IconName::Paperclip)
                        .icon_only()
                        .ghost()
                        .tooltip(&attach_tip)
                        .clicked()
                    {
                        self.toast_msg = Some(toast_drag_hint.clone());
                    }

                    if ui
                        .button("")
                        .icon(IconName::Clipboard)
                        .icon_only()
                        .ghost()
                        .tooltip(&clip_push_tip)
                        .clicked()
                    {
                        act.trigger_clip = true;
                    }

                    let prev_composer = self.composer_text.clone();
                    let input_resp = ui
                        .text_input(&mut self.composer_text)
                        .placeholder(&composer_placeholder)
                        .w_fill()
                        .response();
                    if input_resp.pasted() {
                        let clip_image_png = ui.clipboard_image().map(|img| img.png().to_vec());
                        act.handle_composer_paste = Some((prev_composer, clip_image_png));
                    }
                    if ui.key_pressed_on(&input_resp, Key::Enter) {
                        act.trigger_send = true;
                    }

                    if ui
                        .button("")
                        .icon(IconName::ArrowUp)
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

                    ui.column()
                        .w_fill()
                        .p(12)
                        .gap(4)
                        .rounded(16)
                        .bg(pal.surface_low)
                        .border(1, pal.outline_variant)
                        .children(|ui| {
                            ui.row().w_fill().items_center().children(|ui| {
                                ui.text(&e2ee_channel_status)
                                    .text_size(13)
                                    .font_semibold()
                                    .text_color(pal.on_surface);
                                ui.spacer();
                                ui.icon(IconName::ShieldCheck).text_color(pal.success);
                            });
                            ui.text(format!("Ed25519 · {self_fp}"))
                                .mono()
                                .text_size(12)
                                .text_color(pal.on_surface_variant);
                            ui.text(&e2ee_channel_desc)
                                .text_size(12)
                                .text_color(pal.on_surface_variant);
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
                                                        ui.icon(IconName::FileText)
                                                            .text_color(pal.on_surface);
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
                                                        .icon(IconName::Folder)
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
                                let active_conv_info = self
                                    .conversations
                                    .iter()
                                    .find(|c| Some(c.conv_id) == self.active_conv)
                                    .cloned();
                                ui.text(format!(
                                    "{conv_members} ({})",
                                    self.active_members.len().max(1)
                                ))
                                .text_size(13)
                                .font_semibold();
                                for m in &self.active_members {
                                    let member_name = if *m == self_id {
                                        self.client.device_name()
                                    } else {
                                        self.discovered_devices
                                            .iter()
                                            .find(|d| d.device_id == *m)
                                            .map(|d| d.nickname.clone())
                                            .unwrap_or_else(|| m.short_fingerprint())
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
                                            ui.icon(IconName::User).text_color(pal.on_surface);
                                            ui.column().fill().min_w(0).gap(1).children(|ui| {
                                                ui.text(&member_name)
                                                    .truncate()
                                                    .text_size(12)
                                                    .font_semibold();
                                                ui.text(m.short_fingerprint())
                                                    .mono()
                                                    .text_size(10)
                                                    .text_color(pal.on_surface_variant);
                                            });
                                            if *m == self_id {
                                                ui.badge(&badge_self_label);
                                            }
                                        });
                                }
                                if let Some(ref conv) = active_conv_info {
                                    if conv.conv_type == ConversationType::Group {
                                        if ui
                                            .button(&action_invite_members)
                                            .icon(IconName::UserPlus)
                                            .w_fill()
                                            .primary()
                                            .clicked()
                                        {
                                            act.open_invite_dialog = true;
                                        }
                                    }
                                }
                                if ui
                                    .button(&action_go_devices)
                                    .icon(IconName::Shield)
                                    .w_fill()
                                    .outline()
                                    .clicked()
                                {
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
                                        if ui
                                            .button(del_label)
                                            .icon(IconName::Trash)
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

fn avatar_colors(is_self: bool, sender_id: DeviceId, pal: DshPalette) -> (Color, Color) {
    if is_self {
        return (pal.primary, pal.on_primary);
    }
    match sender_id.as_bytes()[0] % 5 {
        0 => (pal.surface_highest, pal.on_surface),
        1 => (pal.purple.alpha(0.18), pal.purple),
        2 => (pal.success.alpha(0.18), pal.success),
        3 => (pal.warning.alpha(0.20), pal.warning),
        _ => (pal.primary.alpha(0.16), pal.accent_blue),
    }
}

fn render_reply_quote(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    dark_mode: bool,
    sender_label: &str,
    snippet: &str,
    max_width: f32,
) {
    let quote_bg = if dark_mode {
        pal.surface_high.alpha(0.55)
    } else {
        pal.surface.alpha(0.84)
    };
    ui.row()
        .max_w(max_width)
        .px(8)
        .py(5)
        .gap(7)
        .items_start()
        .rounded(6)
        .bg(quote_bg)
        .children(|ui| {
            ui.column()
                .w(2.5)
                .h(if sender_label.is_empty() { 15.0 } else { 29.0 })
                .rounded_full()
                .bg(pal.primary)
                .children(|_| {});
            ui.column().min_w(0).gap(1).children(|ui| {
                if !sender_label.is_empty() {
                    ui.text(sender_label)
                        .truncate()
                        .text_size(11)
                        .font_medium()
                        .text_color(pal.accent_blue);
                }
                ui.text(snippet)
                    .truncate()
                    .text_size(12)
                    .text_color(pal.on_surface_variant);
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
    action_copy_image: &str,
    action_open_file: &str,
    action_download_file: &str,
    action_copy_msg: &str,
    action_search_msg: &str,
    action_recall: &str,
    act: &mut UiActions,
) {
    ui.context_menu(target).children(|ui| {
        if ui
            .menu_item(action_reply)
            .icon(IconName::ArrowDownLeft)
            .clicked()
        {
            act.set_reply = Some((msg_id, reply_snippet.to_string()));
        }
        ui.submenu(action_react)
            .icon(IconName::Heart)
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
                .icon(IconName::Image)
                .clicked()
            {
                act.copy_image_blob = Some(hash);
            }
        } else if ui
            .menu_item(action_copy_msg)
            .icon(IconName::Copy)
            .shortcut(Shortcut::command('c'))
            .clicked()
        {
            act.copy_text = Some(copy_payload.to_string());
        }

        if let Some(ref path) = extras.open_path {
            if ui
                .menu_item(action_open_file)
                .icon(IconName::FolderOpen)
                .clicked()
            {
                act.open_path = Some(path.clone());
            }
        } else if let Some(ref dl) = extras.download_file {
            if ui
                .menu_item(action_download_file)
                .icon(IconName::Download)
                .clicked()
            {
                act.download_file = Some(dl.clone());
            }
        } else if let Some(dl) = extras.download_clip_image {
            if ui
                .menu_item(action_download_file)
                .icon(IconName::Download)
                .clicked()
            {
                act.download_clip_image = Some(dl);
            }
        }

        if ui
            .menu_item(action_search_msg)
            .icon(IconName::Search)
            .shortcut(Shortcut::command('k'))
            .clicked()
        {
            act.open_cmd_palette = true;
        }

        if is_self {
            ui.menu_separator();
            if ui
                .menu_item(action_recall)
                .icon(IconName::Trash)
                .danger()
                .clicked()
            {
                act.recall_msg = Some(msg_id);
            }
        }
    });
}
