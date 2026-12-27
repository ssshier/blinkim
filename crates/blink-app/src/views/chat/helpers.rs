//! Shared chat bubble data types, typography helpers, meta rows, and reaction pills.

use crate::state::FileDownloadRequest;
use crate::icons::{self, BlinkIcon};
use crate::state::UiActions;
use crate::theme::DshPalette;
use blink_core::{DeliveryState, DeviceId, MessageId};
use cpui::{Response, Color, CursorIcon, Ui};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct MsgContextExtras {
    pub(super) copy_image: Option<[u8; 32]>,
    pub(super) open_path: Option<PathBuf>,
    pub(super) download_file: Option<FileDownloadRequest>,
    pub(super) download_clip_image: Option<(DeviceId, [u8; 32])>,
}

pub(super) struct ReplyInfo {
    pub(super) sender_id: DeviceId,
    pub(super) sender_label: String,
    pub(super) snippet: String,
    pub(super) thumb: Option<cpui::Bitmap>,
}

pub(super) struct ReactionPill {
    pub(super) emoji: String,
    pub(super) count: usize,
    pub(super) reacted_by_me: bool,
    pub(super) single_reactor: Option<(DeviceId, String)>,
}

pub(super) enum FileDlState {
    NotDownloaded,
    Preparing,
    Downloading {
        pct: u64,
        frac: f64,
        recv_label: String,
        speed_label: Option<String>,
        eta_label: Option<String>,
    },
    Paused {
        pct: u64,
        frac: f64,
        recv_label: String,
    },
    Ready(PathBuf),
}

pub(super) const MSG_BODY_FONT_SIZE: f32 = crate::theme::typo::BODY;
pub(super) const MSG_BODY_LINE_HEIGHT: f32 = crate::theme::typo::BODY_LH;

pub(super) fn bubble_corner_radii(is_self: bool, is_group_start: bool, is_group_end: bool) -> (f32, f32, f32, f32) {
    const R: f32 = 12.0;
    const S: f32 = 4.0;
    let tl = if !is_self && !is_group_start { S } else { R };
    let bl = if !is_self && !is_group_end { S } else { R };
    let tr = if is_self && !is_group_start { S } else { R };
    let br = if is_self && !is_group_end { S } else { R };
    (tl, tr, br, bl)
}

pub(super) fn approx_display_units(text: &str) -> f32 {
    text.chars()
        .map(|c| if c.is_ascii() { 0.56 } else { 1.0 })
        .sum()
}

pub(super) fn sender_name_color(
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

pub(super) fn avatar_colors(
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

pub(super) fn render_inner_sender_header(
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

pub(super) fn mention_segments<'a>(text: &'a str, names: &[String]) -> Vec<(&'a str, bool)> {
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
                && remainder[name.len()..].chars().next().is_none_or(|c| !mention_word_char(c))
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

pub(super) fn render_message_text(
    ui: &mut Ui<'_>,
    text: &str,
    names: &[String],
    color: Color,
    mention_color: Color,
    fill_width: bool,
) -> Response {
    let rt = ui
        .rich_text::<()>(|runs| {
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
        .text_color(color);
    if fill_width {
        rt.w_fill().response()
    } else {
        rt.response()
    }
}

pub(super) fn render_msg_meta(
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
pub(super) fn render_reactions_row(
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
                    if let Some(bmp) = crate::stickers::bitmap_for_emoji(&pill.emoji) {
                        ui.image(&bmp).size(15.0, 15.0).alt(&pill.emoji);
                    } else {
                        ui.text(&pill.emoji).text_size(12.5);
                    }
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
                                pal.primary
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
pub(super) fn render_bubble_footer(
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

pub(super) fn render_card_icon_tile(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    dark_mode: bool,
    is_self: bool,
    icon: BlinkIcon,
) {
    let bg = if is_self && !dark_mode { Color::hex(0xFFFFFF).alpha(0.62) } else { pal.tint_soft(dark_mode) };
    ui.column().w(36).h(36).rounded(10).bg(bg).items_center().justify_center().children(|ui| {
        icons::draw(ui, icon, 18.0, pal.primary);
    });
}

pub(super) fn render_card_action_btn(
    ui: &mut Ui<'_>,
    icon: BlinkIcon,
    label: &str,
    fg: Color,
    hover_bg: Color,
) -> Response {
    let (_, resp) = ui
        .row().px(7).py(3.5).gap(4.5).rounded(7).items_center().justify_center()
        .hover(|s| s.bg(hover_bg))
        .children_with_response(|ui| {
            icons::draw(ui, icon, 12.5, fg);
            ui.text(label).text_size(crate::theme::typo::META).line_height(16.0).font_medium().text_color(fg);
        });
    if resp.hovered() { ui.set_cursor(CursorIcon::Pointer); }
    resp
}

pub(super) fn render_card_footer_with_action(
    ui: &mut Ui<'_>,
    ctx: &BubbleCtx<'_>,
    act: &mut UiActions,
    render_action: impl FnOnce(&mut Ui<'_>, &mut UiActions),
) {
    if !ctx.reaction_pills.is_empty() {
        render_reactions_row(
            ui, ctx.reaction_pills, ctx.msg_id, ctx.is_self, ctx.is_group,
            ctx.dark_mode, ctx.pal, ctx.self_id, act,
        );
    }
    let sep = if ctx.is_self && !ctx.dark_mode { ctx.pal.primary.alpha(0.11) } else { ctx.pal.outline_variant };
    ui.column().w_fill().gap(6).children(|ui| {
        ui.row().w_fill().h(1).bg(sep);
        ui.row().w_fill().min_w(0).gap(12).items_center().justify_between().children(|ui| {
            ui.row().min_w(0).items_center().children(|ui| render_action(ui, act));
            render_msg_meta(ui, ctx.time_str, ctx.is_self, ctx.state, ctx.time_color, ctx.status_color, false);
        });
    });
}

pub(super) fn clipboard_send_button(ui: &mut Ui<'_>, pal: DshPalette, tip: &str, enabled: bool) -> bool {
    ui.button("")
        .icon(&icons::bmp(BlinkIcon::ClipboardPaste, pal.on_surface))
        .icon_only()
        .ghost()
        .disabled(!enabled)
        .tooltip(tip)
        .clicked()
}


pub(super) struct BubbleCtx<'a> {
    pub pal: DshPalette,
    pub self_id: DeviceId,
    pub has_reactions: bool,
    pub file_ready: &'a str,
    pub file_preparing: &'a str,
    pub file_paused: &'a str,
    pub file_eta_prefix: &'a str,
    pub dark_mode: bool,
    pub is_self: bool,
    pub is_group: bool,
    pub show_inner_header: bool,
    pub primary_label: &'a str,
    pub sender_color: Color,
    pub r_tl: f32,
    pub r_tr: f32,
    pub r_br: f32,
    pub r_bl: f32,
    pub bubble_bg: Color,
    pub bubble_border: Color,
    pub bubble_fg: Color,
    pub meta_fg: Color,
    pub time_str: &'a str,
    pub time_color: Color,
    pub status_color: Color,
    pub reply_info: &'a Option<ReplyInfo>,
    pub reaction_pills: &'a [ReactionPill],
    pub msg_id: MessageId,
    pub state: DeliveryState,
    pub plain_text: &'a str,
    pub image_click_preview: &'a str,
    pub action_open_file: &'a str,
    pub action_download_file: &'a str,
    pub action_cancel_download: &'a str,
    pub action_cancel_short: &'a str,
    pub action_resume_download: &'a str,
    pub clip_snapshot: &'a str,
    pub clip_expand: &'a str,
    pub clip_collapse: &'a str,
    pub clip_meta_lines: &'a str,
    pub clip_meta_chars: &'a str,
    pub clip_full_blob: &'a str,
    pub action_write_clip: &'a str,
    pub mention_names: &'a [String],
}
