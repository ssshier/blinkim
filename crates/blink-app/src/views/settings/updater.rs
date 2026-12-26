//! Settings "App Update" card (version info, zero-telemetry notice, auto-check toggle, controls).

use crate::icons::BlinkIcon;
use crate::state::updater::release_note_lines;
use crate::state::{format_bytes, BlinkApp, CURRENT_VERSION};
use crate::theme::{primary_pill_button, toggle_switch, tonal_pill_button, DshPalette};
use blink_core::UpdateStatus;
use cpui::Ui;

pub(super) fn download_percent(downloaded: u64, total: u64) -> (Option<f64>, u32) {
    if total == 0 {
        return (None, 0);
    }
    let ratio = (downloaded as f64 / total as f64).clamp(0.0, 1.0);
    (Some(ratio), (ratio * 100.0).round() as u32)
}

impl BlinkApp {
    /// Renders the "App Update" card inside the Settings view.
    pub(crate) fn render_settings_update_card(&mut self, ui: &mut Ui<'_>, pal: DshPalette) {
        let dark = pal.is_dark();
        let status = self.updater.status.clone();
        let is_checking = matches!(status, UpdateStatus::Checking { .. });
        let is_downloading = matches!(status, UpdateStatus::Downloading { .. });

        let mut do_check = false;
        let mut do_download = false;
        let mut do_cancel = false;
        let mut do_restart = false;
        let mut do_later = false;
        let mut toggle_auto = false;

        ui.column()
            .w_fill()
            .p(18)
            .gap(12)
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.row().w_fill().items_center().gap(10).children(|ui| {
                    ui.column().fill().min_w(0).gap(2).children(|ui| {
                        ui.text(self.i18n.t("update-settings-title"))
                            .text_size(14)
                            .font_semibold();
                        ui.text(self.i18n.t_vars(
                            "update-current-version",
                            &[("version", CURRENT_VERSION)],
                        ))
                        .mono()
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                        ui.text(self.i18n.t("update-privacy-caption"))
                            .text_size(11)
                            .text_color(pal.on_surface_variant);
                    });
                    let check_label = if is_checking {
                        self.i18n.t("update-status-checking")
                    } else {
                        self.i18n.t("update-btn-manual-check")
                    };
                    if primary_pill_button(
                        ui,
                        &check_label,
                        Some(BlinkIcon::RefreshCw),
                        pal,
                        !is_checking && !is_downloading,
                        false,
                    ) {
                        do_check = true;
                    }
                });

                ui.row()
                    .w_fill()
                    .px(14)
                    .py(10)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(0.5, pal.outline_variant)
                    .children(|ui| {
                        ui.text(self.i18n.t("update-auto-check-label"))
                            .text_size(13)
                            .font_medium()
                            .text_color(pal.on_surface);
                        ui.spacer();
                        if toggle_switch(ui, self.auto_check_updates, pal) {
                            toggle_auto = true;
                        }
                    });

                match &status {
                    UpdateStatus::Idle if self.updater.up_to_date_checked => {
                        ui.text(self.i18n.t("update-status-up-to-date"))
                            .text_size(12)
                            .text_color(pal.success);
                    }
                    UpdateStatus::Available { info } => {
                        ui.column()
                            .w_fill()
                            .p(14)
                            .gap(8)
                            .rounded(14)
                            .bg(pal.surface_low)
                            .border(1, pal.tint_border(dark))
                            .children(|ui| {
                                ui.row().w_fill().items_center().gap(8).children(|ui| {
                                    ui.text(format!("v{}", info.version))
                                        .mono()
                                        .text_size(13)
                                        .font_semibold()
                                        .text_color(pal.primary);
                                    if info.size_bytes > 0 {
                                        ui.text(format_bytes(info.size_bytes))
                                            .mono()
                                            .text_size(11)
                                            .text_color(pal.on_surface_variant);
                                    }
                                    ui.spacer();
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
                                let notes = release_note_lines(&info.release_notes);
                                if !notes.is_empty() {
                                    ui.text(self.i18n.t("update-release-notes-title"))
                                        .text_size(11.5)
                                        .font_semibold()
                                        .text_color(pal.on_surface_variant);
                                    for line in notes {
                                        ui.text(format!("• {line}"))
                                            .text_size(12)
                                            .line_height(18.0)
                                            .text_color(pal.on_surface);
                                    }
                                }
                            });
                    }
                    UpdateStatus::Downloading {
                        info,
                        downloaded_bytes,
                        total_bytes,
                    } => {
                        let (frac, pct) = download_percent(*downloaded_bytes, *total_bytes);
                        ui.column()
                            .w_fill()
                            .p(14)
                            .gap(8)
                            .rounded(14)
                            .bg(pal.surface_low)
                            .border(1, pal.tint_border(dark))
                            .children(|ui| {
                                ui.row().w_fill().items_center().gap(8).children(|ui| {
                                    ui.text(format!("v{}", info.version))
                                        .mono()
                                        .text_size(13)
                                        .font_semibold()
                                        .text_color(pal.primary);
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
                                        .mono()
                                        .text_size(11.5)
                                        .text_color(pal.on_surface_variant);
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
                                });
                                ui.progress(frac).w_fill();
                            });
                    }
                    UpdateStatus::ReadyToInstall { info, .. } => {
                        ui.column()
                            .w_fill()
                            .p(14)
                            .gap(8)
                            .rounded(14)
                            .bg(pal.surface_low)
                            .border(1, pal.tint_border(dark))
                            .children(|ui| {
                                ui.row().w_fill().items_center().gap(8).children(|ui| {
                                    ui.column().fill().min_w(0).gap(2).children(|ui| {
                                        ui.text(format!("v{}", info.version))
                                            .mono()
                                            .text_size(13)
                                            .font_semibold()
                                            .text_color(pal.success);
                                        ui.text(self.i18n.t("update-ready-effective"))
                                            .text_size(12)
                                            .text_color(pal.on_surface);
                                    });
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
                                let notes = release_note_lines(&info.release_notes);
                                if !notes.is_empty() {
                                    ui.text(self.i18n.t("update-release-notes-title"))
                                        .text_size(11.5)
                                        .font_semibold()
                                        .text_color(pal.on_surface_variant);
                                    for line in notes {
                                        ui.text(format!("• {line}"))
                                            .text_size(12)
                                            .line_height(18.0)
                                            .text_color(pal.on_surface);
                                    }
                                }
                            });
                    }
                    UpdateStatus::Failed { message, .. } => {
                        ui.row().w_fill().items_center().gap(10).children(|ui| {
                            ui.column().fill().min_w(0).children(|ui| {
                                ui.text(self.i18n.t_vars(
                                    "update-status-failed",
                                    &[("err", message.as_str())],
                                ))
                                .text_size(12)
                                .text_color(pal.error);
                            });
                            if tonal_pill_button(
                                ui,
                                &self.i18n.t("update-btn-retry"),
                                Some(BlinkIcon::RefreshCw),
                                pal,
                                None,
                                false,
                            ) {
                                do_check = true;
                            }
                        });
                    }
                    _ => {}
                }
            });

        if do_check {
            self.trigger_manual_update_check();
        }
        if do_download {
            self.trigger_update_download();
        }
        if do_cancel {
            self.trigger_cancel_update_download();
        }
        if do_later {
            self.dismiss_update_for_later();
        }
        if do_restart {
            self.trigger_restart_to_update();
        }
        if toggle_auto {
            self.auto_check_updates = !self.auto_check_updates;
            self.save_prefs();
        }
    }
}
