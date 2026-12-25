//! Compact title-bar update status pill (opens the centered update dialog on click).

use super::updater::download_percent;
use crate::icons::{self, BlinkIcon};
use crate::state::BlinkApp;
use crate::theme::DshPalette;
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
                    self.open_update_dialog();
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
                    self.open_update_dialog();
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
                    self.open_update_dialog();
                }
            }
            _ => {}
        }
    }
}
