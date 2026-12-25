//! VIEW 4: 系统设置 (2-Pane Floating Mist Glass)

use crate::icons::{self, BlinkIcon};
use crate::state::{BlinkApp, SettingsTab, UiActions};
use crate::theme::DshPalette;
mod appearance_lang;
mod transport_identity;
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
        let cat_appearance = self.i18n.t("settings-cat-appearance");
        let cat_language = self.i18n.t("settings-cat-language");
        let cat_transport = self.i18n.t("settings-cat-transport");
        let cat_identity = self.i18n.t("settings-cat-identity");
        let self_avatar = self.i18n.t("self-avatar");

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
                    .border(1, pal.outline_variant)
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
                        ui.column().fill().gap(2).children(|ui| {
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
                        (
                            SettingsTab::Appearance,
                            BlinkIcon::Sun,
                            cat_appearance.as_str(),
                        ),
                        (SettingsTab::Language, BlinkIcon::Globe, cat_language.as_str()),
                        (
                            SettingsTab::Transport,
                            BlinkIcon::Wifi,
                            cat_transport.as_str(),
                        ),
                        (
                            SettingsTab::Identity,
                            BlinkIcon::ShieldCheck,
                            cat_identity.as_str(),
                        ),
                    ];
                    for (tab, icon, label) in cats {
                        let active = self.settings_tab == tab;
                        let row_bg = if active {
                            pal.primary
                        } else {
                            pal.surface.alpha(0.0)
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
                            .children_with_response(|ui| {
                                icons::show(ui, icon, fg);
                                ui.text(label)
                                    .text_size(14)
                                    .font_semibold()
                                    .text_color(fg);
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

        let show_update_top = matches!(
            self.updater.status,
            blink_core::UpdateStatus::Available { .. }
                | blink_core::UpdateStatus::Downloading { .. }
                | blink_core::UpdateStatus::ReadyToInstall { .. }
        );
        ui.scroll().fill().px(20).py(16).gap(16).children(|ui| {
            ui.column().max_w(720).w_fill().gap(16).children(|ui| {
                if show_update_top {
                    self.render_settings_update_card(ui, pal);
                }
                match self.settings_tab {
                    SettingsTab::Appearance => {
                        self.render_settings_appearance_tab(ui, pal, &cat_appearance, act);
                    }
                    SettingsTab::Language => {
                        self.render_settings_language_tab(ui, pal, &cat_language, act);
                    }
                    SettingsTab::Transport => {
                        self.render_settings_transport_tab(ui, pal, &cat_transport, local_addr, act);
                    }
                    SettingsTab::Identity => {
                        self.render_settings_identity_tab(ui, pal, &cat_identity, self_fp, act);
                    }
                }
                if !show_update_top {
                    self.render_settings_update_card(ui, pal);
                }
            });
        });
    }
}
