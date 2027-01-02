//! ZONE 3 Composer: Pending clipboard confirm, reply bar, staged attachments, and message input.

use super::helpers::clipboard_send_button;
use crate::icons::{self, BlinkIcon};
use crate::state::{
    file_type_icon_kind, format_bytes, BlinkApp, ComposerPasteAction, PendingAttachment, UiActions,
};
use crate::theme::DshPalette;
use blink_core::ConversationId;
use cpui::{FileDialog, Key, Rect, Shortcut, Ui};

const STAGED_NAME_MAX_W: f32 = 200.0;

struct StagedChipMetrics {
    #[allow(dead_code)]
    chip: Rect,
    #[allow(dead_code)]
    name: Rect,
    #[allow(dead_code)]
    size: Rect,
    #[allow(dead_code)]
    close: Rect,
    remove_clicked: bool,
}

fn render_staged_attachment_chip(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    att: &PendingAttachment,
    remove_tip: &str,
) -> StagedChipMetrics {
    let icon = if att.is_image {
        BlinkIcon::Image
    } else {
        match file_type_icon_kind(&att.name) {
            "archive" => BlinkIcon::FileArchive,
            "code" => BlinkIcon::FileCode,
            "text" => BlinkIcon::FileText,
            _ => BlinkIcon::File,
        }
    };
    let mut name_rect = Rect::default();
    let mut size_rect = Rect::default();
    let mut close_rect = Rect::default();
    let mut remove_clicked = false;

    let (_, chip_resp) = ui
        .row()
        .pl(10)
        .pr(6)
        .py(4)
        .gap(6)
        .items_center()
        .rounded_full()
        .bg(pal.surface_high)
        .border(1, pal.outline_variant)
        .children_with_response(|ui| {
            icons::draw(ui, icon, 14.0, pal.primary);
            ui.column().max_w(STAGED_NAME_MAX_W).min_w(0).children(|ui| {
                name_rect = ui
                    .text(&att.name)
                    .truncate()
                    .tooltip(&att.name)
                    .text_size(12)
                    .font_medium()
                    .text_color(pal.on_surface)
                    .response()
                    .rect();
            });
            let (_, size_resp) = ui.row().children_with_response(|ui| {
                ui.text(format_bytes(att.size_bytes))
                    .mono()
                    .text_size(10.5)
                    .text_color(pal.on_surface_variant);
            });
            size_rect = size_resp.rect();
            let close_resp = ui
                .button("")
                .icon(&icons::bmp(BlinkIcon::X, pal.on_surface_variant))
                .icon_only()
                .small()
                .ghost()
                .tooltip(remove_tip)
                .response();
            close_rect = close_resp.rect();
            remove_clicked = close_resp.clicked();
        });

    StagedChipMetrics {
        chip: chip_resp.rect(),
        name: name_rect,
        size: size_rect,
        close: close_rect,
        remove_clicked,
    }
}

impl BlinkApp {
    pub(super) fn render_chat_composer(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        header_title: &str,
        attachment_dialog: (&'static str, Option<ConversationId>),
        act: &mut UiActions,
    ) {
        let action_cancel = self.i18n.t("action-cancel");
        let reply_prefix = self.i18n.t("reply-prefix");
        let attach_tip = self.i18n.t("attach-tip");
        let remove_attachment_tip = self.i18n.t("action-remove-attachment");
        let clip_push_tip = self.i18n.t("clip-push-tip");
        let composer_placeholder = self.i18n.t("composer-placeholder");
        let send_tip = self.i18n.t("send-tip");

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
                    act.send_clip = Some(cid);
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

        if let Some((cid, attachments)) = self
            .active_conv
            .and_then(|cid| self.pending_attachments.get_key_value(&cid))
        {
            ui.scroll()
                .flex_row()
                .w_fill()
                .h(52)
                .px(10)
                .py(6)
                .gap(8)
                .items_center()
                .rounded(14)
                .bg(pal.surface_low)
                .border(1, pal.glass_border)
                .children(|ui| {
                    for (idx, att) in attachments.iter().enumerate() {
                        let m = render_staged_attachment_chip(ui, pal, att, &remove_attachment_tip);
                        if m.remove_clicked {
                            act.remove_attachment = Some((*cid, idx));
                        }
                    }
                });
        }

        ui.row()
            .w_fill()
            .p(8)
            .gap(8)
            .items_end()
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                if ui
                    .button("")
                    .icon(&icons::bmp(BlinkIcon::Paperclip, pal.on_surface))
                    .icon_only()
                    .ghost()
                    .disabled(self.active_conv.is_none())
                    .tooltip(&attach_tip)
                    .clicked()
                {
                    ui.show_file_dialog(
                        attachment_dialog,
                        FileDialog::open_files().title(&attach_tip),
                    );
                }

                if clipboard_send_button(ui, pal, &clip_push_tip, self.active_conv.is_some()) {
                    act.send_clip = self.active_conv;
                }

                let prev_composer = self.composer_text.clone();
                // Inspect raw frame input directly: focused TextInput claims Key::Enter and
                // paste shortcuts, which causes `ui.shortcut_pressed(...)` to filter them out.
                let shift_enter = ui.input().shift
                    || ui
                        .input()
                        .shortcuts
                        .contains(&Shortcut::new(Key::Enter).shift());
                let shift_paste = ui.input().shift
                    || ui
                        .input()
                        .shortcuts
                        .contains(&Shortcut::command('v').shift());
                let input_resp = ui
                    .text_input(&mut self.composer_text)
                    .multiline(1)
                    .max_rows(6)
                    .placeholder(&composer_placeholder)
                    .w_fill()
                    .response();
                let enter_send = ui.key_pressed_on(&input_resp, Key::Enter) && !shift_enter;
                if enter_send {
                    // Undo the newline inserted by multiline TextInput on plain Enter-to-send.
                    self.composer_text = prev_composer.clone();
                    act.trigger_send = true;
                }
                let composer_changed = self.composer_text != prev_composer;
                if input_resp.pasted() {
                    let clip_image_png = ui.clipboard_image().map(|img| img.png().to_vec());
                    let clip_plain = ui.clipboard_text();
                    act.handle_composer_paste = Some(ComposerPasteAction {
                        prev_composer,
                        clip_image_png,
                        clip_plain,
                        shift_held: shift_paste,
                    });
                }
                if composer_changed && !enter_send {
                    self.sync_active_draft();
                    self.notify_typing_activity();
                }

                if ui
                    .button("")
                    .icon(&icons::bmp(BlinkIcon::ArrowUp, pal.on_primary))
                    .icon_only()
                    .primary()
                    .tooltip(&send_tip)
                    .clicked()
                {
                    act.trigger_send = true;
                }
            });
    }
}

#[cfg(test)]
#[path = "composer_tests.rs"]
mod tests;
