//! Settings tab 1: General & Appearance (Theme, Language, Desktop & System Integration).

use crate::icons::{self, BlinkIcon};
use crate::state::{BlinkApp, UiActions};
use crate::theme::{segmented_option, toggle_switch, DshAccent, DshPalette, FontScale};
use blink_i18n::Locale;
use cpui::{CursorIcon, Ui};

impl BlinkApp {
    pub(super) fn render_settings_general_tab(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        cat_general: &str,
        act: &mut UiActions,
    ) {
        let general_desc = self.i18n.t("settings-general-desc");
        ui.column().gap(4).children(|ui| {
            ui.text(cat_general).text_size(20).font_semibold();
            ui.text(&general_desc)
                .text_size(13)
                .text_color(pal.on_surface_variant);
        });

        self.render_appearance_card(ui, pal, act);
        self.render_language_card(ui, pal, act);
        self.render_desktop_behavior_card(ui, pal, act);
    }

    fn render_appearance_card(&mut self, ui: &mut Ui<'_>, pal: DshPalette, act: &mut UiActions) {
        let theme_title = self.i18n.t("settings-theme-title");
        let theme_desc = self.i18n.t("settings-theme-desc");
        let mode_light = self.i18n.t("mode-light");
        let mode_dark = self.i18n.t("mode-dark");
        let scale_title = self.i18n.t("settings-text-scale-title");
        let dark = pal.is_dark();

        ui.column()
            .w_fill()
            .p(18)
            .gap(14)
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.column().gap(2).children(|ui| {
                    ui.text(&theme_title).text_size(14).font_semibold();
                    ui.text(&theme_desc)
                        .text_size(11.5)
                        .text_color(pal.on_surface_variant);
                });

                ui.row()
                    .w(240)
                    .p(3)
                    .gap(3)
                    .rounded(12)
                    .bg(pal.control_track(dark))
                    .border(0.5, pal.subtle_border(dark))
                    .children(|ui| {
                        if segmented_option(ui, &mode_light, !self.dark_mode, pal) {
                            act.set_dark_mode = Some(false);
                        }
                        if segmented_option(ui, &mode_dark, self.dark_mode, pal) {
                            act.set_dark_mode = Some(true);
                        }
                    });

                ui.row().w_fill().items_center().gap(12).children(|ui| {
                    ui.text(&scale_title).text_size(13).font_medium();
                    ui.spacer();
                    ui.row()
                        .w(280)
                        .p(3)
                        .gap(3)
                        .rounded(12)
                        .bg(pal.control_track(dark))
                        .border(0.5, pal.subtle_border(dark))
                        .children(|ui| {
                            for scale in FontScale::ALL {
                                let lbl = self.i18n.t(scale.i18n_key());
                                if segmented_option(ui, &lbl, self.font_scale == scale, pal) {
                                    act.set_font_scale = Some(scale);
                                }
                            }
                        });
                });

                ui.column().w_fill().gap(8).children(|ui| {
                    for row_accents in DshAccent::ALL.chunks(3) {
                        ui.row().w_fill().gap(8).children(|ui| {
                            for &acc in row_accents {
                                let selected = self.accent == acc;
                                let label = self.i18n.t(acc.i18n_key());
                                let row_bg = if selected {
                                    pal.tint_soft(dark)
                                } else {
                                    pal.surface_low
                                };
                                let border_col = if selected {
                                    pal.tint_border(dark)
                                } else {
                                    pal.subtle_border(dark)
                                };
                                let border_w = if selected { 1.0 } else { 0.5 };
                                let (_, resp) = ui
                                    .row()
                                    .fill()
                                    .px(12)
                                    .py(10)
                                    .gap(8)
                                    .items_center()
                                    .rounded(12)
                                    .bg(row_bg)
                                    .border(border_w, border_col)
                                    .children_with_response(|ui| {
                                        ui.column()
                                            .w(12)
                                            .h(12)
                                            .rounded_full()
                                            .bg(acc.swatch_color(self.dark_mode))
                                            .children(|_| {});
                                        ui.text(&label)
                                            .text_size(12)
                                            .font_semibold()
                                            .text_color(pal.on_surface);
                                        ui.spacer();
                                        if selected {
                                            icons::show(ui, BlinkIcon::Check, pal.primary);
                                        }
                                    });
                                if resp.hovered() {
                                    ui.set_cursor(CursorIcon::Pointer);
                                }
                                if resp.clicked() {
                                    act.set_accent = Some(acc);
                                }
                            }
                        });
                    }
                });
            });
    }

    fn render_language_card(&mut self, ui: &mut Ui<'_>, pal: DshPalette, act: &mut UiActions) {
        let lang_title = self.i18n.t("settings-lang-title");
        let lang_desc = self.i18n.t("settings-lang-desc");
        let dark = pal.is_dark();

        ui.column()
            .w_fill()
            .p(18)
            .gap(12)
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.column().gap(2).children(|ui| {
                    ui.text(&lang_title).text_size(14).font_semibold();
                    ui.text(&lang_desc)
                        .text_size(11.5)
                        .text_color(pal.on_surface_variant);
                });

                for pair in Locale::ALL.chunks(2) {
                    ui.row().w_fill().gap(10).children(|ui| {
                        for &loc in pair {
                            let active = self.i18n.locale() == loc;
                            let card_bg = if active {
                                pal.tint_soft(dark)
                            } else {
                                pal.surface_low
                            };
                            let border_col = if active {
                                pal.tint_border(dark)
                            } else {
                                pal.subtle_border(dark)
                            };
                            let border_w = if active { 1.0 } else { 0.5 };
                            let (_, resp) = ui
                                .row()
                                .fill()
                                .px(14)
                                .py(12)
                                .gap(10)
                                .items_center()
                                .rounded(14)
                                .bg(card_bg)
                                .border(border_w, border_col)
                                .children_with_response(|ui| {
                                    ui.column()
                                        .w(30)
                                        .h(30)
                                        .rounded(8)
                                        .bg(if active {
                                            pal.primary
                                        } else {
                                            pal.surface_container
                                        })
                                        .items_center()
                                        .justify_center()
                                        .children(|ui| {
                                            ui.text(loc.short_code())
                                                .text_size(12)
                                                .font_semibold()
                                                .text_color(if active {
                                                    pal.on_primary
                                                } else {
                                                    pal.on_surface
                                                });
                                        });
                                    ui.column().fill().min_w(0).gap(2).children(|ui| {
                                        ui.text(loc.native_name())
                                            .truncate()
                                            .text_size(14)
                                            .font_semibold()
                                            .text_color(pal.on_surface);
                                        ui.text(loc.tag())
                                            .mono()
                                            .text_size(11)
                                            .text_color(pal.on_surface_variant);
                                    });
                                    if active {
                                        icons::show(ui, BlinkIcon::Check, pal.primary);
                                    }
                                });
                            if resp.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if resp.clicked() {
                                act.set_locale = Some(loc);
                            }
                        }
                    });
                }
            });
    }

    fn render_desktop_behavior_card(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        act: &mut UiActions,
    ) {
        let desktop_title = self.i18n.t("settings-desktop-title");
        let notif_title = self.i18n.t("settings-notifications");
        let notif_desc = self.i18n.t("settings-notifications-desc");
        let close_bg_title = self.i18n.t("settings-close-bg");
        let close_bg_desc = if cfg!(target_os = "macos") {
            self.i18n.t("settings-close-bg-desc")
        } else {
            self.i18n.t("settings-close-bg-desc-tray")
        };
        let launch_title = self.i18n.t("settings-launch-login");
        let launch_desc = self.i18n.t("settings-launch-login-desc");
        let share_menu_title = self.i18n.t("settings-os-share-menu");
        let share_menu_desc = self.i18n.t(if cfg!(target_os = "macos") {
            "settings-os-share-menu-desc-macos"
        } else {
            "settings-os-share-menu-desc"
        });

        ui.column()
            .w_fill()
            .p(18)
            .gap(10)
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.text(&desktop_title).text_size(14).font_semibold();

                if render_settings_toggle_row(
                    ui,
                    pal,
                    &notif_title,
                    &notif_desc,
                    self.notifications_enabled,
                ) {
                    act.set_notifications = Some(!self.notifications_enabled);
                }
                if render_settings_toggle_row(
                    ui,
                    pal,
                    &close_bg_title,
                    &close_bg_desc,
                    self.close_to_background,
                ) {
                    act.set_close_to_bg = Some(!self.close_to_background);
                }
                if render_settings_toggle_row(
                    ui,
                    pal,
                    &launch_title,
                    &launch_desc,
                    self.launch_at_login,
                ) {
                    act.set_launch_at_login = Some(!self.launch_at_login);
                }
                if render_settings_toggle_row(
                    ui,
                    pal,
                    &share_menu_title,
                    &share_menu_desc,
                    self.os_share_menu_installed,
                ) {
                    act.set_os_share_menu = Some(!self.os_share_menu_installed);
                }
            });
    }
}

pub(super) fn render_settings_toggle_row(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    title: &str,
    desc: &str,
    checked: bool,
) -> bool {
    let mut toggled = false;
    ui.row()
        .w_fill()
        .px(14)
        .py(12)
        .gap(12)
        .items_center()
        .rounded(14)
        .bg(pal.surface_low)
        .border(0.5, pal.outline_variant)
        .children(|ui| {
            ui.column().fill().min_w(0).gap(2).children(|ui| {
                ui.text(title).truncate().text_size(13).font_semibold();
                ui.text(desc)
                    .truncate()
                    .tooltip(desc)
                    .text_size(11)
                    .text_color(pal.on_surface_variant);
            });
            if toggle_switch(ui, checked, pal) {
                toggled = true;
            }
        });
    toggled
}
