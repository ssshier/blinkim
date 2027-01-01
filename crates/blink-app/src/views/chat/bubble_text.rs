//! Clipboard-text, recalled, and standard text message bubble renderers.

use super::helpers::{
    approx_display_units, render_bubble_footer, render_card_action_btn,
    render_card_footer_with_action, render_card_icon_tile, render_inner_sender_header,
    render_message_text, render_msg_meta, BubbleCtx,
};
use super::markdown::{render_clipboard_markdown, render_markdown_blocks};
use super::message_menu::render_reply_quote;
use crate::icons::{self, BlinkIcon};
use crate::state::{
    clip_text_stats, format_clip_meta, BlinkApp, UiActions, CLIP_COLLAPSE_CHARS,
    CLIP_COLLAPSE_LINES,
};
use crate::theme::typo;
use cpui::{Color, CursorIcon, Response, Ui};

impl BlinkApp {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_clipboard_text_bubble(
        &mut self,
        ui: &mut Ui<'_>,
        ctx: &BubbleCtx<'_>,
        display: &str,
        raw: &str,
        is_empty: bool,
        full_blob_hash: &Option<[u8; 32]>,
        menu_targets: &mut Vec<Response>,
        act: &mut UiActions,
    ) {
        let (line_count, char_count) = clip_text_stats(raw);
        let is_long =
            !is_empty && (line_count > CLIP_COLLAPSE_LINES || char_count > CLIP_COLLAPSE_CHARS);
        let is_expanded = self.expanded_clip_msgs.contains(&ctx.msg_id);
        let clip_meta = format_clip_meta(raw, ctx.clip_meta_lines, ctx.clip_meta_chars);
        let inset_bg = if ctx.dark_mode {
            ctx.pal.background.alpha(0.55)
        } else if ctx.is_self {
            Color::hex(0xFFFFFF).alpha(0.65)
        } else {
            ctx.pal.surface_low
        };
        let action_hover_bg = if ctx.is_self && !ctx.dark_mode {
            Color::hex(0xFFFFFF).alpha(0.55)
        } else {
            ctx.pal.tint_soft(ctx.dark_mode)
        };
        let (text_resp, card_resp) = ui
            .column()
            .min_w(280)
            .max_w(420)
            .px(12)
            .py(10)
            .gap(8)
            .rounded_tl(ctx.r_tl)
            .rounded_tr(ctx.r_tr)
            .rounded_br(ctx.r_br)
            .rounded_bl(ctx.r_bl)
            .bg(ctx.bubble_bg)
            .border(1, ctx.bubble_border)
            .children_with_response(|ui| {
                if ctx.show_inner_header {
                    render_inner_sender_header(ui, ctx.primary_label, ctx.sender_color);
                }
                if let Some(ref info) = ctx.reply_info {
                    render_reply_quote(
                        ui,
                        ctx.pal,
                        ctx.dark_mode,
                        ctx.is_self,
                        ctx.is_group,
                        ctx.self_id,
                        info,
                        396.0,
                        true,
                    );
                }
                // Unified card header: 36x36 icon tile + 2-line clean typography (matches file card)
                ui.row()
                    .w_fill()
                    .min_w(0)
                    .gap(10)
                    .items_center()
                    .children(|ui| {
                        render_card_icon_tile(
                            ui,
                            ctx.pal,
                            ctx.dark_mode,
                            ctx.is_self,
                            BlinkIcon::Clipboard,
                        );
                        ui.column()
                            .w_fill()
                            .min_w(0)
                            .gap(2)
                            .children(|ui| {
                                ui.text(ctx.clip_snapshot)
                                    .w_fill()
                                    .truncate()
                                    .text_size(typo::UI)
                                    .line_height(18.5)
                                    .font_semibold()
                                    .text_color(ctx.bubble_fg);
                                if !is_empty {
                                    ui.row()
                                        .w_fill()
                                        .min_w(0)
                                        .gap(4)
                                        .items_center()
                                        .children(|ui| {
                                            ui.text(&clip_meta)
                                                .truncate()
                                                .text_size(typo::CAPTION)
                                                .line_height(16.0)
                                                .tabular_nums(true)
                                                .text_color(ctx.meta_fg);
                                            if full_blob_hash.is_some() {
                                                ui.text("·")
                                                    .text_size(typo::CAPTION)
                                                    .line_height(16.0)
                                                    .text_color(ctx.meta_fg);
                                                ui.text(ctx.clip_full_blob)
                                                    .text_size(typo::CAPTION)
                                                    .line_height(16.0)
                                                    .font_medium()
                                                    .text_color(ctx.pal.success);
                                            }
                                        });
                                }
                            });
                    });
                // Preview body: balanced padding & comfortable 20px line height
                let mut tr: Option<Response> = None;
                ui.column()
                    .w_fill()
                    .min_w(0)
                    .px(10)
                    .py(8)
                    .gap(6)
                    .rounded(9)
                    .bg(inset_bg)
                    .border(0.5, ctx.pal.outline_variant)
                    .children(|ui| {
                        tr = Some(if is_empty {
                            ui.text(display)
                                .w_fill()
                                .selectable()
                                .text_size(typo::UI)
                                .line_height(20.0)
                                .text_color(ctx.meta_fg)
                                .response()
                        } else {
                            render_clipboard_markdown(
                                ui,
                                display,
                                is_long && !is_expanded,
                                CLIP_COLLAPSE_LINES,
                                CLIP_COLLAPSE_CHARS,
                                ctx,
                                act,
                            )
                        });
                        if is_long {
                            let toggle_label = if is_expanded {
                                ctx.clip_collapse
                            } else {
                                ctx.clip_expand
                            };
                            let toggle_icon = if is_expanded {
                                BlinkIcon::ArrowUp
                            } else {
                                BlinkIcon::ArrowDown
                            };
                            let (_, t_resp) = ui
                                .row()
                                .pt(2)
                                .gap(4)
                                .items_center()
                                .children_with_response(|ui| {
                                    icons::draw(ui, toggle_icon, 12.0, ctx.pal.primary);
                                    ui.text(toggle_label)
                                        .text_size(typo::CAPTION)
                                        .line_height(16.0)
                                        .font_medium()
                                        .text_color(ctx.pal.primary);
                                });
                            if t_resp.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if t_resp.clicked() {
                                act.toggle_clip_msg = Some(ctx.msg_id);
                            }
                        }
                    });
                // Unified footer: left Copy action + right timestamp & delivery ticks
                render_card_footer_with_action(ui, ctx, act, |ui, act| {
                    if !is_empty {
                        let copy_resp = render_card_action_btn(
                            ui,
                            BlinkIcon::Copy,
                            ctx.action_write_clip,
                            ctx.pal.primary,
                            action_hover_bg,
                        );
                        if copy_resp.clicked() {
                            if let Some(h) = full_blob_hash {
                                act.copy_clip_blob = Some((*h, raw.to_string()));
                            } else {
                                act.copy_text = Some(raw.to_string());
                            }
                        }
                    }
                });
                tr
            });
        menu_targets.push(card_resp);
        if let Some(r) = text_resp {
            menu_targets.push(r);
        }
    }

    pub(super) fn render_recalled_bubble(ui: &mut Ui<'_>, ctx: &BubbleCtx<'_>) {
        ui.row().py(2).children(|ui| {
            ui.text(ctx.plain_text)
                .italic()
                .text_size(12)
                .text_color(ctx.pal.on_surface_variant.alpha(0.68));
        });
    }

    pub(super) fn render_text_bubble(
        ui: &mut Ui<'_>,
        ctx: &BubbleCtx<'_>,
        menu_targets: &mut Vec<Response>,
        act: &mut UiActions,
    ) {
        let md_blocks = blink_core::parse_markdown(ctx.plain_text);
        let is_plain = blink_core::is_plain_markdown(&md_blocks);
        let inline_meta = is_plain
            && !ctx.has_reactions
            && !ctx.plain_text.contains('\n')
            && approx_display_units(ctx.plain_text) <= 22.0;
        let (text_resp, bubble_resp) = ui
            .column()
            .max_w(460)
            .px(12)
            .py(8)
            .gap(if inline_meta && !ctx.show_inner_header && ctx.reply_info.is_none() {
                0
            } else {
                4
            })
            .rounded_tl(ctx.r_tl)
            .rounded_tr(ctx.r_tr)
            .rounded_br(ctx.r_br)
            .rounded_bl(ctx.r_bl)
            .bg(ctx.bubble_bg)
            .border(1, ctx.bubble_border)
            .children_with_response(|ui| {
                if ctx.show_inner_header {
                    render_inner_sender_header(
                        ui,
                        ctx.primary_label,
                        ctx.sender_color,
                    );
                }
                if let Some(ref info) = ctx.reply_info {
                    render_reply_quote(
                        ui, ctx.pal, ctx.dark_mode, ctx.is_self, ctx.is_group, ctx.self_id,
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
                            let r = render_message_text(
                                ui,
                                ctx.plain_text,
                                ctx.mention_names,
                                ctx.bubble_fg,
                                ctx.pal.primary,
                                false,
                            );
                            ui.row().pb(1).children(|ui| {
                                render_msg_meta(
                                    ui,
                                    ctx.time_str,
                                    ctx.is_self,
                                    ctx.state,
                                    ctx.time_color,
                                    ctx.status_color,
                                    false,
                                );
                            });
                            r
                        });
                    tr
                } else {
                    let tr = if is_plain {
                        render_message_text(
                            ui,
                            ctx.plain_text,
                            ctx.mention_names,
                            ctx.bubble_fg,
                            ctx.pal.primary,
                            true,
                        )
                    } else {
                        render_markdown_blocks(ui, &md_blocks, ctx, act)
                    };
                    render_bubble_footer(
                        ui,
                        ctx.reaction_pills,
                        ctx.msg_id,
                        ctx.time_str,
                        ctx.is_self,
                        ctx.is_group,
                        ctx.state,
                        ctx.time_color,
                        ctx.status_color,
                        ctx.dark_mode,
                        ctx.pal,
                        ctx.self_id,
                        act,
                    );
                    tr
                }
            });
        menu_targets.push(bubble_resp);
        menu_targets.push(text_resp);
    }
}
