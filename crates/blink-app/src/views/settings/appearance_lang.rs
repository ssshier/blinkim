//! Settings tabs: Appearance & Language.

use crate::icons::{self, BlinkIcon};
use crate::state::{BlinkApp, UiActions};
use crate::theme::{segmented_option, DshAccent, DshPalette, FontScale};
use blink_i18n::Locale;
use cpui::{CursorIcon, Ui};

impl BlinkApp {
    pub(super) fn render_settings_appearance_tab(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        cat_appearance: &str,
        act: &mut UiActions,
    ) {
        let theme_title = self.i18n.t("settings-theme-title");
        let theme_desc = self.i18n.t("settings-theme-desc");
        let mode_light = self.i18n.t("mode-light");
        let mode_dark = self.i18n.t("mode-dark");

        ui.column().gap(4).children(|ui| {
            ui.text(cat_appearance).text_size(20).font_semibold();
            ui.text(&theme_desc)
                .text_size(13)
                .text_color(pal.on_surface_variant);
        });

        ui.column()
            .w_fill()
            .p(18)
            .gap(14)
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.text(&theme_title).text_size(14).font_semibold();
                let dark = pal.is_dark();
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

                let scale_title = self.i18n.t("settings-text-scale-title");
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
                                if segmented_option(
                                    ui,
                                    &lbl,
                                    self.font_scale == scale,
                                    pal,
                                ) {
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
                                let dark = pal.is_dark();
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
                                let (_, resp) = ui
                                    .row()
                                    .fill()
                                    .px(12)
                                    .py(10)
                                    .gap(8)
                                    .items_center()
                                    .rounded(12)
                                    .bg(row_bg)
                                    .border(1, border_col)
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

    pub(super) fn render_settings_language_tab(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        cat_language: &str,
        act: &mut UiActions,
    ) {
        let lang_title = self.i18n.t("settings-lang-title");
        let lang_desc = self.i18n.t("settings-lang-desc");

        ui.column().gap(4).children(|ui| {
            ui.text(cat_language).text_size(20).font_semibold();
            ui.text(&lang_desc)
                .text_size(13)
                .text_color(pal.on_surface_variant);
        });

        ui.column()
            .w_fill()
            .p(18)
            .gap(12)
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.text(&lang_title).text_size(14).font_semibold();

                for pair in Locale::ALL.chunks(2) {
                    ui.row().w_fill().gap(10).children(|ui| {
                        for &loc in pair {
                            let active = self.i18n.locale() == loc;
                            let dark = pal.is_dark();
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
                            let (_, resp) = ui
                                .row()
                                .fill()
                                .px(14)
                                .py(12)
                                .gap(10)
                                .items_center()
                                .rounded(14)
                                .bg(card_bg)
                                .border(1, border_col)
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
                                    ui.column().fill().gap(2).children(|ui| {
                                        ui.text(loc.native_name())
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
}
