//! Clipboard-text, recalled, and standard text message bubble renderers.

use super::helpers::{
    approx_display_units, render_bubble_footer, render_inner_sender_header, render_message_text,
    render_msg_meta, BubbleCtx,
};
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
        let is_long = !is_empty
            && (line_count > CLIP_COLLAPSE_LINES
                || char_count > CLIP_COLLAPSE_CHARS);
        let is_expanded = self.expanded_clip_msgs.contains(&ctx.msg_id);
        let clip_meta =
            format_clip_meta(raw, ctx.clip_meta_lines, ctx.clip_meta_chars);
        let inset_bg = if ctx.dark_mode {
            ctx.pal.background.alpha(0.55)
        } else if ctx.is_self {
            Color::hex(0xFFFFFF).alpha(0.72)
        } else {
            ctx.pal.surface_low
        };
        let copy_pill_bg = if ctx.dark_mode {
            ctx.pal.control_track(true)
        } else if ctx.is_self {
            Color::hex(0xFFFFFF).alpha(0.78)
        } else {
            ctx.pal.control_track(false)
        };
        let (text_resp, card_resp) = ui
            .column()
            .min_w(280)
            .max_w(460)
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
                    render_inner_sender_header(
                        ui,
                        ctx.primary_label,
                        ctx.sender_color,
                    );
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
                        436.0,
                        true,
                    );
                }
                // Compact header: subtle icon + title + meta pill + single Copy pill
                ui.row()
                    .w_fill()
                    .min_w(0)
                    .gap(7)
                    .items_center()
                    .children(|ui| {
                        ui.column()
                            .w(24)
                            .h(24)
                            .rounded(7)
                            .bg(ctx.pal.tint_soft(ctx.dark_mode))
                            .items_center()
                            .justify_center()
                            .children(|ui| {
                                icons::draw(
                                    ui,
                                    BlinkIcon::Clipboard,
                                    13.5,
                                    ctx.pal.primary,
                                );
                            });
                        ui.text(ctx.clip_snapshot)
                            .truncate()
                            .text_size(typo::META)
                            .font_semibold()
                            .text_color(ctx.bubble_fg);
                        if !is_empty {
                            ui.row()
                                .px(6)
                                .py(1.5)
                                .rounded_full()
                                .bg(ctx.pal.control_track(ctx.dark_mode))
                                .items_center()
                                .children(|ui| {
                                    ui.text(&clip_meta)
                                        .text_size(typo::CAPTION)
                                        .tabular_nums(true)
                                        .text_color(ctx.meta_fg);
                                });
                            if full_blob_hash.is_some() {
                                ui.row()
                                    .px(6)
                                    .py(1.5)
                                    .rounded_full()
                                    .bg(ctx.pal.badge_bg(ctx.pal.success, ctx.dark_mode))
                                    .items_center()
                                    .children(|ui| {
                                        ui.text(ctx.clip_full_blob)
                                            .text_size(typo::CAPTION)
                                            .font_medium()
                                            .text_color(ctx.pal.success);
                                    });
                            }
                        }
                        ui.spacer();
                        if !is_empty {
                            let (_, copy_resp) = ui
                                .row()
                                .px(8)
                                .py(3.5)
                                .gap(4)
                                .rounded_full()
                                .bg(copy_pill_bg)
                                .border(0.5, ctx.pal.outline_variant)
                                .items_center()
                                .justify_center()
                                .hover(|s| {
                                    s.bg(ctx.pal.tint_soft(ctx.dark_mode))
                                })
                                .children_with_response(|ui| {
                                    icons::draw(
                                        ui,
                                        BlinkIcon::Copy,
                                        12.0,
                                        ctx.pal.primary,
                                    );
                                    ui.text(ctx.action_write_clip)
                                        .text_size(typo::CAPTION)
                                        .font_medium()
                                        .text_color(ctx.pal.primary);
                                });
                            if copy_resp.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if copy_resp.clicked() {
                                if let Some(h) = full_blob_hash {
                                    act.copy_clip_blob = Some((*h, raw.to_string()));
                                } else {
                                    act.copy_text = Some(raw.to_string());
                                }
                            }
                        }
                    });
                // Full-width embedded preview block with optional expand/collapse
                let mut tr: Option<Response> = None;
                ui.column()
                    .w_fill()
                    .min_w(0)
                    .px(11)
                    .py(8)
                    .gap(6)
                    .rounded(10)
                    .bg(inset_bg)
                    .border(0.5, ctx.pal.outline_variant)
                    .children(|ui| {
                        let t = ui
                            .text(display)
                            .w_fill()
                            .selectable()
                            .text_size(typo::UI)
                            .line_height(20.0)
                            .text_color(if is_empty {
                                ctx.meta_fg
                            } else {
                                ctx.bubble_fg
                            });
                        tr = Some(
                            if is_long && !is_expanded {
                                t.line_clamp(CLIP_COLLAPSE_LINES as u32)
                                    .response()
                            } else {
                                t.response()
                            },
                        );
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
                                    icons::draw(
                                        ui,
                                        toggle_icon,
                                        12.0,
                                        ctx.pal.primary,
                                    );
                                    ui.text(toggle_label)
                                        .text_size(typo::CAPTION)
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
        let inline_meta = !ctx.has_reactions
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
                    let tr = render_message_text(
                        ui,
                        ctx.plain_text,
                        ctx.mention_names,
                        ctx.bubble_fg,
                        ctx.pal.primary,
                        true,
                    );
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
