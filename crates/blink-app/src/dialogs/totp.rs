//! Dialogs: Add/Edit TOTP Entry & Confirm Delete TOTP.

//! Modal dialogs: Global Command Palette (`Ctrl/Cmd+K`) and New Group / Manual QUIC Connect.

use crate::state::{BlinkApp, UiActions};
use crate::theme::{
    destructive_pill_button, primary_pill_button, segmented_option, tonal_pill_button, DshPalette,
};
use cpui::Ui;


impl BlinkApp {
    pub(super) fn render_totp_dialogs(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        act: &mut UiActions,
    ) {
        // ================================================================
        // DIALOG 6: Add / Edit TOTP Entry
        // ================================================================
        if act.open_totp_add {
            self.totp_edit_id = None;
            self.totp_form_issuer.clear();
            self.totp_form_account.clear();
            self.totp_form_secret.clear();
            self.totp_form_note.clear();
            self.totp_form_algorithm = 0;
            self.totp_form_digits = 6;
            self.totp_form_period = 30;
            ui.open_dialog("totp_form_dialog");
        }
        if let Some(edit_id) = act.open_totp_edit.take() {
            if let Some(entry) = self.totp_codes.iter().find(|c| c.id == edit_id).cloned() {
                self.totp_edit_id = Some(edit_id);
                self.totp_form_issuer = entry.issuer;
                self.totp_form_account = entry.account;
                self.totp_form_secret.clear();
                self.totp_form_note = entry.note;
                self.totp_form_algorithm = entry.algorithm as u8;
                self.totp_form_digits = entry.digits;
                self.totp_form_period = entry.period;
                ui.open_dialog("totp_form_dialog");
            }
        }
        let is_edit_totp = self.totp_edit_id.is_some();
        let totp_dlg_title = self.i18n.t(if is_edit_totp {
            "totp-edit-title"
        } else {
            "totp-add-manual"
        });
        let action_cancel = self.i18n.t("action-cancel");
        let lbl_issuer = self.i18n.t("totp-field-issuer");
        let ph_issuer = self.i18n.t("totp-field-issuer-ph");
        let lbl_account = self.i18n.t("totp-field-account");
        let ph_account = self.i18n.t("totp-field-account-ph");
        let lbl_secret = self.i18n.t("totp-field-secret");
        let ph_secret = self.i18n.t("totp-field-secret-ph");
        let lbl_note = self.i18n.t("totp-field-note");
        let ph_note = self.i18n.t("totp-field-note-ph");
        let lbl_alg = self.i18n.t("totp-field-algorithm");
        let lbl_digits = self.i18n.t("totp-field-digits");
        let lbl_period = self.i18n.t("totp-field-period");
        let lbl_save = self.i18n.t("totp-save");
        let lbl_delete = self.i18n.t("totp-delete");

        ui.dialog("totp_form_dialog")
            .title(&totp_dlg_title)
            .children(|ui| {
                ui.column().w(440).gap(14).children(|ui| {
                    ui.column()
                        .w_fill()
                        .p(12)
                        .gap(8)
                        .rounded(12)
                        .bg(pal.surface_container)
                        .children(|ui| {
                    ui.text(&lbl_issuer)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                    ui.text_input(&mut self.totp_form_issuer)
                        .placeholder(&ph_issuer)
                        .w_fill();

                    ui.text(&lbl_account)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                    ui.text_input(&mut self.totp_form_account)
                        .placeholder(&ph_account)
                        .w_fill();

                    if !is_edit_totp {
                        ui.text(&lbl_secret)
                            .text_size(12)
                            .text_color(pal.on_surface_variant);
                        ui.text_input(&mut self.totp_form_secret)
                            .placeholder(&ph_secret)
                            .w_fill();

                        let dark = pal.is_dark();
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            ui.text(&lbl_alg)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                            ui.row()
                                .fill()
                                .p(3)
                                .gap(3)
                                .rounded(11)
                                .bg(pal.control_track(dark))
                                .border(0.5, pal.subtle_border(dark))
                                .children(|ui| {
                                    for (val, name) in
                                        [(0u8, "SHA-1"), (1u8, "SHA-256"), (2u8, "SHA-512")]
                                    {
                                        if segmented_option(
                                            ui,
                                            name,
                                            self.totp_form_algorithm == val,
                                            pal,
                                        ) {
                                            self.totp_form_algorithm = val;
                                        }
                                    }
                                });
                        });

                        ui.row().w_fill().items_center().gap(10).children(|ui| {
                            ui.row().fill().items_center().gap(6).children(|ui| {
                                ui.text(&lbl_digits)
                                    .text_size(11)
                                    .text_color(pal.on_surface_variant);
                                ui.row()
                                    .fill()
                                    .p(3)
                                    .gap(3)
                                    .rounded(11)
                                    .bg(pal.control_track(dark))
                                    .border(0.5, pal.subtle_border(dark))
                                    .children(|ui| {
                                        for d in [6u8, 8u8] {
                                            let label = format!("{d}");
                                            if segmented_option(
                                                ui,
                                                &label,
                                                self.totp_form_digits == d,
                                                pal,
                                            ) {
                                                self.totp_form_digits = d;
                                            }
                                        }
                                    });
                            });
                            ui.row().fill().items_center().gap(6).children(|ui| {
                                ui.text(&lbl_period)
                                    .text_size(11)
                                    .text_color(pal.on_surface_variant);
                                ui.row()
                                    .fill()
                                    .p(3)
                                    .gap(3)
                                    .rounded(11)
                                    .bg(pal.control_track(dark))
                                    .border(0.5, pal.subtle_border(dark))
                                    .children(|ui| {
                                        for p in [30u32, 60u32] {
                                            let label = format!("{p}s");
                                            if segmented_option(
                                                ui,
                                                &label,
                                                self.totp_form_period == p,
                                                pal,
                                            ) {
                                                self.totp_form_period = p;
                                            }
                                        }
                                    });
                            });
                        });
                    }

                    ui.text(&lbl_note)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                    ui.text_input(&mut self.totp_form_note)
                        .placeholder(&ph_note)
                        .w_fill();
                        });

                    ui.row().w_fill().gap(10).children(|ui| {
                        ui.column().fill().children(|ui| {
                            if tonal_pill_button(ui, &action_cancel, None, pal, None, true) {
                                self.totp_form_secret.clear();
                                self.totp_edit_id = None;
                                ui.close_dialog("totp_form_dialog");
                            }
                        });
                        ui.column().fill().children(|ui| {
                        if primary_pill_button(ui, &lbl_save, None, pal, true, true) {
                            let res = if let Some(edit_id) = self.totp_edit_id {
                                let pinned = self
                                    .totp_codes
                                    .iter()
                                    .find(|c| c.id == edit_id)
                                    .map(|c| c.pinned)
                                    .unwrap_or(false);
                                self.client
                                    .update_totp_entry(
                                        edit_id,
                                        self.totp_form_issuer.clone(),
                                        self.totp_form_account.clone(),
                                        self.totp_form_note.clone(),
                                        pinned,
                                    )
                                    .map(|_| "totp-toast-updated")
                            } else {
                                let raw_secret = self.totp_form_secret.trim().to_string();
                                if raw_secret.to_ascii_lowercase().starts_with("otpauth://") {
                                    let iss_ov = (!self.totp_form_issuer.trim().is_empty())
                                        .then(|| self.totp_form_issuer.clone());
                                    let acc_ov = (!self.totp_form_account.trim().is_empty())
                                        .then(|| self.totp_form_account.clone());
                                    self.client
                                        .add_totp_from_uri(
                                            &raw_secret,
                                            iss_ov,
                                            acc_ov,
                                            self.totp_form_note.clone(),
                                        )
                                        .map(|_| "totp-toast-added")
                                } else {
                                    self.client
                                        .add_totp_manual(
                                            self.totp_form_issuer.clone(),
                                            self.totp_form_account.clone(),
                                            raw_secret,
                                            blink_core::TotpAlgorithm::from_u8(
                                                self.totp_form_algorithm,
                                            ),
                                            self.totp_form_digits,
                                            self.totp_form_period,
                                            self.totp_form_note.clone(),
                                        )
                                        .map(|_| "totp-toast-added")
                                }
                            };
                            match res {
                                Ok(toast_key) => {
                                    self.totp_form_secret.clear();
                                    self.totp_edit_id = None;
                                    self.refresh_totp();
                                    self.toast_msg = Some(self.i18n.t(toast_key));
                                    ui.close_dialog("totp_form_dialog");
                                }
                                Err(e) => {
                                    self.toast_msg = Some(e.to_string());
                                }
                            }
                        }
                        });
                    });
                });
            });
        if ui.dialog_dismissed("totp_form_dialog") {
            self.totp_form_secret.clear();
            self.totp_edit_id = None;
        }

        // ================================================================
        // DIALOG 7: Confirm Delete TOTP Entry
        // ================================================================
        if let Some(target) = act.open_totp_delete.take() {
            self.totp_delete_target = Some(target);
            ui.open_dialog("totp_delete_dialog");
        }
        let totp_del_title = self.i18n.t("totp-delete-title");
        let totp_del_desc = self.i18n.t("totp-delete-desc");
        ui.dialog("totp_delete_dialog")
            .title(&totp_del_title)
            .children(|ui| {
                ui.column().w(380).gap(12).children(|ui| {
                    if let Some((_, ref name)) = self.totp_delete_target {
                        ui.text(name).font_semibold().text_size(14);
                    }
                    ui.text(&totp_del_desc)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                    ui.row().w_fill().gap(10).children(|ui| {
                        ui.column().fill().children(|ui| {
                            if tonal_pill_button(ui, &action_cancel, None, pal, None, true) {
                                self.totp_delete_target = None;
                                ui.close_dialog("totp_delete_dialog");
                            }
                        });
                        ui.column().fill().children(|ui| {
                            if destructive_pill_button(ui, &lbl_delete, None, pal, true) {
                                if let Some((id, _)) = self.totp_delete_target.take() {
                                    match self.client.delete_totp_entry(id) {
                                        Ok(_) => {
                                            self.refresh_totp();
                                            self.toast_msg =
                                                Some(self.i18n.t("totp-toast-deleted"));
                                        }
                                        Err(e) => self.toast_msg = Some(e.to_string()),
                                    }
                                }
                                ui.close_dialog("totp_delete_dialog");
                            }
                        });
                    });
                });
            });
        if ui.dialog_dismissed("totp_delete_dialog") {
            self.totp_delete_target = None;
        }

    }
}
