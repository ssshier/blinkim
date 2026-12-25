//! Modal dialog for signed cross-platform application updates.

use crate::icons::{self, BlinkIcon};
use crate::state::updater::release_note_lines;
use crate::state::{format_bytes, BlinkApp, CURRENT_VERSION};
use crate::theme::{primary_pill_button, tonal_pill_button, DshPalette};
use blink_core::UpdateStatus;
use cpui::Ui;

pub(crate) const APP_UPDATE_DIALOG_KEY: &str = "app_update_dialog";

fn download_percent(downloaded: u64, total: u64) -> (Option<f64>, u32) {
    if total == 0 {
        return (None, 0);
    }
    let ratio = (downloaded as f64 / total as f64).clamp(0.0, 1.0);
    (Some(ratio), (ratio * 100.0).round() as u32)
}

impl BlinkApp {
    pub(super) fn render_update_dialog(&mut self, ui: &mut Ui<'_>, pal: DshPalette) {
        if self.updater.dialog_open_requested {
            self.updater.dialog_open_requested = false;
            if !matches!(
                self.updater.status,
                UpdateStatus::Idle | UpdateStatus::Checking { .. }
            ) {
                ui.open_dialog(APP_UPDATE_DIALOG_KEY);
            }
        }
        if self.updater.dialog_close_requested {
            self.updater.dialog_close_requested = false;
            ui.close_dialog(APP_UPDATE_DIALOG_KEY);
        }

        let status = self.updater.status.clone();
        let dialog_title = match &status {
            UpdateStatus::Available { .. } => self.i18n.t("update-dialog-title-available"),
            UpdateStatus::Downloading { .. } => self.i18n.t("update-dialog-title-downloading"),
            UpdateStatus::ReadyToInstall { .. } => self.i18n.t("update-dialog-title-ready"),
            UpdateStatus::Failed { .. } => self.i18n.t("update-dialog-title-failed"),
            _ => self.i18n.t("update-settings-title"),
        };

        let mut do_download = false;
        let mut do_cancel = false;
        let mut do_restart = false;
        let mut do_later = false;
        let mut do_background = false;
        let mut do_retry = false;
        let mut do_close = false;

        ui.dialog(APP_UPDATE_DIALOG_KEY)
            .title(&dialog_title)
            .children(|ui| {
                let dark = pal.is_dark();
                ui.column().w_fill().gap(14).children(|ui| match &status {
                    UpdateStatus::Available { info } => {
                        render_version_header(ui, pal, &info.version, info.size_bytes, dark);
                        render_notes_box(
                            ui,
                            pal,
                            &self.i18n.t("update-release-notes-title"),
                            &info.release_notes,
                        );
                        ui.row().w_fill().gap(8).items_center().children(|ui| {
                            ui.spacer();
                            if tonal_pill_button(
                                ui,
                                &self.i18n.t("update-btn-later"),
                                None,
                                pal,
                                None,
                                false,
                            ) {
                                do_later = true;
                            }
                            if primary_pill_button(
                                ui,
                                &self.i18n.t("update-btn-update"),
                                Some(BlinkIcon::Download),
                                pal,
                                true,
                                false,
                            ) {
                                do_download = true;
                            }
                        });
                    }
                    UpdateStatus::Downloading {
                        info,
                        downloaded_bytes,
                        total_bytes,
                    } => {
                        render_version_header(ui, pal, &info.version, info.size_bytes, dark);
                        let (frac, pct) = download_percent(*downloaded_bytes, *total_bytes);
                        ui.column()
                            .w_fill()
                            .p(12)
                            .gap(8)
                            .rounded(14)
                            .bg(pal.surface_low)
                            .border(0.5, pal.outline_variant)
                            .children(|ui| {
                                ui.row().w_fill().items_center().gap(8).children(|ui| {
                                    ui.text(self.i18n.t("update-dialog-title-downloading"))
                                        .text_size(12.5)
                                        .font_medium()
                                        .text_color(pal.on_surface);
                                    ui.spacer();
                                    let stats = if *total_bytes > 0 {
                                        format!(
                                            "{} / {} ({pct}%)",
                                            format_bytes(*downloaded_bytes),
                                            format_bytes(*total_bytes)
                                        )
                                    } else {
                                        format_bytes(*downloaded_bytes)
                                    };
                                    ui.text(stats)
                                        .tabular_nums(true)
                                        .text_size(11.5)
                                        .text_color(pal.on_surface_variant);
                                });
                                ui.progress(frac).w_fill();
                            });
                        ui.row().w_fill().gap(8).items_center().children(|ui| {
                            ui.spacer();
                            if tonal_pill_button(
                                ui,
                                &self.i18n.t("update-btn-cancel"),
                                None,
                                pal,
                                None,
                                false,
                            ) {
                                do_cancel = true;
                            }
                            if primary_pill_button(
                                ui,
                                &self.i18n.t("update-btn-background"),
                                None,
                                pal,
                                true,
                                false,
                            ) {
                                do_background = true;
                            }
                        });
                    }
                    UpdateStatus::ReadyToInstall { info, .. } => {
                        render_version_header(ui, pal, &info.version, info.size_bytes, dark);
                        ui.row()
                            .w_fill()
                            .px(12)
                            .py(9)
                            .gap(8)
                            .items_center()
                            .rounded(14)
                            .bg(pal.badge_bg(pal.success, dark))
                            .border(0.5, pal.success.alpha(0.32))
                            .children(|ui| {
                                icons::show(ui, BlinkIcon::ShieldCheck, pal.success);
                                ui.text(self.i18n.t("update-ready-effective"))
                                    .text_size(12.5)
                                    .line_height(18.0)
                                    .font_medium()
                                    .text_color(pal.on_surface);
                            });
                        render_notes_box(
                            ui,
                            pal,
                            &self.i18n.t("update-release-notes-title"),
                            &info.release_notes,
                        );
                        ui.row().w_fill().gap(8).items_center().children(|ui| {
                            ui.spacer();
                            if tonal_pill_button(
                                ui,
                                &self.i18n.t("update-btn-later"),
                                None,
                                pal,
                                None,
                                false,
                            ) {
                                do_later = true;
                            }
                            if primary_pill_button(
                                ui,
                                &self.i18n.t("update-btn-restart-now"),
                                Some(BlinkIcon::RefreshCw),
                                pal,
                                true,
                                false,
                            ) {
                                do_restart = true;
                            }
                        });
                    }
                    UpdateStatus::Failed { message, .. } => {
                        ui.row()
                            .w_fill()
                            .p(12)
                            .gap(8)
                            .items_center()
                            .rounded(14)
                            .bg(pal.badge_bg(pal.error, dark))
                            .border(0.5, pal.error.alpha(0.32))
                            .children(|ui| {
                                icons::show(ui, BlinkIcon::CircleAlert, pal.error);
                                ui.column().fill().min_w(0).children(|ui| {
                                    ui.text(self.i18n.t_vars(
                                        "update-status-failed",
                                        &[("err", message.as_str())],
                                    ))
                                    .text_size(12.5)
                                    .line_height(18.0)
                                    .text_color(pal.on_surface);
                                });
                            });
                        ui.row().w_fill().gap(8).items_center().children(|ui| {
                            ui.spacer();
                            if tonal_pill_button(
                                ui,
                                &self.i18n.t("action-close"),
                                None,
                                pal,
                                None,
                                false,
                            ) {
                                do_close = true;
                            }
                            if primary_pill_button(
                                ui,
                                &self.i18n.t("update-btn-retry"),
                                Some(BlinkIcon::RefreshCw),
                                pal,
                                true,
                                false,
                            ) {
                                do_retry = true;
                            }
                        });
                    }
                    _ => {
                        ui.row().w_fill().justify_end().children(|ui| {
                            if tonal_pill_button(
                                ui,
                                &self.i18n.t("action-close"),
                                None,
                                pal,
                                None,
                                false,
                            ) {
                                do_close = true;
                            }
                        });
                    }
                });
            });

        if ui.dialog_dismissed(APP_UPDATE_DIALOG_KEY) {
            self.handle_update_dialog_dismissed();
        }
        if do_download {
            self.trigger_update_download();
        }
        if do_cancel {
            self.trigger_cancel_update_download();
        }
        if do_later {
            self.dismiss_update_for_later();
            ui.close_dialog(APP_UPDATE_DIALOG_KEY);
        }
        if do_background || do_close {
            ui.close_dialog(APP_UPDATE_DIALOG_KEY);
        }
        if do_restart {
            ui.close_dialog(APP_UPDATE_DIALOG_KEY);
            self.trigger_restart_to_update();
        }
        if do_retry {
            self.trigger_manual_update_check();
        }
    }
}

fn render_version_header(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    target_version: &str,
    size_bytes: u64,
    dark: bool,
) {
    ui.row().w_fill().items_center().gap(8).children(|ui| {
        ui.row()
            .px(10)
            .py(4)
            .rounded_full()
            .bg(pal.tint_soft(dark))
            .children(|ui| {
                ui.text(format!("v{CURRENT_VERSION} → v{target_version}"))
                    .tabular_nums(true)
                    .text_size(12)
                    .font_medium()
                    .text_color(pal.primary);
            });
        ui.spacer();
        if size_bytes > 0 {
            ui.text(format_bytes(size_bytes))
                .tabular_nums(true)
                .text_size(11.5)
                .text_color(pal.on_surface_variant);
        }
    });
}

fn render_notes_box(ui: &mut Ui<'_>, pal: DshPalette, heading: &str, raw_notes: &str) {
    let items = release_note_lines(raw_notes);
    if items.is_empty() {
        return;
    }
    ui.column()
        .w_fill()
        .p(12)
        .gap(8)
        .rounded(14)
        .bg(pal.surface_low)
        .border(0.5, pal.outline_variant)
        .children(|ui| {
            ui.text(heading)
                .text_size(11.5)
                .font_semibold()
                .text_color(pal.on_surface_variant);
            ui.column().w_fill().gap(6).children(|ui| {
                for line in items {
                    ui.row().w_fill().gap(8).items_start().children(|ui| {
                        ui.column()
                            .w(5)
                            .h(5)
                            .mt(7)
                            .rounded_full()
                            .bg(pal.primary);
                        ui.column().fill().min_w(0).children(|ui| {
                            ui.text(line)
                                .text_size(12.5)
                                .line_height(18.5)
                                .text_color(pal.on_surface);
                        });
                    });
                }
            });
        });
}
