//! Non-intrusive title-bar update pill and floating update banner.

use super::updater::download_percent;
use crate::icons::{self, BlinkIcon};
use crate::state::{format_bytes, BlinkApp};
use crate::theme::{primary_pill_button, tonal_pill_button, DshPalette};
use blink_core::UpdateStatus;
use cpui::Ui;

impl BlinkApp {
    /// Renders a compact non-intrusive update pill in the title bar.
    pub(crate) fn render_title_bar_update_pill(&mut self, ui: &mut Ui<'_>, pal: DshPalette) {
        let dark = pal.is_dark();
        let status = self.updater.status.clone();
        match status {
            UpdateStatus::Available { info } => {
                let tip = self.i18n.t_vars(
                    "update-banner-available",
                    &[("version", info.version.as_str())],
                );
                if ui
                    .button(format!("v{}", info.version))
                    .icon(&icons::bmp(BlinkIcon::Download, pal.on_primary))
                    .small()
                    .primary()
                    .tooltip(tip)
                    .clicked()
                {
                    self.updater.banner_expanded = !self.updater.banner_expanded;
                }
            }
            UpdateStatus::Downloading {
                info,
                downloaded_bytes,
                total_bytes,
            } => {
                let (_, pct) = download_percent(downloaded_bytes, total_bytes);
                let label = if total_bytes > 0 {
                    format!("{pct}%")
                } else {
                    "…".to_string()
                };
                let tip = if total_bytes > 0 {
                    let pct_str = pct.to_string();
                    self.i18n.t_vars(
                        "update-banner-downloading",
                        &[("version", info.version.as_str()), ("percent", &pct_str)],
                    )
                } else {
                    self.i18n.t_vars(
                        "update-banner-downloading-indet",
                        &[("version", info.version.as_str())],
                    )
                };
                let (_, resp) = ui
                    .row()
                    .px(8)
                    .py(3)
                    .gap(5)
                    .items_center()
                    .rounded_full()
                    .bg(pal.tint_soft(dark))
                    .border(1, pal.tint_border(dark))
                    .children_with_response(|ui| {
                        icons::show(ui, BlinkIcon::Download, pal.primary);
                        ui.text(label)
                            .mono()
                            .text_size(11)
                            .font_medium()
                            .text_color(pal.primary);
                    });
                if resp.hovered() {
                    ui.set_cursor(cpui::CursorIcon::Pointer);
                    ui.tooltip(&resp, tip);
                }
                if resp.clicked() {
                    self.updater.banner_expanded = !self.updater.banner_expanded;
                }
            }
            UpdateStatus::ReadyToInstall { info, .. } => {
                let tip = self.i18n.t_vars(
                    "update-banner-ready",
                    &[("version", info.version.as_str())],
                );
                if ui
                    .button(self.i18n.t("update-btn-restart-now"))
                    .icon(&icons::bmp(BlinkIcon::RefreshCw, pal.on_primary))
                    .small()
                    .primary()
                    .tooltip(tip)
                    .clicked()
                {
                    self.trigger_restart_to_update();
                }
            }
            _ => {}
        }
    }

    /// Renders a lightweight, non-modal update banner below the title bar when an update is
    /// ready to install (unless dismissed via "Later") or expanded by clicking the title-bar pill.
    pub(crate) fn render_floating_update_banner(&mut self, ui: &mut Ui<'_>, pal: DshPalette) {
        let status = self.updater.status.clone();
        let should_show = match &status {
            UpdateStatus::ReadyToInstall { .. } => !self.updater.banner_dismissed,
            UpdateStatus::Available { .. } | UpdateStatus::Downloading { .. } => {
                self.updater.banner_expanded
            }
            _ => false,
        };
        if !should_show {
            return;
        }

        let dark = pal.is_dark();
        let mut do_download = false;
        let mut do_cancel = false;
        let mut do_restart = false;
        let mut do_later = false;
        let mut do_collapse = false;

        ui.row().w_fill().px(10).pb(8).children(|ui| {
            ui.row()
                .w_fill()
                .px(14)
                .py(10)
                .gap(12)
                .items_center()
                .rounded(14)
                .bg_gradient(pal.glass_gradient())
                .border(1, pal.tint_border(dark))
                .shadow(14, 3, pal.glass_shadow)
                .children(|ui| match &status {
                    UpdateStatus::Available { info } => {
                        icons::show(ui, BlinkIcon::Download, pal.primary);
                        ui.column().fill().min_w(0).gap(2).children(|ui| {
                            ui.text(self.i18n.t_vars(
                                "update-banner-available",
                                &[("version", info.version.as_str())],
                            ))
                            .text_size(12.5)
                            .font_semibold()
                            .text_color(pal.on_surface);
                            if !info.release_notes.trim().is_empty() {
                                ui.text(info.release_notes.trim())
                                    .truncate()
                                    .text_size(11.5)
                                    .text_color(pal.on_surface_variant);
                            }
                        });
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
                        if ui
                            .button("")
                            .icon(&icons::bmp(BlinkIcon::X, pal.on_surface_variant))
                            .icon_only()
                            .small()
                            .ghost()
                            .tooltip(self.i18n.t("action-close"))
                            .clicked()
                        {
                            do_collapse = true;
                        }
                    }
                    UpdateStatus::Downloading {
                        info,
                        downloaded_bytes,
                        total_bytes,
                    } => {
                        let (frac, pct) = download_percent(*downloaded_bytes, *total_bytes);
                        icons::show(ui, BlinkIcon::Download, pal.primary);
                        ui.column().fill().min_w(0).gap(4).children(|ui| {
                            ui.row().w_fill().items_center().gap(8).children(|ui| {
                                ui.text(format!("v{}", info.version))
                                    .mono()
                                    .text_size(12)
                                    .font_semibold()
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
                                    .mono()
                                    .text_size(11)
                                    .text_color(pal.on_surface_variant);
                            });
                            ui.progress(frac).w_fill();
                        });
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
                        if ui
                            .button("")
                            .icon(&icons::bmp(BlinkIcon::X, pal.on_surface_variant))
                            .icon_only()
                            .small()
                            .ghost()
                            .tooltip(self.i18n.t("action-close"))
                            .clicked()
                        {
                            do_collapse = true;
                        }
                    }
                    UpdateStatus::ReadyToInstall { info, .. } => {
                        icons::show(ui, BlinkIcon::RefreshCw, pal.success);
                        ui.column().fill().min_w(0).gap(2).children(|ui| {
                            ui.text(format!(
                                "v{} · {}",
                                info.version,
                                self.i18n.t("update-ready-effective")
                            ))
                            .text_size(12.5)
                            .font_semibold()
                            .text_color(pal.on_surface);
                            if !info.release_notes.trim().is_empty() {
                                ui.text(info.release_notes.trim())
                                    .truncate()
                                    .text_size(11.5)
                                    .text_color(pal.on_surface_variant);
                            }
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
                    }
                    _ => {}
                });
        });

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
        if do_collapse {
            self.updater.banner_expanded = false;
        }
    }
}
