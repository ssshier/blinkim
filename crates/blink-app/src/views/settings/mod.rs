//! VIEW 4: 系统设置 (2-Pane Floating Mist Glass, grouped by functional domain)

use crate::icons::{self, BlinkIcon};
use crate::state::{BlinkApp, SettingsTab, UiActions};
use crate::theme::DshPalette;
mod general;
mod identity_about;
mod transfer_storage;
mod updater;
mod updater_banner;

use cpui::{CursorIcon, Ui};

impl BlinkApp {
    pub(crate) fn render_settings_view(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        self_fp: &str,
        local_addr: std::net::SocketAddr,
        act: &mut UiActions,
    ) {
        let settings_title = self.i18n.t("settings-title");
        let settings_subtitle = self.i18n.t("settings-subtitle");
        let cat_general = self.i18n.t("settings-cat-general");
        let cat_transfer = self.i18n.t("settings-cat-transport");
        let cat_storage = self.i18n.t("settings-cat-storage");
        let cat_about = self.i18n.t("settings-cat-about");
        let self_avatar = self.i18n.t("self-avatar");
        let has_update_badge = matches!(
            self.updater.status,
            blink_core::UpdateStatus::Available { .. }
                | blink_core::UpdateStatus::Downloading { .. }
                | blink_core::UpdateStatus::ReadyToInstall { .. }
        );

        ui.column()
            .w(crate::theme::layout::PANEL_SIDEBAR_W)
            .h_fill()
            .p(16)
            .gap(14)
            .rounded(crate::theme::layout::PANEL_RADIUS)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.column().gap(4).children(|ui| {
                    ui.text(&settings_title).text_size(18).font_semibold();
                    ui.text(&settings_subtitle)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                });

                ui.row()
                    .w_fill()
                    .p(12)
                    .gap(10)
                    .items_center()
                    .rounded(16)
                    .bg(pal.surface_low)
                    .border(0.5, pal.outline_variant)
                    .children(|ui| {
                        ui.column()
                            .w(36)
                            .h(36)
                            .rounded_full()
                            .bg(pal.primary)
                            .items_center()
                            .justify_center()
                            .children(|ui| {
                                ui.text(&self_avatar)
                                    .text_color(pal.on_primary)
                                    .font_semibold();
                            });
                        ui.column().fill().min_w(0).gap(2).children(|ui| {
                            ui.text(self.client.device_name())
                                .truncate()
                                .text_size(13)
                                .font_semibold();
                            ui.text(format!("Ed25519 · {self_fp}"))
                                .mono()
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                        });
                    });

                ui.column().w_fill().gap(6).children(|ui| {
                    let cats = [
                        (SettingsTab::General, BlinkIcon::Sun, cat_general.as_str(), false),
                        (SettingsTab::Transfer, BlinkIcon::Wifi, cat_transfer.as_str(), false),
                        (SettingsTab::Storage, BlinkIcon::Folder, cat_storage.as_str(), false),
                        (
                            SettingsTab::About,
                            BlinkIcon::ShieldCheck,
                            cat_about.as_str(),
                            has_update_badge,
                        ),
                    ];
                    let dark = pal.is_dark();
                    for (tab, icon, label, show_dot) in cats {
                        let active = self.settings_tab == tab;
                        let row_bg = if active {
                            pal.primary
                        } else {
                            pal.control_track(dark).alpha(0.0)
                        };
                        let row_hover_bg = if active {
                            pal.primary
                        } else {
                            pal.control_track(dark)
                        };
                        let fg = if active {
                            pal.on_primary
                        } else {
                            pal.on_surface
                        };
                        let (_, resp) = ui
                            .row()
                            .w_fill()
                            .px(14)
                            .py(10)
                            .gap(10)
                            .items_center()
                            .rounded(12)
                            .bg(row_bg)
                            .hover(|s| s.bg(row_hover_bg))
                            .children_with_response(|ui| {
                                icons::show(ui, icon, fg);
                                ui.column().fill().min_w(0).children(|ui| {
                                    ui.text(label)
                                        .truncate()
                                        .text_size(14)
                                        .font_semibold()
                                        .text_color(fg);
                                });
                                if show_dot {
                                    ui.column()
                                        .w(7)
                                        .h(7)
                                        .rounded_full()
                                        .bg(if active { pal.on_primary } else { pal.primary })
                                        .children(|_| {});
                                }
                            });
                        if resp.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if resp.clicked() {
                            self.settings_tab = tab;
                        }
                    }
                });

                ui.spacer();

                let accent_name = self.i18n.t(self.accent.i18n_key());
                ui.row()
                    .w_fill()
                    .p(10)
                    .gap(8)
                    .rounded(12)
                    .bg(pal.surface_container)
                    .items_center()
                    .children(|ui| {
                        ui.column()
                            .w(10)
                            .h(10)
                            .rounded_full()
                            .bg(self.accent.swatch_color(self.dark_mode))
                            .children(|_| {});
                        ui.text(accent_name)
                            .text_size(11)
                            .text_color(pal.on_surface_variant);
                        ui.spacer();
                        ui.text(self.i18n.locale().native_name())
                            .text_size(11)
                            .font_semibold()
                            .text_color(pal.primary);
                    });
            });

        ui.scroll().fill().px(20).py(16).gap(16).children(|ui| {
            ui.column().max_w(720).w_fill().gap(16).children(|ui| {
                match self.settings_tab {
                    SettingsTab::General => {
                        self.render_settings_general_tab(ui, pal, &cat_general, act);
                    }
                    SettingsTab::Transfer => {
                        self.render_settings_transfer_tab(
                            ui,
                            pal,
                            &cat_transfer,
                            local_addr,
                            act,
                        );
                    }
                    SettingsTab::Storage => {
                        self.render_settings_storage_tab(ui, pal, &cat_storage, act);
                    }
                    SettingsTab::About => {
                        self.render_settings_about_tab(ui, pal, &cat_about, self_fp, act);
                    }
                }
            });
        });
    }
}
