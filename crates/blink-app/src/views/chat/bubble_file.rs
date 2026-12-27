//! File-card message bubble renderer (download, progress, pause/resume, open).

use super::helpers::{
    render_card_action_btn, render_card_footer_with_action, render_card_icon_tile,
    render_inner_sender_header, BubbleCtx, FileDlState,
};
use super::message_menu::render_reply_quote;
use crate::icons::{self, BlinkIcon};
use crate::state::{file_extension_badge, file_type_icon_kind, BlinkApp, UiActions};
use crate::theme::typo;
use blink_core::DeviceId;
use cpui::{Response, Ui};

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
        let action_hover_bg = if ctx.is_self && !ctx.dark_mode {
            cpui::Color::hex(0xFFFFFF).alpha(0.55)
        } else {
            ctx.pal.tint_soft(ctx.dark_mode)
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
                // Unified card header: 36x36 icon tile + 2-line clean typography (no pill clutter)
                let mut nr: Option<Response> = None;
                ui.row()
                    .w_fill()
                    .min_w(0)
                    .gap(10)
                    .items_center()
                    .children(|ui| {
                        render_card_icon_tile(ui, ctx.pal, ctx.dark_mode, ctx.is_self, file_icon);
                        ui.column()
                            .w_fill()
                            .min_w(0)
                            .gap(2)
                            .children(|ui| {
                                nr = Some(
                                    ui.text(file_name)
                                        .w_fill()
                                        .truncate()
                                        .selectable()
                                        .text_size(typo::UI)
                                        .line_height(18.5)
                                        .font_semibold()
                                        .text_color(ctx.bubble_fg)
                                        .response(),
                                );
                                ui.row()
                                    .w_fill()
                                    .min_w(0)
                                    .gap(4)
                                    .items_center()
                                    .children(|ui| match dl_state {
                                        FileDlState::NotDownloaded => {
                                            ui.text(format!("{badge} · {size_label}"))
                                                .truncate()
                                                .text_size(typo::CAPTION)
                                                .line_height(16.0)
                                                .tabular_nums(true)
                                                .text_color(ctx.meta_fg);
                                        }
                                        FileDlState::Ready(_) => {
                                            ui.text(format!("{badge} · {size_label} ·"))
                                                .truncate()
                                                .text_size(typo::CAPTION)
                                                .line_height(16.0)
                                                .tabular_nums(true)
                                                .text_color(ctx.meta_fg);
                                            icons::draw(
                                                ui,
                                                BlinkIcon::Check,
                                                10.5,
                                                ctx.pal.success,
                                            );
                                            ui.text(ctx.file_ready)
                                                .text_size(typo::CAPTION)
                                                .line_height(16.0)
                                                .font_medium()
                                                .text_color(ctx.pal.success);
                                        }
                                        FileDlState::Preparing => {
                                            ui.text(format!("{badge} ·"))
                                                .text_size(typo::CAPTION)
                                                .line_height(16.0)
                                                .text_color(ctx.meta_fg);
                                            ui.text(ctx.file_preparing)
                                                .truncate()
                                                .text_size(typo::CAPTION)
                                                .line_height(16.0)
                                                .font_medium()
                                                .text_color(ctx.pal.primary);
                                        }
                                        FileDlState::Downloading {
                                            pct, speed_label, ..
                                        } => {
                                            let detail = match speed_label {
                                                Some(spd) => format!("{pct}% · ↓ {spd}"),
                                                None => format!("{pct}%"),
                                            };
                                            ui.text(format!("{badge} ·"))
                                                .text_size(typo::CAPTION)
                                                .line_height(16.0)
                                                .text_color(ctx.meta_fg);
                                            ui.text(detail)
                                                .truncate()
                                                .text_size(typo::CAPTION)
                                                .line_height(16.0)
                                                .font_medium()
                                                .tabular_nums(true)
                                                .text_color(ctx.pal.primary);
                                        }
                                        FileDlState::Paused { .. } => {
                                            ui.text(format!("{badge} ·"))
                                                .text_size(typo::CAPTION)
                                                .line_height(16.0)
                                                .text_color(ctx.meta_fg);
                                            ui.text(ctx.file_paused)
                                                .truncate()
                                                .text_size(typo::CAPTION)
                                                .line_height(16.0)
                                                .font_medium()
                                                .text_color(ctx.pal.warning);
                                        }
                                    });
                            });
                    });
                // Optional body: full-width transfer progress bar + byte/ETA stats
                match dl_state {
                    FileDlState::Preparing => {
                        ui.column().w_fill().gap(4).children(|ui| {
                            ui.progress(None).w_fill();
                            ui.row().w_fill().justify_between().children(|ui| {
                                ui.text(format!("0 B / {size_label}"))
                                    .text_size(typo::CAPTION)
                                    .line_height(16.0)
                                    .tabular_nums(true)
                                    .text_color(ctx.meta_fg);
                                ui.text(ctx.file_preparing)
                                    .text_size(typo::CAPTION)
                                    .line_height(16.0)
                                    .text_color(ctx.meta_fg);
                            });
                        });
                    }
                    FileDlState::Downloading {
                        frac,
                        recv_label,
                        eta_label,
                        ..
                    } => {
                        ui.column().w_fill().gap(4).children(|ui| {
                            ui.progress(*frac).w_fill();
                            ui.row().w_fill().justify_between().children(|ui| {
                                ui.text(format!("{recv_label} / {size_label}"))
                                    .text_size(typo::CAPTION)
                                    .line_height(16.0)
                                    .tabular_nums(true)
                                    .text_color(ctx.meta_fg);
                                if let Some(ref eta) = eta_label {
                                    let eta_prefix = ctx.file_eta_prefix;
                                    ui.text(format!("{eta_prefix} {eta}"))
                                        .text_size(typo::CAPTION)
                                        .line_height(16.0)
                                        .tabular_nums(true)
                                        .text_color(ctx.meta_fg);
                                }
                            });
                        });
                    }
                    FileDlState::Paused {
                        frac,
                        recv_label,
                        pct,
                    } => {
                        ui.column().w_fill().gap(4).children(|ui| {
                            ui.progress(*frac).w_fill();
                            ui.row().w_fill().justify_between().children(|ui| {
                                ui.text(format!("{recv_label} / {size_label}"))
                                    .text_size(typo::CAPTION)
                                    .line_height(16.0)
                                    .tabular_nums(true)
                                    .text_color(ctx.meta_fg);
                                ui.text(format!("{pct}%"))
                                    .text_size(typo::CAPTION)
                                    .line_height(16.0)
                                    .font_medium()
                                    .tabular_nums(true)
                                    .text_color(ctx.pal.warning);
                            });
                        });
                    }
                    _ => {}
                }
                // Unified footer: left action button + right timestamp & delivery ticks
                render_card_footer_with_action(ui, ctx, act, |ui, act| match dl_state {
                    FileDlState::Downloading { .. } | FileDlState::Preparing => {
                        let resp = render_card_action_btn(
                            ui,
                            BlinkIcon::X,
                            ctx.action_cancel_short,
                            ctx.pal.error,
                            ctx.pal.badge_bg(ctx.pal.error, ctx.dark_mode),
                        );
                        ui.tooltip_with(&resp, ctx.action_cancel_download);
                        if resp.clicked() {
                            act.cancel_download = Some(download_args.1);
                        }
                    }
                    FileDlState::Ready(lp) => {
                        let resp = render_card_action_btn(
                            ui,
                            BlinkIcon::FolderOpen,
                            ctx.action_open_file,
                            ctx.pal.primary,
                            action_hover_bg,
                        );
                        if resp.clicked() {
                            act.open_path = Some(lp.clone());
                        }
                    }
                    FileDlState::Paused { .. } => {
                        let resp = render_card_action_btn(
                            ui,
                            BlinkIcon::Download,
                            ctx.action_resume_download,
                            ctx.pal.primary,
                            action_hover_bg,
                        );
                        if resp.clicked() {
                            act.download_file = Some(download_args.clone());
                        }
                    }
                    FileDlState::NotDownloaded => {
                        let resp = render_card_action_btn(
                            ui,
                            BlinkIcon::Download,
                            ctx.action_download_file,
                            ctx.pal.primary,
                            action_hover_bg,
                        );
                        if resp.clicked() {
                            act.download_file = Some(download_args.clone());
                        }
                    }
                });
                nr
            });
        menu_targets.push(card_resp);
        if let Some(r) = name_resp {
            menu_targets.push(r);
        }
    }
}
