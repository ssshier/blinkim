//! VIEW 1: 主对话工作台 (Floating Mist Glass 4-Zone Layout)

mod bubble_file;
mod bubble_media;
#[cfg(test)]
mod bubble_overflow_tests;
mod bubble_text;
mod composer;
mod drawer;
mod header;
mod helpers;
mod message_menu;
mod message_prepare;
mod sidebar;
mod system_row;
mod timeline;

use crate::state::{BlinkApp, UiActions};
use crate::theme::DshPalette;
use blink_core::{ConversationType, DeviceId};
use cpui::{FileDialogOutcome, Ui};

impl BlinkApp {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_chat_workspace(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        self_id: DeviceId,
        self_fp: &str,
        _local_addr: std::net::SocketAddr,
        files_hovering: bool,
        act: &mut UiActions,
    ) {
        // The native picker returns in a later frame. Only accept it in the originating chat.
        let attachment_dialog = ("chat-attachments", self.active_conv);
        match ui.file_dialog_outcome(attachment_dialog) {
            Some(FileDialogOutcome::Chosen(paths)) => {
                for path in paths {
                    self.stage_file(path.clone());
                }
            }
            Some(FileDialogOutcome::Unavailable) => {
                self.toast_msg = Some(self.i18n.t("toast-drag-hint"));
            }
            _ => {}
        }

        self.render_chat_sidebar(ui, pal, self_id, act);

        // ZONE 3: Elastic Center Main Chat Area (Floating Glass Cards)
        let active_summary = self
            .conversations
            .iter()
            .find(|c| Some(c.conv_id) == self.active_conv)
            .cloned();
        let badge_self = self.i18n.t("badge-self-cluster");
        let header_title = match active_summary.as_ref() {
            Some(c) if c.conv_type == ConversationType::SelfCluster => badge_self,
            Some(c) => c.title.clone(),
            None => "BlinkIM".to_string(),
        };

        ui.column().fill().gap(10).children(|ui| {
            self.render_chat_header(ui, pal, self_id, self_fp, files_hovering, act);
            self.render_chat_timeline(ui, pal, self_id, &active_summary, act);
            self.render_chat_composer(ui, pal, &header_title, attachment_dialog, act);
        });

        self.render_chat_drawer(ui, pal, self_id, self_fp, act);
    }
}
