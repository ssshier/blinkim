//! VIEW 1: 主对话工作台 (Floating Mist Glass 4-Zone Layout)

use crate::state::{
    fit_image_size, format_bytes, format_hlc_time, is_image_extension, os_icon, short_initial,
    BlinkApp, DrawerTab, ImagePreviewState, NavView, UiActions,
};
use crate::theme::DshPalette;
use blink_core::{
    ClipboardContentType, ConversationType, DeliveryState, DeviceId, MessageBody, MessageId,
    TrustLevel,
};
use cpui::{Align, CursorIcon, IconName, Key, Response, Shortcut, Ui};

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

                                ui.column()
                                    .w_fill()
                                    .min_w(0)
                                    .gap(2)
                                    .children(|ui| {
                                        ui.row().w_fill().items_center().gap(4).children(|ui| {
                                            ui.text(&c.title)
                                                .truncate()
                                                .font_semibold()
                                                .text_size(14)
                                                .text_color(title_fg);
                                            if c.conv_type == ConversationType::Chat {
                                                ui.icon(IconName::ShieldCheck)
                                                    .text_color(pal.success);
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
                                            let preview = c
                                                .last_preview
                                                .as_deref()
                                                .unwrap_or(&e2ee_session);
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
                                    ui.column()
                                        .w_fill()
                                        .min_w(0)
                                        .gap(1)
                                        .children(|ui| {
                                            ui.text(&dev.nickname)
                                                .truncate()
                                                .text_size(12)
                                                .font_semibold();
                                            let status = match dev.trust_level {
                                                TrustLevel::Verified | TrustLevel::SelfCluster => {
                                                    trust_verified_txt.as_str()
                                                }
                                                TrustLevel::Unverified => {
                                                    trust_unverified_txt.as_str()
                                                }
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
                && matches!(device.trust_level, TrustLevel::Verified | TrustLevel::SelfCluster)
        });
        let badge_group = self.i18n.t("badge-group-epoch");
        let search_chat_tip = self.i18n.t("search-chat-tip");
        let drawer_hide_tip = self.i18n.t("drawer-hide-tip");
        let drawer_show_tip = self.i18n.t("drawer-show-tip");
        let drop_banner = self.i18n.t("drop-banner");
        let hlc_divider = self.i18n.t("hlc-divider");
        let empty_chat = self.i18n.t("empty-chat");
        let file_dedup_tag = self.i18n.t("file-dedup-tag");
        let action_open_file = self.i18n.t("action-open-file");
        let action_download_file = self.i18n.t("action-download-file");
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
                    active_summary.as_ref().map(|c| c.current_epoch).unwrap_or(1)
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

                    ui.column()
                        .w_fill()
                        .min_w(0)
                        .gap(2)
                        .children(|ui| {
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

            ui.scroll().fill().px(14).py(6).gap(12).children(|ui| {
                ui.row().w_fill().justify_center().children(|ui| {
                    ui.row()
                        .px(12)
                        .py(4)
                        .rounded_full()
                        .bg(pal.surface)
                        .border(1, pal.glass_border)
                        .children(|ui| {
                            ui.text(&hlc_divider)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                        });
                });

                if self.messages.is_empty() {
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

                let image_loading = self.i18n.t("image-loading");
                let image_click_preview = self.i18n.t("image-click-preview");
                let messages = self.messages.clone();
                for m in &messages {
                    let is_self = m.sender_id == self_id;
                    let is_recalled = matches!(m.body, MessageBody::Recalled);
                    let plain_text = m.body.plain_text();
                    let tick = match m.state {
                        DeliveryState::Sending => "…",
                        DeliveryState::Sent => "✓",
                        DeliveryState::Delivered | DeliveryState::Read => "✓✓",
                        DeliveryState::Failed => "!",
                    };

                    ui.row().w_fill().gap(8).items_end().children(|ui| {
                        if is_self {
                            ui.spacer();
                        } else {
                            ui.column()
                                .w(32)
                                .h(32)
                                .rounded_full()
                                .bg(pal.surface_highest)
                                .border(1, pal.outline_variant)
                                .items_center()
                                .justify_center()
                                .children(|ui| {
                                    ui.text(short_initial(&m.sender_id.short_fingerprint()))
                                        .text_size(12)
                                        .font_semibold()
                                        .text_color(pal.on_surface);
                                });
                        }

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
                        let is_rich_card = matches!(
                            m.body,
                            MessageBody::File { .. }
                                | MessageBody::Clipboard { .. }
                                | MessageBody::Image { .. }
                        );

                        let bubble = ui
                            .column()
                            .max_w(460)
                            .px(if is_rich_card { 12 } else { 14 })
                            .py(if is_rich_card { 10 } else { 9 })
                            .gap(if is_rich_card { 8 } else { 5 })
                            .rounded(16)
                            .bg_gradient(if is_self {
                                pal.bubble_gradient()
                            } else {
                                pal.glass_gradient()
                            })
                            .border(
                                1,
                                if is_self {
                                    pal.outline_variant
                                } else {
                                    pal.glass_border
                                },
                            )
                            .shadow(10, 2, pal.glass_shadow);
                        let bubble = if is_self {
                            bubble.rounded_br(4)
                        } else {
                            bubble.rounded_bl(4)
                        };

                        let (inner_text_resp, bubble_resp) = bubble.children_with_response(|ui| {
                            let mut text_resp: Option<Response> = None;

                            if !is_self {
                                ui.text(m.sender_id.short_fingerprint())
                                    .mono()
                                    .text_size(11)
                                    .font_semibold()
                                    .text_color(pal.accent_blue);
                            }

                            match &m.body {
                                MessageBody::File {
                                    file_name,
                                    size_bytes,
                                    blake3_hash,
                                    total_chunks,
                                    file_key,
                                    ..
                                } => {
                                    let local_ready = self
                                        .client
                                        .find_blob(blake3_hash)
                                        .ok()
                                        .flatten()
                                        .and_then(|b| {
                                            if b.received_chunks >= b.total_chunks {
                                                b.local_path.map(std::path::PathBuf::from)
                                            } else {
                                                None
                                            }
                                        });
                                    let is_img = is_image_extension(std::path::Path::new(file_name));
                                    if is_img && local_ready.is_some() {
                                        if let Some(bmp) = self.get_or_load_bitmap(blake3_hash) {
                                            let (sw, sh) = bmp.size();
                                            let (w, h) = fit_image_size(sw, sh, 280.0, 220.0);
                                            let (_, img_resp) = ui
                                                .column()
                                                .w(w + 8.0)
                                                .h(h + 8.0)
                                                .p(4)
                                                .rounded(12)
                                                .overflow_hidden()
                                                .bg(pal.surface_high)
                                                .border(1, pal.outline_variant)
                                                .children_with_response(|ui| {
                                                    ui.image(&bmp)
                                                        .size(w, h)
                                                        .alt(&image_click_preview)
                                                        .tooltip(&image_click_preview);
                                                });
                                            if img_resp.hovered() {
                                                ui.set_cursor(CursorIcon::Pointer);
                                            }
                                            if img_resp.clicked() {
                                                act.open_image_preview = Some(ImagePreviewState {
                                                    blake3_hash: *blake3_hash,
                                                    title: file_name.clone(),
                                                    local_path: local_ready.clone(),
                                                    is_clipboard_image: false,
                                                });
                                            }
                                        }
                                    }
                                    ui.row()
                                        .min_w(260)
                                        .max_w(436)
                                        .p(10)
                                        .gap(10)
                                        .items_center()
                                        .rounded(12)
                                        .bg(pal.surface_high)
                                        .border(1, pal.outline_variant)
                                        .children(|ui| {
                                            ui.column()
                                                .w(38)
                                                .h(38)
                                                .rounded(10)
                                                .bg(pal.primary_container)
                                                .items_center()
                                                .justify_center()
                                                .children(|ui| {
                                                    ui.icon(if is_img {
                                                        IconName::Image
                                                    } else {
                                                        IconName::File
                                                    })
                                                    .text_color(pal.accent_blue);
                                                });
                                            ui.column()
                                                .w_fill()
                                                .min_w(0)
                                                .gap(2)
                                                .children(|ui| {
                                                    text_resp = Some(
                                                        ui.text(file_name)
                                                            .truncate()
                                                            .selectable()
                                                            .text_size(13)
                                                            .font_semibold()
                                                            .text_color(pal.on_surface)
                                                            .response(),
                                                    );
                                                    ui.row().gap(5).items_center().children(|ui| {
                                                        ui.text("●")
                                                            .text_size(8)
                                                            .text_color(pal.success);
                                                        ui.text(format!(
                                                            "{} · {file_dedup_tag}",
                                                            format_bytes(*size_bytes)
                                                        ))
                                                        .truncate()
                                                        .mono()
                                                        .text_size(11)
                                                        .tabular_nums(true)
                                                        .text_color(pal.on_surface_variant);
                                                    });
                                                });
                                            if let Some(lp) = local_ready {
                                                if ui
                                                    .button(&action_open_file)
                                                    .icon(IconName::Folder)
                                                    .small()
                                                    .outline()
                                                    .clicked()
                                                {
                                                    act.open_path = Some(lp);
                                                }
                                            } else if ui
                                                .button(&action_download_file)
                                                .small()
                                                .primary()
                                                .clicked()
                                            {
                                                act.download_file = Some((
                                                    m.sender_id,
                                                    *blake3_hash,
                                                    file_name.clone(),
                                                    *size_bytes,
                                                    *total_chunks,
                                                    *file_key,
                                                ));
                                            }
                                        });
                                }
                                MessageBody::Image { blake3_hash, file_name, .. } => {
                                    let local_ready = self
                                        .client
                                        .find_blob(blake3_hash)
                                        .ok()
                                        .flatten()
                                        .and_then(|b| {
                                            if b.received_chunks >= b.total_chunks {
                                                b.local_path.map(std::path::PathBuf::from)
                                            } else {
                                                None
                                            }
                                        });
                                    if let Some(bmp) = self.get_or_load_bitmap(blake3_hash) {
                                        let (sw, sh) = bmp.size();
                                        let (w, h) = fit_image_size(sw, sh, 280.0, 220.0);
                                        let (_, img_resp) = ui
                                            .column()
                                            .w(w + 8.0)
                                            .h(h + 8.0)
                                            .p(4)
                                            .rounded(12)
                                            .overflow_hidden()
                                            .bg(pal.surface_high)
                                            .border(1, pal.outline_variant)
                                            .children_with_response(|ui| {
                                                ui.image(&bmp)
                                                    .size(w, h)
                                                    .alt(&image_click_preview)
                                                    .tooltip(&image_click_preview);
                                            });
                                        if img_resp.hovered() {
                                            ui.set_cursor(CursorIcon::Pointer);
                                        }
                                        if img_resp.clicked() {
                                            act.open_image_preview = Some(ImagePreviewState {
                                                blake3_hash: *blake3_hash,
                                                title: file_name.clone(),
                                                local_path: local_ready,
                                                is_clipboard_image: false,
                                            });
                                        }
                                    } else {
                                        ui.row().gap(6).items_center().children(|ui| {
                                            ui.icon(IconName::Image)
                                                .text_color(pal.accent_blue);
                                            ui.text(&image_loading)
                                                .text_size(12)
                                                .text_color(pal.on_surface_variant);
                                        });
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
                                        let local_ready = self
                                            .client
                                            .find_blob(&target_hash)
                                            .ok()
                                            .flatten()
                                            .and_then(|b| {
                                                if b.received_chunks >= b.total_chunks {
                                                    b.local_path.map(std::path::PathBuf::from)
                                                } else {
                                                    None
                                                }
                                            });
                                        let bmp = if local_ready.is_some() {
                                            self.get_or_load_bitmap(&target_hash)
                                        } else {
                                            None
                                        };
                                        ui.row()
                                            .min_w(240)
                                            .w_fill()
                                            .gap(8)
                                            .items_center()
                                            .children(|ui| {
                                                ui.column()
                                                    .w(22)
                                                    .h(22)
                                                    .rounded(6)
                                                    .bg(pal.surface_high)
                                                    .border(1, pal.outline_variant)
                                                    .items_center()
                                                    .justify_center()
                                                    .children(|ui| {
                                                        ui.icon(IconName::Image)
                                                            .text_color(pal.accent_blue);
                                                    });
                                                ui.text(&clip_snapshot)
                                                    .text_size(12)
                                                    .font_semibold()
                                                    .text_color(bubble_fg);
                                                ui.spacer();
                                                if local_ready.is_some() {
                                                    if ui
                                                        .button(&action_write_clip)
                                                        .icon(IconName::Copy)
                                                        .small()
                                                        .outline()
                                                        .clicked()
                                                    {
                                                        act.copy_image_blob = Some(target_hash);
                                                    }
                                                } else if ui
                                                    .button(&action_download_file)
                                                    .small()
                                                    .primary()
                                                    .clicked()
                                                {
                                                    act.download_clip_image =
                                                        Some((m.sender_id, target_hash));
                                                }
                                            });
                                        if let Some(ref b) = bmp {
                                            let (sw, sh) = b.size();
                                            let (w, h) = fit_image_size(sw, sh, 280.0, 220.0);
                                            let (_, img_resp) = ui
                                                .column()
                                                .w(w + 8.0)
                                                .h(h + 8.0)
                                                .p(4)
                                                .rounded(12)
                                                .overflow_hidden()
                                                .bg(pal.surface_high)
                                                .border(1, pal.outline_variant)
                                                .children_with_response(|ui| {
                                                    ui.image(b)
                                                        .size(w, h)
                                                        .alt(&image_click_preview)
                                                        .tooltip(&image_click_preview);
                                                });
                                            if img_resp.hovered() {
                                                ui.set_cursor(CursorIcon::Pointer);
                                            }
                                            if img_resp.clicked() {
                                                act.open_image_preview = Some(ImagePreviewState {
                                                    blake3_hash: target_hash,
                                                    title: format!("{clip_snapshot} · {preview_text}"),
                                                    local_path: local_ready,
                                                    is_clipboard_image: true,
                                                });
                                            }
                                        } else {
                                            ui.row()
                                                .w_fill()
                                                .px(11)
                                                .py(12)
                                                .gap(8)
                                                .items_center()
                                                .rounded(10)
                                                .bg(pal.surface_high)
                                                .border(1, pal.outline_variant)
                                                .children(|ui| {
                                                    ui.icon(IconName::Image)
                                                        .text_color(pal.on_surface_variant);
                                                    ui.text(&image_loading)
                                                        .text_size(12)
                                                        .text_color(pal.on_surface_variant);
                                                });
                                        }
                                    } else {
                                        let trimmed = preview_text.trim();
                                        let display_text =
                                            if trimmed.is_empty() { "—" } else { trimmed };
                                        ui.row()
                                            .min_w(240)
                                            .w_fill()
                                            .gap(8)
                                            .items_center()
                                            .children(|ui| {
                                                ui.column()
                                                    .w(22)
                                                    .h(22)
                                                    .rounded(6)
                                                    .bg(pal.surface_high)
                                                    .border(1, pal.outline_variant)
                                                    .items_center()
                                                    .justify_center()
                                                    .children(|ui| {
                                                        ui.icon(IconName::Clipboard)
                                                            .text_color(pal.accent_blue);
                                                    });
                                                ui.text(&clip_snapshot)
                                                    .text_size(12)
                                                    .font_semibold()
                                                    .text_color(bubble_fg);
                                                ui.spacer();
                                                if ui
                                                    .button(&action_write_clip)
                                                    .icon(IconName::Copy)
                                                    .small()
                                                    .outline()
                                                    .clicked()
                                                {
                                                    act.copy_text = Some(preview_text.clone());
                                                }
                                            });
                                        ui.column()
                                            .w_fill()
                                            .min_w(0)
                                            .px(11)
                                            .py(8)
                                            .rounded(10)
                                            .bg(pal.surface_high)
                                            .border(1, pal.outline_variant)
                                            .children(|ui| {
                                                text_resp = Some(
                                                    ui.text(display_text)
                                                        .w_fill()
                                                        .line_clamp(6)
                                                        .mono()
                                                        .selectable()
                                                        .text_size(12)
                                                        .text_color(if trimmed.is_empty() {
                                                            pal.on_surface_variant
                                                        } else {
                                                            pal.on_surface
                                                        })
                                                        .response(),
                                                );
                                            });
                                    }
                                }
                                MessageBody::Recalled => {
                                    ui.text(&plain_text).text_size(13).text_color(meta_fg);
                                }
                                _ => {
                                    text_resp = Some(
                                        ui.text(&plain_text)
                                            .selectable()
                                            .text_size(14)
                                            .text_color(bubble_fg)
                                            .response(),
                                    );
                                }
                            }

                            ui.row().w_fill().gap(6).items_center().children(|ui| {
                                if !m.reactions.is_empty() {
                                    for (emoji, users) in &m.reactions {
                                        ui.badge(format!("{emoji} {}", users.len()));
                                    }
                                }
                                ui.spacer();
                                ui.text(format!(
                                    "{}{}",
                                    format_hlc_time(m.hlc_ts.wall_ms()),
                                    if is_self {
                                        format!(" {tick}")
                                    } else {
                                        String::new()
                                    }
                                ))
                                .mono()
                                .text_size(10)
                                .tabular_nums(true)
                                .text_color(meta_fg)
                                .text_align(Align::End);
                            });

                            text_resp
                        });

                        if !is_recalled {
                            render_msg_context_menu(
                                ui,
                                &bubble_resp,
                                m.msg_id,
                                is_self,
                                &plain_text,
                                &action_reply,
                                &action_react,
                                &action_copy_msg,
                                &action_search_msg,
                                &action_recall,
                                act,
                            );
                            if let Some(tr) = inner_text_resp {
                                render_msg_context_menu(
                                    ui,
                                    &tr,
                                    m.msg_id,
                                    is_self,
                                    &plain_text,
                                    &action_reply,
                                    &action_react,
                                    &action_copy_msg,
                                    &action_search_msg,
                                    &action_recall,
                                    act,
                                );
                            }
                        }

                        if !is_self {
                            ui.spacer();
                        }
                    });
                }
            });

            if let Some(cid) = self.pending_clip.filter(|id| Some(*id) == self.active_conv) {
                ui.row().w_fill().gap(8).items_center().children(|ui| {
                    ui.text(format!("{} {header_title}", self.i18n.t("clip-confirm-target")))
                        .truncate().text_size(13).text_color(pal.on_surface);
                    ui.spacer();
                    if ui.button(&action_cancel).small().ghost().clicked() {
                        self.pending_clip = None;
                    }
                    if ui.button(self.i18n.t("action-push-clip")).small().primary().clicked() {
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

                    ui.scroll().fill().gap(8).children(|ui| match self.drawer_tab {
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
                                            ui.column()
                                                .w_fill()
                                                .min_w(0)
                                                .gap(2)
                                                .children(|ui| {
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
                                                });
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
                                                    act.open_path = Some(std::path::PathBuf::from(lp));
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
                                                    act.copy_text = Some(c.preview_text.clone());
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
                                    let del_label = if conv.conv_type == ConversationType::Group {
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

#[allow(clippy::too_many_arguments)]
fn render_msg_context_menu(
    ui: &mut Ui<'_>,
    target: &Response,
    msg_id: MessageId,
    is_self: bool,
    plain_text: &str,
    action_reply: &str,
    action_react: &str,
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
            act.set_reply = Some((msg_id, plain_text.to_string()));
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

        if ui
            .menu_item(action_copy_msg)
            .icon(IconName::Copy)
            .shortcut(Shortcut::command('c'))
            .clicked()
        {
            act.copy_text = Some(plain_text.to_string());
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
