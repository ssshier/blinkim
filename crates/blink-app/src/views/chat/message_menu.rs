//! Reply quote block and right-click message context menu.

use super::helpers::{sender_name_color, MsgContextExtras, ReplyInfo};
use crate::icons::{self, BlinkIcon};
use crate::state::UiActions;
use crate::theme::DshPalette;
use blink_core::{DeviceId, MessageId};
use cpui::{Response, Shortcut, Ui};

#[allow(clippy::too_many_arguments)]
pub(super) fn render_reply_quote(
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
pub(super) fn render_msg_context_menu(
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
