//! Desktop application shell chrome: adaptive title bar & floating navigation rail.

use crate::application_icon;
use crate::icons::{self, BlinkIcon};
use crate::state::{BlinkApp, NavView, UiActions};
use crate::theme::{typo, DshPalette};
use cpui::Ui;

pub(crate) struct TitleBarResult {
    pub bar_h: f32,
    pub win_minimize: bool,
    pub win_toggle_max: bool,
    pub win_close: bool,
}

impl BlinkApp {
    pub(crate) fn render_title_bar(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        self_fp: &str,
        act: &mut UiActions,
    ) -> TitleBarResult {
        let is_macos = cfg!(target_os = "macos");
        let insets = ui.title_bar_insets();
        let bar_h = insets.height.max(if is_macos { 40.0 } else { 38.0 });
        let pad_left = if is_macos { insets.left + 12.0 } else { 14.0 };
        let pad_right = if is_macos { insets.right + 14.0 } else { 14.0 };

        let is_maximized = ui.window_maximized();
        let mut win_minimize = false;
        let mut win_toggle_max = false;
        let mut win_close = false;

        ui.row()
            .w_fill()
            .h(bar_h)
            .pl(pad_left)
            .pr(pad_right)
            .gap(8)
            .items_center()
            .drag_window()
            .children(|ui| {
                ui.row().gap(8).items_center().children(|ui| {
                    ui.image(application_icon()).size(24.0, 24.0).alt("BlinkIM");
                    ui.text("BlinkIM")
                        .text_size(13)
                        .font_semibold()
                        .text_color(pal.on_surface);
                    ui.row()
                        .px(8)
                        .py(2)
                        .gap(5)
                        .items_center()
                        .rounded_full()
                        .bg(pal.surface_low)
                        .border(1, pal.glass_border)
                        .children(|ui| {
                            ui.text("●").text_size(9).text_color(pal.success);
                            ui.text(format!("LAN E2EE · {self_fp}"))
                                .mono()
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                        });
                });

                ui.spacer();

                ui.row().gap(4).items_center().children(|ui| {
                    self.render_title_bar_update_pill(ui, pal);

                    let lang_code = self.i18n.locale().short_code();
                    if ui
                        .button(lang_code)
                        .icon(&icons::bmp(BlinkIcon::Globe, pal.on_surface))
                        .small()
                        .ghost()
                        .tooltip(self.i18n.t("settings-lang-title"))
                        .clicked()
                    {
                        act.set_locale = Some(self.i18n.locale().next());
                    }

                    let theme_icon = if self.dark_mode {
                        BlinkIcon::Sun
                    } else {
                        BlinkIcon::Moon
                    };
                    let theme_tip = if self.dark_mode {
                        self.i18n.t("theme-to-light")
                    } else {
                        self.i18n.t("theme-to-dark")
                    };
                    if ui
                        .button("")
                        .icon(&icons::bmp(theme_icon, pal.on_surface))
                        .icon_only()
                        .small()
                        .ghost()
                        .tooltip(theme_tip)
                        .clicked()
                    {
                        act.set_dark_mode = Some(!self.dark_mode);
                    }

                    if !is_macos {
                        if ui
                            .button("")
                            .icon(&icons::bmp(BlinkIcon::Minus, pal.on_surface))
                            .icon_only()
                            .small()
                            .ghost()
                            .tooltip(self.i18n.t("win-minimize"))
                            .clicked()
                        {
                            win_minimize = true;
                        }

                        let max_icon = if is_maximized {
                            BlinkIcon::Copy
                        } else {
                            BlinkIcon::Square
                        };
                        let max_tip = if is_maximized {
                            self.i18n.t("win-restore")
                        } else {
                            self.i18n.t("win-maximize")
                        };
                        if ui
                            .button("")
                            .icon(&icons::bmp(max_icon, pal.on_surface))
                            .icon_only()
                            .small()
                            .ghost()
                            .maximize_button()
                            .tooltip(max_tip)
                            .clicked()
                        {
                            win_toggle_max = true;
                        }

                        if ui
                            .button("")
                            .icon(&icons::bmp(BlinkIcon::X, pal.on_surface))
                            .icon_only()
                            .small()
                            .ghost()
                            .tooltip(self.i18n.t("win-close"))
                            .clicked()
                        {
                            win_close = true;
                        }
                    }
                });
            });

        TitleBarResult {
            bar_h,
            win_minimize,
            win_toggle_max,
            win_close,
        }
    }

    pub(crate) fn render_nav_rail(&mut self, ui: &mut Ui<'_>, pal: DshPalette, self_fp: &str) {
        ui.column()
            .w(60)
            .h_fill()
            .py(14)
            .gap(18)
            .items_center()
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(16, 4, pal.glass_shadow)
            .children(|ui| {
                let avatar_label = self.i18n.t("self-avatar");
                let avatar_tip = format!("{} {self_fp}", self.i18n.t("self-online-tip"));
                ui.column()
                    .w(36)
                    .h(36)
                    .rounded_full()
                    .bg(pal.primary)
                    .items_center()
                    .justify_center()
                    .children(|ui| {
                        ui.text(&avatar_label)
                            .text_color(pal.on_primary)
                            .font_semibold()
                            .tooltip(avatar_tip);
                    });

                let dark = pal.is_dark();
                let unread_total = self.total_unread_count();
                let online_peers = self
                    .discovered_devices
                    .iter()
                    .filter(|d| !d.is_self && d.online)
                    .count();
                ui.column().gap(8).items_center().children(|ui| {
                    let mut nav_items = vec![
                        (
                            NavView::Chat,
                            BlinkIcon::MessageSquare,
                            "nav-messages",
                            unread_total,
                        ),
                        (
                            NavView::Devices,
                            BlinkIcon::Wifi,
                            "nav-devices",
                            online_peers as u32,
                        ),
                    ];
                    for tool in crate::toolbox::ToolboxRegistry::tools() {
                        nav_items.push((tool.nav, tool.icon, tool.i18n_label_key, 0));
                    }
                    for (view, icon, tip_key, badge) in nav_items {
                        let active = self.nav == view;
                        let tip = self.i18n.t(tip_key);
                        let bg = if active {
                            pal.tint_soft(dark)
                        } else {
                            pal.surface.alpha(0.0)
                        };
                        let fg = if active {
                            pal.primary
                        } else {
                            pal.on_surface_variant
                        };
                        let hover_bg = if active {
                            pal.tint_soft(dark)
                        } else {
                            pal.control_track(dark)
                        };
                        let (_, resp) = ui
                            .stack()
                            .w(44)
                            .h(44)
                            .rounded(12)
                            .bg(bg)
                            .hover(|s| s.bg(hover_bg))
                            .children_with_response(|ui| {
                                ui.row()
                                    .fill()
                                    .items_center()
                                    .justify_center()
                                    .children(|ui| {
                                        icons::draw(ui, icon, 19.0, fg);
                                    });
                                if badge > 0 {
                                    let badge_text = if badge > 99 {
                                        "99+".to_string()
                                    } else {
                                        badge.to_string()
                                    };
                                    let pad_x = if badge_text.len() <= 1 { 0.0 } else { 4.0 };
                                    ui.row()
                                        .absolute()
                                        .top(-4)
                                        .right(-4)
                                        .min_w(16)
                                        .h(16)
                                        .px(pad_x)
                                        .rounded_full()
                                        .bg(pal.primary)
                                        .items_center()
                                        .justify_center()
                                        .children(|ui| {
                                            ui.text(&badge_text)
                                                .text_size(typo::BADGE)
                                                .font_bold()
                                                .tabular_nums(true)
                                                .text_color(pal.on_primary);
                                        });
                                }
                            });
                        if resp.hovered() {
                            ui.set_cursor(cpui::CursorIcon::Pointer);
                            ui.tooltip(&resp, tip);
                        }
                        if resp.clicked() {
                            self.nav = view;
                            self.refresh();
                        }
                    }
                });

                ui.spacer();

                let settings_active = self.nav == NavView::Settings;
                let has_update_dot = self.has_update_attention_dot();
                let settings_tip = match self.update_attention_version() {
                    Some(ver) => self.i18n.t_vars("update-nav-dot-tip", &[("version", ver)]),
                    None => self.i18n.t("nav-settings"),
                };
                let s_bg = if settings_active {
                    pal.tint_soft(dark)
                } else {
                    pal.surface.alpha(0.0)
                };
                let s_fg = if settings_active {
                    pal.primary
                } else {
                    pal.on_surface_variant
                };
                let s_hover = if settings_active {
                    pal.tint_soft(dark)
                } else {
                    pal.control_track(dark)
                };
                let (_, s_resp) = ui
                    .stack()
                    .w(44)
                    .h(44)
                    .rounded(12)
                    .bg(s_bg)
                    .hover(|s| s.bg(s_hover))
                    .children_with_response(|ui| {
                        ui.row()
                            .fill()
                            .items_center()
                            .justify_center()
                            .children(|ui| {
                                icons::draw(ui, BlinkIcon::Settings, 19.0, s_fg);
                            });
                        if has_update_dot {
                            ui.row()
                                .absolute()
                                .top(6)
                                .right(6)
                                .w(8)
                                .h(8)
                                .rounded_full()
                                .bg(pal.error)
                                .border(1.5, pal.surface)
                                .children(|_| {});
                        }
                    });
                if s_resp.hovered() {
                    ui.set_cursor(cpui::CursorIcon::Pointer);
                    ui.tooltip(&s_resp, settings_tip);
                }
                if s_resp.clicked() {
                    self.nav = NavView::Settings;
                }
            });
    }
}
