//! Modal dialogs and lightbox overlays for BlinkIM Desktop.

mod app_backup;
mod group_and_chat;
mod image_preview;
mod pairing_and_backup;
mod totp;

use crate::state::{BlinkApp, UiActions};
use crate::theme::DshPalette;
use cpui::Ui;

impl BlinkApp {
    pub(crate) fn render_dialogs(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        act: &mut UiActions,
    ) {
        self.render_palette(ui, pal, act);
        self.render_group_and_chat_dialogs(ui, pal, act);
        self.render_image_preview_dialog(ui, pal, act);
        self.render_totp_dialogs(ui, pal, act);
        self.render_pairing_and_backup_dialogs(ui, pal, act);
        self.render_app_backup_dialog(ui, pal, act);
    }
}
