//! ZONE 3 Timeline: Scrollable message list, date dividers, grouping, and scroll persistence.

use super::helpers::{
    bubble_corner_radii, sender_name_color, BubbleCtx, ReactionPill, ReplyInfo,
};
use super::message_menu::render_msg_context_menu;
use super::message_prepare::{PrepareLabels, PreparedBody};
use super::system_row::{render_date_divider, render_peer_avatar, render_system_row, render_today_and_empty};
use crate::state::{
    current_local_day_and_year, format_hlc_date, format_hlc_time, format_sender_parts,
    hlc_day_key, is_image_extension, short_initial, should_group_messages, BlinkApp, UiActions,
};
use crate::theme::DshPalette;
use blink_core::{
    ClipboardContentType, ConversationSummary, ConversationType, DeliveryState, DeviceId,
    MessageBody,
};
use cpui::{Response, Ui};
use std::collections::HashMap;

impl BlinkApp {
    pub(super) fn render_chat_timeline(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        self_id: DeviceId,
        active_summary: &Option<ConversationSummary>,
        act: &mut UiActions,
    ) {
        let hlc_divider = self.i18n.t("hlc-divider");
        let empty_chat = self.i18n.t("empty-chat");
        let action_open_file = self.i18n.t("action-open-file");
        let action_download_file = self.i18n.t("action-download-file");
        let action_cancel_download = self.i18n.t("action-cancel-download");
        let action_cancel_short = self.i18n.t("action-cancel");
        let action_resume_download = self.i18n.t("action-resume-download");
        let file_preparing = self.i18n.t("file-preparing");
        let file_paused = self.i18n.t("file-paused");
        let file_ready = self.i18n.t("file-ready");
        let file_eta_prefix = self.i18n.t("file-eta-prefix");
        let action_copy_image = self.i18n.t("action-copy-image");
        let clip_snapshot = self.i18n.t("clip-snapshot");
        let clip_expand = self.i18n.t("clip-expand");
        let clip_collapse = self.i18n.t("clip-collapse");
        let clip_meta_lines = self.i18n.t("clip-meta-lines");
        let clip_meta_chars = self.i18n.t("clip-meta-chars");
        let clip_full_blob = self.i18n.t("clip-full-blob");
        let msg_decrypt_failed = self.i18n.t("msg-decrypt-failed");
        let action_sync_keys = self.i18n.t("action-sync-keys");
        let action_write_clip = self.i18n.t("action-write-clip-short");
        let action_copy_msg = self.i18n.t("action-copy-msg");
        let action_reply = self.i18n.t("action-reply");
        let action_react = self.i18n.t("action-react");
        let action_forward = self.i18n.t("action-forward");
        let action_search_msg = self.i18n.t("action-search-msg");
        let action_recall = self.i18n.t("action-recall");

        let active_conv = self.active_conv;
        let mut load_older_clicked = false;
        let load_older_label = self.i18n.t("chat-load-older");
        let has_more_messages = self.has_more_messages;
        let mut jump_bottom_clicked = false;
        let scroll_resp = ui.stack().fill().children(|ui| {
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

            let show_today_divider =
                messages.is_empty() || first_day.is_none_or(|d| d == today_key);
            render_today_and_empty(
                ui,
                pal,
                messages.is_empty(),
                show_today_divider,
                &hlc_divider,
                &empty_chat,
            );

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
                        render_date_divider(ui, pal, idx == 0, &date_label);
                    }
                }

                if is_system {
                    let is_decrypt_failed = matches!(
                        &m.body,
                        MessageBody::System { action, .. } if action == "decrypt_failed"
                    );
                    render_system_row(
                        ui,
                        pal,
                        dark_mode,
                        idx == 0 || show_date_divider,
                        is_decrypt_failed,
                        &plain_text,
                        &msg_decrypt_failed,
                        &action_sync_keys,
                        act,
                    );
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

                let prepare_labels = PrepareLabels {
                    image_loading: &image_loading,
                    clip_snapshot: &clip_snapshot,
                };
                let (prepared, ctx_extras) = self.prepare_message_body(m, &prepare_labels);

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
                        render_peer_avatar(
                            ui,
                            pal,
                            dark_mode,
                            is_group,
                            is_group_start,
                            m.sender_id,
                            primary_label,
                        );
                    }

                    let col_container = ui.column().min_w(0).gap(4);
                    let col_container = if is_self {
                        col_container.items_end()
                    } else {
                        col_container.items_start()
                    };
                    col_container.children(|ui| {
                        let mut menu_targets: Vec<Response> = Vec::new();


                        let bctx = BubbleCtx {
                            pal,
                            self_id,
                            has_reactions,
                            file_ready: &file_ready,
                            file_preparing: &file_preparing,
                            file_paused: &file_paused,
                            file_eta_prefix: &file_eta_prefix,
                            dark_mode,
                            is_self,
                            is_group,
                            show_inner_header,
                            primary_label,
                            sender_color,
                            r_tl,
                            r_tr,
                            r_br,
                            r_bl,
                            bubble_bg,
                            bubble_border,
                            bubble_fg,
                            meta_fg,
                            time_str: &time_str,
                            time_color,
                            status_color,
                            reply_info: &reply_info,
                            reaction_pills: &reaction_pills,
                            msg_id: m.msg_id,
                            state: m.state,
                            plain_text: &plain_text,
                            image_click_preview: &image_click_preview,
                            action_open_file: &action_open_file,
                            action_download_file: &action_download_file,
                            action_cancel_download: &action_cancel_download,
                            action_cancel_short: &action_cancel_short,
                            action_resume_download: &action_resume_download,
                            clip_snapshot: &clip_snapshot,
                            clip_expand: &clip_expand,
                            clip_collapse: &clip_collapse,
                            clip_meta_lines: &clip_meta_lines,
                            clip_meta_chars: &clip_meta_chars,
                            clip_full_blob: &clip_full_blob,
                            action_write_clip: &action_write_clip,
                            mention_names: &mention_names,
                        };

                        match &prepared {
                            PreparedBody::BareImage { bmp, preview } => {
                                self.render_bare_image_bubble(
                                    ui,
                                    &bctx,
                                    bmp,
                                    preview,
                                    &mut menu_targets,
                                    act,
                                );
                            }
                            PreparedBody::FileCard {
                                file_name,
                                size_label,
                                dl_state,
                                download_args,
                            } => {
                                self.render_file_card_bubble(
                                    ui,
                                    &bctx,
                                    file_name,
                                    size_label,
                                    dl_state,
                                    download_args,
                                    &mut menu_targets,
                                    act,
                                );
                            }
                            PreparedBody::PendingImage {
                                label,
                                clip_download,
                            } => {
                                self.render_pending_image_bubble(
                                    ui,
                                    &bctx,
                                    label,
                                    clip_download,
                                    &mut menu_targets,
                                    act,
                                );
                            }
                            PreparedBody::ClipboardText {
                                display,
                                raw,
                                is_empty,
                                full_blob_hash,
                            } => {
                                self.render_clipboard_text_bubble(
                                    ui,
                                    &bctx,
                                    display,
                                    raw,
                                    *is_empty,
                                    full_blob_hash,
                                    &mut menu_targets,
                                    act,
                                );
                            }
                            PreparedBody::Recalled => {
                                Self::render_recalled_bubble(ui, &bctx);
                            }
                            PreparedBody::Text => {
                                Self::render_text_bubble(ui, &bctx, &mut menu_targets, act);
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
            jump_bottom_clicked = self.render_chat_jump_pill(ui, pal);
            scroll_resp
        });
        if jump_bottom_clicked {
            if let Some(cid) = active_conv { self.request_scroll_to_bottom(cid); }
        }
        self.sync_chat_scroll_state(ui, &scroll_resp, active_conv, load_older_clicked);
    }
}
