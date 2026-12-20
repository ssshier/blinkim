//! Image and pending-image message bubble renderers.

use super::helpers::{
    render_bubble_footer, render_inner_sender_header, render_msg_meta, render_reactions_row,
    BubbleCtx,
};
use super::message_menu::render_reply_quote;
use crate::icons::{self, BlinkIcon};
use crate::state::{fit_image_size, BlinkApp, ImagePreviewState, UiActions};
use blink_core::DeviceId;
use cpui::{Color, CursorIcon, Response, Ui};

impl BlinkApp {
    pub(super) fn render_bare_image_bubble(
        &mut self,
        ui: &mut Ui<'_>,
        ctx: &BubbleCtx<'_>,
        bmp: &cpui::Bitmap,
        preview: &ImagePreviewState,
        menu_targets: &mut Vec<Response>,
        act: &mut UiActions,
    ) {
        let (sw, sh) = bmp.size();
        let (w, h) = fit_image_size(sw, sh, 280.0, 240.0);
        let img_col = ui
            .column()
            .max_w(304)
            .p(6)
            .gap(4)
            .rounded_tl(ctx.r_tl)
            .rounded_tr(ctx.r_tr)
            .rounded_br(ctx.r_br)
            .rounded_bl(ctx.r_bl)
            .bg(ctx.bubble_bg)
            .border(1, ctx.bubble_border);
        let img_col = if ctx.is_self {
            img_col.items_end()
        } else {
            img_col.items_start()
        };
        let (_, card_resp) = img_col.children_with_response(|ui| {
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
                    w.max(220.0),
                    true,
                );
            }
            let show_pill = !ctx.time_str.is_empty() || ctx.is_self;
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
                        .alt(ctx.image_click_preview)
                        .tooltip(ctx.image_click_preview)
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
                                    ctx.time_str,
                                    ctx.is_self,
                                    ctx.state,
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
            if ctx.has_reactions {
                render_reactions_row(
                    ui,
                    ctx.reaction_pills,
                    ctx.msg_id,
                    ctx.is_self,
                    ctx.is_group,
                    ctx.dark_mode,
                    ctx.pal,
                    ctx.self_id,
                    act,
                );
            }
        });
        menu_targets.push(card_resp);
    }

    pub(super) fn render_pending_image_bubble(
        &mut self,
        ui: &mut Ui<'_>,
        ctx: &BubbleCtx<'_>,
        label: &str,
        clip_download: &Option<(DeviceId, [u8; 32])>,
        menu_targets: &mut Vec<Response>,
        act: &mut UiActions,
    ) {
        let (_, card_resp) = ui
            .column()
            .max_w(320)
            .px(12)
            .py(8)
            .gap(5)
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
                        info, 296.0, true,
                    );
                }
                ui.row().gap(8).items_center().children(|ui| {
                    icons::show(
                        ui,
                        BlinkIcon::Image,
                        ctx.pal.on_surface_variant,
                    );
                    ui.text(label)
                        .truncate()
                        .text_size(12)
                        .text_color(ctx.meta_fg);
                    if let Some((peer, hash)) = *clip_download {
                        if ui
                            .button("")
                            .icon(&icons::bmp(
                                BlinkIcon::Download,
                                ctx.pal.on_primary,
                            ))
                            .icon_only()
                            .small()
                            .primary()
                            .tooltip(ctx.action_download_file)
                            .clicked()
                        {
                            act.download_clip_image =
                                Some((peer, hash));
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
            });
        menu_targets.push(card_resp);
    }
}
