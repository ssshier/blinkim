//! Dialog: Application-level encrypted backup & restore (`.blinkbackup` v2 / `BLINKBK2`).

use crate::icons::BlinkIcon;
use crate::state::{BlinkApp, UiActions};
use crate::theme::{
    check_circle, destructive_pill_button, primary_pill_button, segmented_option,
    tonal_pill_button, DshPalette,
};
use blink_core::{current_wall_ms, default_backup_filename, AppBackupScope};
use blink_sdk::inspect_app_backup_file;
use cpui::{FileDialog, FileDialogOutcome, Ui};
use std::path::Path;

impl BlinkApp {
    fn remember_backup_dir(&mut self, path: &Path) {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                self.last_backup_dir = Some(parent.to_string_lossy().to_string());
                self.save_prefs();
            }
        }
    }

    pub(super) fn render_app_backup_dialog(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        act: &mut UiActions,
    ) {
        if let Some(FileDialogOutcome::Chosen(paths)) = ui.file_dialog_outcome("app_backup_save") {
            if let Some(path) = paths.first() {
                let scope = AppBackupScope {
                    include_identity: self.app_backup.include_identity,
                    include_blobs: self.app_backup.include_blobs,
                    include_clipboard: self.app_backup.include_clipboard,
                };
                match self.client.export_app_backup_to_file(
                    path,
                    &self.app_backup.passphrase,
                    &scope,
                ) {
                    Ok(_) => {
                        self.remember_backup_dir(path);
                        let path_str = path.to_string_lossy().to_string();
                        self.toast_msg = Some(
                            self.i18n
                                .t_vars("app-backup-exported", &[("path", &path_str)]),
                        );
                        self.app_backup.clear_secrets();
                        ui.close_dialog("app_backup_dialog");
                    }
                    Err(e) => self.toast_msg = Some(e.to_string()),
                }
            }
        }

        if let Some(FileDialogOutcome::Chosen(paths)) = ui.file_dialog_outcome("app_backup_open") {
            if let Some(path) = paths.first() {
                match inspect_app_backup_file(path, &self.app_backup.passphrase) {
                    Ok(summary) => {
                        self.remember_backup_dir(path);
                        self.app_backup.selected_path = Some(path.clone());
                        self.app_backup.summary = Some(summary);
                    }
                    Err(e) => {
                        self.app_backup.selected_path = None;
                        self.app_backup.summary = None;
                        self.toast_msg = Some(e.to_string());
                    }
                }
            }
        }

        if act.open_app_backup {
            self.app_backup.clear_secrets();
            ui.open_dialog("app_backup_dialog");
        }

        let action_close = self.i18n.t("action-close");
        let title = self.i18n.t("app-backup-title");
        let tab_export = self.i18n.t("app-backup-tab-export");
        let tab_restore = self.i18n.t("app-backup-tab-restore");
        let export_desc = self.i18n.t("app-backup-export-desc");
        let restore_desc = self.i18n.t("app-backup-restore-desc");
        let ph_pass = self.i18n.t("app-backup-passphrase");
        let ph_pass_confirm = self.i18n.t("app-backup-passphrase-confirm");
        let lbl_identity = self.i18n.t("app-backup-include-identity");
        let lbl_clipboard = self.i18n.t("app-backup-include-clipboard");
        let lbl_blobs = self.i18n.t("app-backup-include-blobs");
        let btn_export = self.i18n.t("app-backup-export-btn");
        let btn_inspect = self.i18n.t("app-backup-inspect-btn");
        let btn_merge = self.i18n.t("app-backup-merge-btn");
        let btn_replace = self.i18n.t("app-backup-replace-btn");
        let replace_confirm_title = self.i18n.t("app-backup-replace-confirm-title");
        let replace_confirm_btn = self.i18n.t("app-backup-replace-confirm-btn");
        let replace_warn = self.i18n.t("app-backup-replace-warn");
        let action_cancel = self.i18n.t("action-cancel");
        let err_short = self.i18n.t("app-backup-err-short");
        let err_mismatch = self.i18n.t("app-backup-err-mismatch");

        ui.dialog("app_backup_dialog")
            .title(&title)
            .children(|ui| {
                ui.column().w_fill().gap(12).children(|ui| {
                    let dark = pal.is_dark();
                    ui.row()
                        .w_fill()
                        .p(3)
                        .gap(3)
                        .rounded(12)
                        .bg(pal.control_track(dark))
                        .border(0.5, pal.subtle_border(dark))
                        .children(|ui| {
                            for (idx, label) in [(0u8, &tab_export), (1u8, &tab_restore)] {
                                if segmented_option(ui, label, self.app_backup.tab == idx, pal) {
                                    self.app_backup.tab = idx;
                                }
                            }
                        });

                    ui.column()
                        .w_fill()
                        .p(14)
                        .gap(10)
                        .rounded(16)
                        .bg(pal.surface_high)
                        .border(0.5, pal.subtle_border(dark))
                        .children(|ui| match self.app_backup.tab {
                            0 => {
                                ui.text(&export_desc)
                                    .text_size(12)
                                    .text_color(pal.on_surface_variant);
                                ui.text_input(&mut self.app_backup.passphrase)
                                    .placeholder(&ph_pass)
                                    .password()
                                    .w_fill();
                                ui.text_input(&mut self.app_backup.passphrase_confirm)
                                    .placeholder(&ph_pass_confirm)
                                    .password()
                                    .w_fill();
                                self.app_backup_toggle_row(
                                    ui,
                                    pal,
                                    dark,
                                    &lbl_identity,
                                    self.app_backup.include_identity,
                                    |s| s.app_backup.include_identity = !s.app_backup.include_identity,
                                );
                                self.app_backup_toggle_row(
                                    ui,
                                    pal,
                                    dark,
                                    &lbl_clipboard,
                                    self.app_backup.include_clipboard,
                                    |s| {
                                        s.app_backup.include_clipboard =
                                            !s.app_backup.include_clipboard
                                    },
                                );
                                self.app_backup_toggle_row(
                                    ui,
                                    pal,
                                    dark,
                                    &lbl_blobs,
                                    self.app_backup.include_blobs,
                                    |s| s.app_backup.include_blobs = !s.app_backup.include_blobs,
                                );
                                if primary_pill_button(
                                    ui,
                                    &btn_export,
                                    Some(BlinkIcon::Download),
                                    pal,
                                    true,
                                    true,
                                ) {
                                    if self.app_backup.passphrase.trim().chars().count() < 8 {
                                        self.toast_msg = Some(err_short.clone());
                                    } else if self.app_backup.passphrase
                                        != self.app_backup.passphrase_confirm
                                    {
                                        self.toast_msg = Some(err_mismatch.clone());
                                    } else {
                                        let dev_name = self.client.device_name();
                                        let file_name = default_backup_filename(
                                            Some(&dev_name),
                                            current_wall_ms(),
                                        );
                                        let mut dlg = FileDialog::save_file()
                                            .title(&btn_export)
                                            .file_name(&file_name)
                                            .filter("BlinkIM Backup", &["blinkbackup"]);
                                        if let Some(ref dir) = self.last_backup_dir {
                                            dlg = dlg.directory(dir);
                                        }
                                        ui.show_file_dialog("app_backup_save", dlg);
                                    }
                                }
                            }
                            _ => {
                                ui.text(&restore_desc)
                                    .text_size(12)
                                    .text_color(pal.on_surface_variant);
                                ui.text_input(&mut self.app_backup.passphrase)
                                    .placeholder(&ph_pass)
                                    .password()
                                    .w_fill();
                                if primary_pill_button(
                                    ui,
                                    &btn_inspect,
                                    Some(BlinkIcon::Folder),
                                    pal,
                                    true,
                                    true,
                                ) {
                                    if self.app_backup.passphrase.trim().chars().count() < 8 {
                                        self.toast_msg = Some(err_short.clone());
                                    } else {
                                        let mut dlg = FileDialog::open_file()
                                            .title(&btn_inspect)
                                            .filter("BlinkIM Backup", &["blinkbackup"]);
                                        if let Some(ref dir) = self.last_backup_dir {
                                            dlg = dlg.directory(dir);
                                        }
                                        ui.show_file_dialog("app_backup_open", dlg);
                                    }
                                }
                                if let Some(summary) = self.app_backup.summary.clone() {
                                    let ver = summary.format_version.to_string();
                                    let devices = summary.device_count.to_string();
                                    let convs = summary.conversation_count.to_string();
                                    let msgs = summary.message_count.to_string();
                                    let totp = summary.totp_count.to_string();
                                    let clips = summary.clipboard_count.to_string();
                                    let blobs = summary.blob_count.to_string();
                                    let sum_title = self
                                        .i18n
                                        .t_vars("app-backup-summary-title", &[("version", &ver)]);
                                    let sum_counts = self.i18n.t_vars(
                                        "app-backup-summary-counts",
                                        &[
                                            ("devices", &devices),
                                            ("convs", &convs),
                                            ("msgs", &msgs),
                                            ("totp", &totp),
                                            ("clips", &clips),
                                            ("blobs", &blobs),
                                        ],
                                    );
                                    let id_note = if summary.includes_identity {
                                        self.i18n.t("app-backup-summary-id-yes")
                                    } else {
                                        self.i18n.t("app-backup-summary-id-no")
                                    };
                                    ui.column()
                                        .w_fill()
                                        .p(12)
                                        .gap(6)
                                        .rounded(12)
                                        .bg(pal.surface_low)
                                        .border(0.5, pal.subtle_border(dark))
                                        .children(|ui| {
                                            ui.text(&sum_title).text_size(12.5).font_semibold();
                                            ui.text(&sum_counts)
                                                .text_size(11.5)
                                                .text_color(pal.on_surface_variant);
                                            ui.text(&id_note)
                                                .text_size(11.5)
                                                .text_color(pal.primary);
                                            if summary.includes_identity {
                                                ui.text(&replace_warn)
                                                    .text_size(11)
                                                    .text_color(pal.on_surface_variant);
                                            }
                                        });
                                    ui.row().w_fill().gap(8).children(|ui| {
                                        if primary_pill_button(
                                            ui,
                                            &btn_merge,
                                            None,
                                            pal,
                                            true,
                                            false,
                                        ) {
                                            if let Some(path) =
                                                self.app_backup.selected_path.clone()
                                            {
                                                match self.client.merge_app_backup_file(
                                                    &path,
                                                    &self.app_backup.passphrase,
                                                ) {
                                                    Ok(r) => {
                                                        let c = r.conversations_imported.to_string();
                                                        let m = r.messages_imported.to_string();
                                                        let t = r.totp_imported.to_string();
                                                        let d =
                                                            r.totp_skipped_duplicates.to_string();
                                                        let b = r.blobs_restored.to_string();
                                                        self.toast_msg = Some(self.i18n.t_vars(
                                                            "app-backup-merged",
                                                            &[
                                                                ("convs", &c),
                                                                ("msgs", &m),
                                                                ("totp", &t),
                                                                ("dup", &d),
                                                                ("blobs", &b),
                                                            ],
                                                        ));
                                                        self.refresh();
                                                        self.app_backup.clear_secrets();
                                                        ui.close_dialog("app_backup_dialog");
                                                    }
                                                    Err(e) => {
                                                        self.toast_msg = Some(e.to_string());
                                                    }
                                                }
                                            }
                                        }
                                        if summary.includes_identity
                                            && tonal_pill_button(
                                                ui,
                                                &btn_replace,
                                                None,
                                                pal,
                                                Some(pal.error),
                                                false,
                                            )
                                        {
                                            ui.open_dialog("app_backup_replace_confirm");
                                        }
                                    });
                                }
                            }
                        });

                    ui.row().w_fill().children(|ui| {
                        ui.spacer();
                        if tonal_pill_button(ui, &action_close, None, pal, None, false) {
                            self.app_backup.clear_secrets();
                            ui.close_dialog("app_backup_replace_confirm");
                            ui.close_dialog("app_backup_dialog");
                        }
                    });
                });
            });
        if ui.dialog_dismissed("app_backup_dialog") {
            self.app_backup.clear_secrets();
            ui.close_dialog("app_backup_replace_confirm");
        }

        ui.dialog("app_backup_replace_confirm")
            .title(&replace_confirm_title)
            .children(|ui| {
                ui.column().w_fill().gap(12).children(|ui| {
                    ui.text(&replace_warn)
                        .text_size(12.5)
                        .text_color(pal.on_surface_variant);
                    ui.row().w_fill().gap(8).children(|ui| {
                        ui.spacer();
                        if tonal_pill_button(ui, &action_cancel, None, pal, None, false) {
                            ui.close_dialog("app_backup_replace_confirm");
                        }
                        if destructive_pill_button(
                            ui,
                            &replace_confirm_btn,
                            None,
                            pal,
                            false,
                        ) {
                            ui.close_dialog("app_backup_replace_confirm");
                            if let Some(path) = self.app_backup.selected_path.clone() {
                                let pass = self.app_backup.passphrase.clone();
                                match self.replace_identity_and_reload(&path, &pass) {
                                    Ok(reloaded) => {
                                        let key = if reloaded {
                                            "app-backup-replaced-reloaded"
                                        } else {
                                            "app-backup-replaced"
                                        };
                                        self.toast_msg = Some(self.i18n.t(key));
                                        self.app_backup.clear_secrets();
                                        ui.close_dialog("app_backup_dialog");
                                    }
                                    Err(msg) => {
                                        self.toast_msg = Some(msg);
                                    }
                                }
                            }
                        }
                    });
                });
            });
    }

    fn app_backup_toggle_row(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        dark: bool,
        label: &str,
        checked: bool,
        toggle: impl FnOnce(&mut Self),
    ) {
        let (_, resp) = ui
            .row()
            .w_fill()
            .px(10)
            .py(8)
            .gap(10)
            .items_center()
            .rounded(12)
            .bg(if checked {
                pal.tint_soft(dark)
            } else {
                pal.surface_low
            })
            .border(
                if checked { 1.0 } else { 0.5 },
                if checked {
                    pal.tint_border(dark)
                } else {
                    pal.subtle_border(dark)
                },
            )
            .children_with_response(|ui| {
                check_circle(ui, checked, pal);
                ui.text(label).text_size(12);
            });
        if resp.hovered() {
            ui.set_cursor(cpui::CursorIcon::Pointer);
        }
        if resp.clicked() {
            toggle(self);
        }
    }
}
