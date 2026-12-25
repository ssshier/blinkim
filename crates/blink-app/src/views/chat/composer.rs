//! ZONE 3 Composer: Pending clipboard confirm, reply bar, staged attachments, and message input.

use super::helpers::clipboard_send_button;
use crate::icons::{self, BlinkIcon};
use crate::state::{format_bytes, BlinkApp, UiActions};
use crate::theme::DshPalette;
use blink_core::ConversationId;
use cpui::{FileDialog, Key, Ui};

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
                .h(54)
                .px(12)
                .py(6)
                .gap(8)
                .items_center()
                .rounded(14)
                .bg(pal.surface_low)
                .border(1, pal.glass_border)
                .children(|ui| {
                    for (idx, att) in attachments.iter().enumerate() {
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
                                icons::show(
                                    ui,
                                    if att.is_image {
                                        BlinkIcon::Image
                                    } else {
                                        BlinkIcon::File
                                    },
                                    pal.primary,
                                );
                                ui.text(&att.name)
                                    .truncate()
                                    .tooltip(&att.name)
                                    .text_size(12)
                                    .font_semibold()
                                    .text_color(pal.on_surface);
                                ui.text(format_bytes(att.size_bytes))
                                    .mono()
                                    .text_size(10)
                                    .text_color(pal.on_surface_variant);
                                if ui
                                    .button("×")
                                    .small()
                                    .ghost()
                                    .tooltip(&remove_attachment_tip)
                                    .clicked()
                                {
                                    act.remove_attachment = Some((*cid, idx));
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
                let input_resp = ui
                    .text_input(&mut self.composer_text)
                    .placeholder(&composer_placeholder)
                    .w_fill()
                    .response();
                let composer_changed = self.composer_text != prev_composer;
                if input_resp.pasted() {
                    let clip_image_png = ui.clipboard_image().map(|img| img.png().to_vec());
                    act.handle_composer_paste = Some((prev_composer, clip_image_png));
                }
                if composer_changed {
                    self.sync_active_draft();
                    self.notify_typing_activity();
                }
                if ui.key_pressed_on(&input_resp, Key::Enter) {
                    act.trigger_send = true;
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
