//! Dialogs: One-Tap Pairing QR & 2FA Encrypted Backup/Migration.

//! Modal dialogs: Global Command Palette (`Ctrl/Cmd+K`) and New Group / Manual QUIC Connect.

use crate::icons::{self, BlinkIcon};
use crate::state::{parse_totp_batch_uris, BlinkApp, UiActions};
use crate::theme::{check_circle, primary_pill_button, tonal_pill_button, DshPalette};
use cpui::Ui;


impl BlinkApp {
    pub(super) fn render_pairing_and_backup_dialogs(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        act: &mut UiActions,
    ) {
        let action_close = self.i18n.t("action-close");
        // ================================================================
        // DIALOG 8: One-Tap QR Direct-Connect & Pairing
        // ================================================================
        if act.open_pairing_qr {
            self.regenerate_pairing_qr();
            if self.pairing_qr_uri.is_some() {
                ui.open_dialog("pairing_qr_dialog");
            }
        }
        if self.pairing_qr_uri.is_none() {
            ui.close_dialog("pairing_qr_dialog");
        }
        let pair_qr_title = self.i18n.t("pair-qr-title");
        let pair_qr_desc = self.i18n.t("pair-qr-desc");
        let pair_qr_allow_self = self.i18n.t("pair-qr-allow-self");
        let pair_qr_refresh = self.i18n.t("pair-qr-refresh");
        let pair_qr_copy_uri = self.i18n.t("pair-qr-copy-uri");
        let pair_qr_uri_copied = self.i18n.t("pair-qr-uri-copied");

        ui.dialog("pairing_qr_dialog")
            .title(&pair_qr_title)
            .children(|ui| {
                ui.column().w_fill().gap(12).children(|ui| {
                    ui.text(&pair_qr_desc)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);

                    if let Some(ref bmp) = self.pairing_qr_bitmap {
                        ui.column()
                            .w_fill()
                            .items_center()
                            .gap(8)
                            .children(|ui| {
                                ui.column()
                                    .p(12)
                                    .rounded(14)
                                    .bg(cpui::Color::hex(0xFFFFFF))
                                    .border(1, pal.outline_variant)
                                    .items_center()
                                    .justify_center()
                                    .children(|ui| {
                                        ui.image(bmp).size(220.0, 220.0).alt(&pair_qr_title);
                                    });
                                if let Some(ref addr) = self.pairing_qr_addr {
                                    ui.row()
                                        .px(10)
                                        .py(4)
                                        .rounded(999)
                                        .bg(pal.surface_container)
                                        .border(1, pal.outline_variant)
                                        .items_center()
                                        .gap(6)
                                        .children(|ui| {
                                            icons::show(
                                                ui,
                                                BlinkIcon::Wifi,
                                                pal.on_surface_variant,
                                            );
                                            ui.text(addr)
                                                .mono()
                                                .text_size(11)
                                                .text_color(pal.on_surface_variant);
                                        });
                                }
                            });
                    }

                    let dark = pal.is_dark();
                    let (_, self_resp) = ui
                        .row()
                        .w_fill()
                        .px(12)
                        .py(9)
                        .gap(10)
                        .items_center()
                        .rounded(12)
                        .bg(if self.pairing_qr_allow_self {
                            pal.tint_soft(dark)
                        } else {
                            pal.surface_high
                        })
                        .border(
                            if self.pairing_qr_allow_self { 1.0 } else { 0.5 },
                            if self.pairing_qr_allow_self {
                                pal.tint_border(dark)
                            } else {
                                pal.subtle_border(dark)
                            },
                        )
                        .children_with_response(|ui| {
                            check_circle(ui, self.pairing_qr_allow_self, pal);
                            ui.text(&pair_qr_allow_self).text_size(12.5).font_semibold();
                        });
                    if self_resp.hovered() {
                        ui.set_cursor(cpui::CursorIcon::Pointer);
                    }
                    if self_resp.clicked() {
                        self.pairing_qr_allow_self = !self.pairing_qr_allow_self;
                        self.regenerate_pairing_qr();
                    }

                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                        if tonal_pill_button(
                            ui,
                            &pair_qr_refresh,
                            Some(BlinkIcon::RefreshCw),
                            pal,
                            Some(pal.primary),
                            false,
                        ) {
                            self.regenerate_pairing_qr();
                        }
                        if primary_pill_button(
                            ui,
                            &pair_qr_copy_uri,
                            Some(BlinkIcon::Copy),
                            pal,
                            self.pairing_qr_uri.is_some(),
                            false,
                        ) {
                            if let Some(ref uri) = self.pairing_qr_uri {
                                let _ = self.client.write_sensitive_clipboard_text(uri);
                                ui.copy_text(uri);
                                self.toast_msg = Some(pair_qr_uri_copied.clone());
                            }
                        }
                        ui.spacer();
                        if tonal_pill_button(ui, &action_close, None, pal, None, false) {
                            self.clear_pairing_qr();
                            ui.close_dialog("pairing_qr_dialog");
                        }
                    });
                });
            });
        if ui.dialog_dismissed("pairing_qr_dialog") {
            self.clear_pairing_qr();
        }

        // ================================================================
        // DIALOG 9: 2FA URI Migration (otpauth:// & Google Authenticator)
        // Encrypted backups are consolidated under Settings -> App Backup (BLINKBK2).
        // ================================================================
        if act.open_totp_backup {
            self.totp_backup_uri_input.clear();
            ui.open_dialog("totp_backup_dialog");
        }
        let backup_title = self.i18n.t("totp-backup-tab-migrate");
        let migrate_desc = self.i18n.t("totp-backup-migrate-desc");
        let ph_uri_input = self.i18n.t("totp-backup-uri-ph");
        let btn_uri_import = self.i18n.t("totp-backup-uri-import-btn");
        let btn_uri_export = self.i18n.t("totp-backup-uri-export-btn");
        let err_empty_export = self.i18n.t("totp-backup-empty-export");

        ui.dialog("totp_backup_dialog")
            .title(&backup_title)
            .children(|ui| {
                ui.column().w_fill().gap(12).children(|ui| {
                    let dark = pal.is_dark();
                    ui.column()
                        .w_fill()
                        .p(14)
                        .gap(10)
                        .rounded(16)
                        .bg(pal.surface_high)
                        .border(0.5, pal.subtle_border(dark))
                        .children(|ui| {
                            ui.text(&migrate_desc)
                                .text_size(12)
                                .text_color(pal.on_surface_variant);
                            ui.text_input(&mut self.totp_backup_uri_input)
                                .placeholder(&ph_uri_input)
                                .w_fill();
                            ui.row().w_fill().gap(8).children(|ui| {
                                if primary_pill_button(
                                    ui,
                                    &btn_uri_import,
                                    None,
                                    pal,
                                    true,
                                    false,
                                ) {
                                    let (migrations, uris) =
                                        parse_totp_batch_uris(&self.totp_backup_uri_input);
                                    let mut total_imported = 0u32;
                                    let mut total_dup = 0u32;
                                    let mut total_invalid = 0u32;
                                    let mut last_err: Option<String> = None;
                                    for m in migrations {
                                        match self
                                            .client
                                            .import_google_authenticator_migration(&m)
                                        {
                                            Ok(r) => {
                                                total_imported += r.imported;
                                                total_dup += r.skipped_duplicates;
                                                total_invalid += r.skipped_invalid;
                                            }
                                            Err(e) => {
                                                total_invalid += 1;
                                                last_err = Some(e.to_string());
                                            }
                                        }
                                    }
                                    if !uris.is_empty() {
                                        match self.client.import_totp_uris(&uris) {
                                            Ok(r) => {
                                                total_imported += r.imported;
                                                total_dup += r.skipped_duplicates;
                                                total_invalid += r.skipped_invalid;
                                            }
                                            Err(e) => last_err = Some(e.to_string()),
                                        }
                                    }
                                    if total_imported == 0
                                        && total_dup == 0
                                        && total_invalid == 0
                                    {
                                        if let Some(err) = last_err {
                                            self.toast_msg = Some(err);
                                        }
                                    } else {
                                        self.totp_backup_uri_input.clear();
                                        self.refresh_totp();
                                        let imported = total_imported.to_string();
                                        let dup = total_dup.to_string();
                                        let invalid = total_invalid.to_string();
                                        self.toast_msg = Some(self.i18n.t_vars(
                                            "totp-backup-imported",
                                            &[
                                                ("imported", &imported),
                                                ("dup", &dup),
                                                ("invalid", &invalid),
                                            ],
                                        ));
                                    }
                                }
                                if tonal_pill_button(
                                    ui,
                                    &btn_uri_export,
                                    Some(BlinkIcon::Copy),
                                    pal,
                                    Some(pal.primary),
                                    false,
                                ) {
                                    match self.client.export_totp_uris() {
                                        Ok(uris) if uris.is_empty() => {
                                            self.toast_msg = Some(err_empty_export.clone());
                                        }
                                        Ok(uris) => {
                                            let count = uris.len().to_string();
                                            let joined = uris.join("\n");
                                            let _ =
                                                self.client.write_sensitive_clipboard_text(&joined);
                                            ui.copy_text(&joined);
                                            self.toast_msg = Some(self.i18n.t_vars(
                                                "totp-backup-uris-copied",
                                                &[("count", &count)],
                                            ));
                                        }
                                        Err(e) => self.toast_msg = Some(e.to_string()),
                                    }
                                }
                            });
                        });

                    ui.row().w_fill().children(|ui| {
                        ui.spacer();
                        if tonal_pill_button(ui, &action_close, None, pal, None, false) {
                            self.totp_backup_uri_input.clear();
                            ui.close_dialog("totp_backup_dialog");
                        }
                    });
                });
            });
        if ui.dialog_dismissed("totp_backup_dialog") {
            self.totp_backup_uri_input.clear();
        }
    }
}
