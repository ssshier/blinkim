//! File-card message bubble renderer (download, progress, pause/resume, open).

use super::helpers::{
    render_bubble_footer, render_inner_sender_header, BubbleCtx, FileDlState,
};
use super::message_menu::render_reply_quote;
use crate::icons::{self, BlinkIcon};
use crate::state::{file_extension_badge, file_type_icon_kind, BlinkApp, UiActions};
use blink_core::DeviceId;
use crate::theme::typo;
use cpui::{Color, CursorIcon, Response, Ui};

impl BlinkApp {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_file_card_bubble(
        &mut self,
        ui: &mut Ui<'_>,
        ctx: &BubbleCtx<'_>,
        file_name: &str,
        size_label: &str,
        dl_state: &FileDlState,
        download_args: &(DeviceId, [u8; 32], String, u64, u32, [u8; 32]),
        menu_targets: &mut Vec<Response>,
        act: &mut UiActions,
    ) {
        let badge = file_extension_badge(file_name);
        let file_icon = match file_type_icon_kind(file_name) {
            "archive" => BlinkIcon::FileArchive,
            "code" => BlinkIcon::FileCode,
            "text" => BlinkIcon::FileText,
            _ => BlinkIcon::File,
        };
        let pill_bg = if ctx.dark_mode {
            ctx.pal.control_track(true)
        } else if ctx.is_self {
            Color::hex(0xFFFFFF).alpha(0.78)
        } else {
            ctx.pal.control_track(false)
        };
        let (name_resp, card_resp) = ui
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
                        396.0,
                        true,
                    );
                }
                let mut nr: Option<Response> = None;
                ui.row()
                    .w_fill()
                    .min_w(0)
                    .gap(10)
                    .items_center()
                    .children(|ui| {
                        // Light Mist Glass icon tile
                        ui.column()
                            .w(40)
                            .h(40)
                            .rounded(10)
                            .bg(ctx.pal.tint_soft(ctx.dark_mode))
                            .items_center()
                            .justify_center()
                            .children(|ui| {
                                icons::draw(
                                    ui,
                                    file_icon,
                                    19.0,
                                    ctx.pal.primary,
                                );
                            });
                        // File name & compact status pills
                        ui.column()
                            .w_fill()
                            .min_w(0)
                            .gap(4)
                            .children(|ui| {
                                nr = Some(
                                    ui.text(file_name)
                                        .w_fill()
                                        .line_clamp(2)
                                        .selectable()
                                        .text_size(typo::UI)
                                        .line_height(18.5)
                                        .font_medium()
                                        .text_color(ctx.bubble_fg)
                                        .response(),
                                );
                                ui.row()
                                    .w_fill()
                                    .min_w(0)
                                    .gap(5)
                                    .items_center()
                                    .children(|ui| {
                                        ui.row()
                                            .px(5)
                                            .py(1)
                                            .rounded(5)
                                            .bg(ctx.pal.control_track(ctx.dark_mode))
                                            .items_center()
                                            .children(|ui| {
                                                ui.text(&badge)
                                                    .text_size(typo::CAPTION)
                                                    .font_semibold()
                                                    .text_color(ctx.meta_fg);
                                            });
                                        match dl_state {
                                            FileDlState::NotDownloaded => {
                                                ui.text(size_label)
                                                    .text_size(typo::CAPTION)
                                                    .tabular_nums(true)
                                                    .text_color(ctx.meta_fg);
                                            }
                                            FileDlState::Ready(_) => {
                                                ui.text(size_label)
                                                    .text_size(typo::CAPTION)
                                                    .tabular_nums(true)
                                                    .text_color(ctx.meta_fg);
                                                ui.row()
                                                    .px(6)
                                                    .py(1)
                                                    .gap(3)
                                                    .rounded_full()
                                                    .bg(ctx.pal.badge_bg(ctx.pal.success, ctx.dark_mode))
                                                    .items_center()
                                                    .children(|ui| {
                                                        icons::draw(ui, BlinkIcon::Check, 10.5, ctx.pal.success);
                                                        ui.text(ctx.file_ready)
                                                            .text_size(typo::CAPTION)
                                                            .font_medium()
                                                            .text_color(ctx.pal.success);
                                                    });
                                            }
                                            FileDlState::Preparing => {
                                                ui.text(ctx.file_preparing)
                                                    .text_size(typo::CAPTION)
                                                    .font_medium()
                                                    .text_color(ctx.pal.primary);
                                            }
                                            FileDlState::Downloading { pct, speed_label, .. } => {
                                                ui.text(format!("{pct}%"))
                                                    .text_size(typo::CAPTION)
                                                    .font_semibold()
                                                    .tabular_nums(true)
                                                    .text_color(ctx.pal.primary);
                                                if let Some(ref spd) = speed_label {
                                                    ui.text(format!("↓ {spd}"))
                                                        .text_size(typo::CAPTION)
                                                        .tabular_nums(true)
                                                        .text_color(ctx.pal.primary);
                                                }
                                            }
                                            FileDlState::Paused { .. } => {
                                                ui.row()
                                                    .px(6)
                                                    .py(1)
                                                    .rounded_full()
                                                    .bg(ctx.pal.badge_bg(ctx.pal.warning, ctx.dark_mode))
                                                    .items_center()
                                                    .children(|ui| {
                                                        ui.text(ctx.file_paused)
                                                            .text_size(typo::CAPTION)
                                                            .font_medium()
                                                            .text_color(ctx.pal.warning);
                                                    });
                                            }
                                        }
                                    });
                            });
                        // Single clean capsule action button
                        match dl_state {
                            FileDlState::Downloading { .. }
                            | FileDlState::Preparing => {
                                let (_, act_resp) = ui
                                    .row()
                                    .px(9)
                                    .py(4.5)
                                    .gap(4)
                                    .rounded_full()
                                    .bg(ctx.pal.badge_bg(ctx.pal.error, ctx.dark_mode))
                                    .items_center()
                                    .justify_center()
                                    .hover(|s| {
                                        s.bg(ctx.pal.error.alpha(if ctx.dark_mode { 0.28 } else { 0.18 }))
                                    })
                                    .children_with_response(|ui| {
                                        icons::draw(ui, BlinkIcon::X, 11.5, ctx.pal.error);
                                        ui.text(ctx.action_cancel_short)
                                            .text_size(typo::CAPTION)
                                            .font_medium()
                                            .text_color(ctx.pal.error);
                                    });
                                ui.tooltip_with(&act_resp, ctx.action_cancel_download);
                                if act_resp.hovered() {
                                    ui.set_cursor(CursorIcon::Pointer);
                                }
                                if act_resp.clicked() {
                                    act.cancel_download = Some(download_args.1);
                                }
                            }
                            FileDlState::Ready(lp) => {
                                let (_, act_resp) = ui
                                    .row()
                                    .px(9)
                                    .py(4.5)
                                    .gap(4)
                                    .rounded_full()
                                    .bg(pill_bg)
                                    .border(0.5, ctx.pal.outline_variant)
                                    .items_center()
                                    .justify_center()
                                    .hover(|s| s.bg(ctx.pal.tint_soft(ctx.dark_mode)))
                                    .children_with_response(|ui| {
                                        icons::draw(ui, BlinkIcon::FolderOpen, 12.0, ctx.pal.primary);
                                        ui.text(ctx.action_open_file)
                                            .text_size(typo::CAPTION)
                                            .font_medium()
                                            .text_color(ctx.pal.primary);
                                    });
                                if act_resp.hovered() {
                                    ui.set_cursor(CursorIcon::Pointer);
                                }
                                if act_resp.clicked() {
                                    act.open_path = Some(lp.clone());
                                }
                            }
                            FileDlState::Paused { .. } => {
                                let (_, act_resp) = ui
                                    .row()
                                    .px(9)
                                    .py(4.5)
                                    .gap(4)
                                    .rounded_full()
                                    .bg(ctx.pal.tint_soft(ctx.dark_mode))
                                    .border(0.5, ctx.pal.tint_border(ctx.dark_mode))
                                    .items_center()
                                    .justify_center()
                                    .children_with_response(|ui| {
                                        icons::draw(ui, BlinkIcon::Download, 12.0, ctx.pal.primary);
                                        ui.text(ctx.action_resume_download)
                                            .text_size(typo::CAPTION)
                                            .font_medium()
                                            .text_color(ctx.pal.primary);
                                    });
                                if act_resp.hovered() {
                                    ui.set_cursor(CursorIcon::Pointer);
                                }
                                if act_resp.clicked() {
                                    act.download_file = Some(download_args.clone());
                                }
                            }
                            FileDlState::NotDownloaded => {
                                let (_, act_resp) = ui
                                    .row()
                                    .px(9)
                                    .py(4.5)
                                    .gap(4)
                                    .rounded_full()
                                    .bg(pill_bg)
                                    .border(0.5, ctx.pal.outline_variant)
                                    .items_center()
                                    .justify_center()
                                    .hover(|s| s.bg(ctx.pal.tint_soft(ctx.dark_mode)))
                                    .children_with_response(|ui| {
                                        icons::draw(ui, BlinkIcon::Download, 12.0, ctx.pal.primary);
                                        ui.text(ctx.action_download_file)
                                            .text_size(typo::CAPTION)
                                            .font_medium()
                                            .text_color(ctx.pal.primary);
                                    });
                                if act_resp.hovered() {
                                    ui.set_cursor(CursorIcon::Pointer);
                                }
                                if act_resp.clicked() {
                                    act.download_file = Some(download_args.clone());
                                }
                            }
                        }
                    });
                // Full-width transfer progress bar + byte/ETA stats
                match dl_state {
                    FileDlState::Preparing => {
                        ui.column().w_fill().gap(4).children(|ui| {
                            ui.progress(None).w_fill();
                            ui.row().w_fill().justify_between().children(|ui| {
                                ui.text(format!("0 B / {size_label}"))
                                    .text_size(typo::CAPTION)
                                    .tabular_nums(true)
                                    .text_color(ctx.meta_fg);
                                ui.text(ctx.file_preparing)
                                    .text_size(typo::CAPTION)
                                    .text_color(ctx.meta_fg);
                            });
                        });
                    }
                    FileDlState::Downloading { frac, recv_label, eta_label, .. } => {
                        ui.column().w_fill().gap(4).children(|ui| {
                            ui.progress(*frac).w_fill();
                            ui.row().w_fill().justify_between().children(|ui| {
                                ui.text(format!("{recv_label} / {size_label}"))
                                    .text_size(typo::CAPTION)
                                    .tabular_nums(true)
                                    .text_color(ctx.meta_fg);
                                if let Some(ref eta) = eta_label {
                                let eta_prefix = ctx.file_eta_prefix;
                                    ui.text(format!("{eta_prefix} {eta}"))
                                        .text_size(typo::CAPTION)
                                        .tabular_nums(true)
                                        .text_color(ctx.meta_fg);
                                }
                            });
                        });
                    }
                    FileDlState::Paused { frac, recv_label, pct } => {
                        ui.column().w_fill().gap(4).children(|ui| {
                            ui.progress(*frac).w_fill();
                            ui.row().w_fill().justify_between().children(|ui| {
                                ui.text(format!("{recv_label} / {size_label}"))
                                    .text_size(typo::CAPTION)
                                    .tabular_nums(true)
                                    .text_color(ctx.meta_fg);
                                ui.text(format!("{pct}%"))
                                    .text_size(typo::CAPTION)
                                    .font_medium()
                                    .tabular_nums(true)
                                    .text_color(ctx.pal.warning);
                            });
                        });
                    }
                    _ => {}
                }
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
                nr
            });
        menu_targets.push(card_resp);
        if let Some(r) = name_resp {
            menu_targets.push(r);
        }
    }
}
