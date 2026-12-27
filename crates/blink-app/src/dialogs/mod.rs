//! Modal dialogs and lightbox overlays for BlinkIM Desktop.

mod app_backup;
mod app_update;
mod group_and_chat;
mod image_preview;
mod pairing_and_backup;
mod quick_drop_share;
mod reaction_picker;
mod totp;

use crate::state::{BlinkApp, UiActions};
use crate::theme::DshPalette;
use cpui::Ui;

impl BlinkApp {
    pub(crate) fn has_open_dialog(ui: &Ui<'_>) -> bool {
        const DIALOG_KEYS: [&str; 14] = [
            "cmd_palette",
            "new_chat_dialog",
            "invite_group_dialog",
            "forward_msg_dialog",
            reaction_picker::REACT_PICKER_DIALOG_KEY,
            "image_preview_dialog",
            "totp_form_dialog",
            "totp_delete_dialog",
            "pairing_qr_dialog",
            "totp_backup_dialog",
            "app_backup_dialog",
            "app_backup_replace_confirm",
            app_update::APP_UPDATE_DIALOG_KEY,
            quick_drop_share::QUICK_DROP_SHARE_DIALOG_KEY,
        ];
        DIALOG_KEYS.iter().any(|key| ui.is_dialog_open(key))
    }

    pub(crate) fn render_dialogs(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        act: &mut UiActions,
    ) {
        self.render_palette(ui, pal, act);
        self.render_group_and_chat_dialogs(ui, pal, act);
        self.render_reaction_picker_dialog(ui, pal, act);
        self.render_image_preview_dialog(ui, pal, act);
        self.render_totp_dialogs(ui, pal, act);
        self.render_pairing_and_backup_dialogs(ui, pal, act);
        self.render_app_backup_dialog(ui, pal, act);
        self.render_update_dialog(ui, pal);
        self.render_quick_drop_share_dialog(ui, pal);
    }
}
