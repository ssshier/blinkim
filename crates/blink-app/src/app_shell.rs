//! Desktop application shell (`cpui::App` implementation & window chrome).

use crate::desktop_os;
use crate::icons::{self, BlinkIcon};
use crate::state::{BlinkApp, NavView, UiActions};
use crate::theme::{dsh_theme_scaled, typo, DshPalette};
use crate::{application_icon, to_cpui_locale};
use cpui::{App, AppControl, Attention, Options, Shortcut, Ui, Window};

impl App for BlinkApp {
    fn update(&mut self, app: &mut AppControl<'_>) {
        self.ensure_event_waker(app.waker());
        let open_conv = if self.prefs_file.is_some() {
            desktop_os::take_pending_open_conversation()
        } else {
            None
        };
        let should_present = app.reopened() || open_conv.is_some();
        if app.windows().is_empty() {
            self.window_focused = false;
            self.drain_events();
            if let Some(conv_id) = open_conv {
                self.open_conversation_from_notification(conv_id);
            }
            if should_present {
                if open_conv.is_some() {
                    desktop_os::activate_app();
                }
                app.open_window(Window::named("main"), self.window_options());
            } else if !(cfg!(target_os = "macos") && self.close_to_background) {
                app.quit();
            }
        } else {
            if let Some(conv_id) = open_conv {
                self.drain_events();
                self.open_conversation_from_notification(conv_id);
            }
            if should_present {
                if let Some(&w) = app.windows().first() {
                    if open_conv.is_some() {
                        desktop_os::activate_app();
                    }
                    app.show_window(w);
                    app.focus_window(w);
                }
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui<'_>) {
        let focused = ui.window_focused();
        if focused && !self.window_focused {
            self.window_focused = true;
            self.pending_attention = false;
            ui.cancel_attention();
            self.mark_active_conversation_read();
        } else {
            self.window_focused = focused;
        }
        // Ensure background BlinkEvents immediately wake cpui to repaint without user interaction
        self.ensure_event_waker(ui.waker());
        // Real-time event-driven refresh from BlinkClient broadcast channel
        self.drain_events();

        if let Some(remaining) = self.prune_expired_typing(std::time::Instant::now()) {
            ui.request_repaint_after(remaining);
        }

        let open_palette = ui.shortcut_pressed(Shortcut::command('k'));

        // Drain async Quick Drop send results
        while let Ok(res) = self.quick_drop_result_rx.try_recv() {
            self.refresh_quick_drop();
            if let Err(err) = res {
                self.toast_msg = Some(err);
            }
        }

        // Native drag-and-drop file transfer onto the workspace
        let dropped: Vec<std::path::PathBuf> = ui.dropped_files().to_vec();
        if !dropped.is_empty() {
            if self.nav == NavView::QuickDrop {
                let self_id = self.client.self_device_id();
                if let Some(target) = self.resolve_quick_drop_target(self_id) {
                    self.spawn_send_quick_drop(target, dropped);
                } else {
                    self.toast_msg = Some(self.i18n.t("qd-select-device-first"));
                }
            } else if let Some(cid) = self.active_conv {
                for p in dropped {
                    self.spawn_send_file(cid, p);
                }
            }
        }

        if let Some(remaining) = self.update_toast(std::time::Instant::now()) {
            ui.request_repaint_after(remaining);
        }
        if self.nav == NavView::Totp {
            let wall_ms = blink_core::current_wall_ms();
            let now_sec = wall_ms / 1000;
            if now_sec != self.totp_last_tick_sec {
                self.refresh_totp();
            }
            let wait_ms = (1000 - (wall_ms % 1000)).max(16);
            ui.request_repaint_after(std::time::Duration::from_millis(wait_ms));
        }

        let pal = DshPalette::for_mode(self.dark_mode, self.accent);
        let self_id = self.client.self_device_id();
        let self_fp = self.client.self_fingerprint();
        let local_addr = self.client.local_addr();
        let files_hovering = ui.files_hovering();
        let mut act = UiActions {
            open_cmd_palette: open_palette,
            ..Default::default()
        };

        let is_macos = cfg!(target_os = "macos");
        let insets = ui.title_bar_insets();
        let bar_h = insets.height.max(if is_macos { 40.0 } else { 38.0 });
        let pad_left = if is_macos { insets.left + 12.0 } else { 14.0 };
        let pad_right = if is_macos { insets.right + 14.0 } else { 14.0 };

        let is_maximized = ui.window_maximized();
        let mut win_minimize = false;
        let mut win_toggle_max = false;
        let mut win_close = false;

        ui.column()
            .fill()
            .bg_gradient(pal.backdrop_gradient())
            .children(|ui| {
                // ================================================================
                // ADAPTIVE TITLE / STATUS BAR
                // ================================================================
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

                ui.row().fill().px(10).pb(10).gap(10).children(|ui| {
                    // ================================================================
                    // ZONE 1: 60px Floating Frosted Glass Navigation Rail
                    // ================================================================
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
                            let avatar_tip =
                                format!("{} {self_fp}", self.i18n.t("self-online-tip"));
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
                                    (NavView::Chat, BlinkIcon::MessageSquare, "nav-messages", unread_total),
                                    (NavView::Devices, BlinkIcon::Wifi, "nav-devices", online_peers as u32),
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
                            let settings_tip = self.i18n.t("nav-settings");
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
                                .row()
                                .w(44)
                                .h(44)
                                .rounded(12)
                                .bg(s_bg)
                                .items_center()
                                .justify_center()
                                .hover(|s| s.bg(s_hover))
                                .children_with_response(|ui| {
                                    icons::draw(ui, BlinkIcon::Settings, 19.0, s_fg);
                                });
                            if s_resp.hovered() {
                                ui.set_cursor(cpui::CursorIcon::Pointer);
                                ui.tooltip(&s_resp, settings_tip);
                            }
                            if s_resp.clicked() {
                                self.nav = NavView::Settings;
                            }
                        });

                    // ================================================================
                    // MAIN WORKSPACE ROUTER
                    // ================================================================
                    match self.nav {
                        NavView::Chat => {
                            self.render_chat_workspace(
                                ui,
                                pal,
                                self_id,
                                &self_fp,
                                local_addr,
                                files_hovering,
                                &mut act,
                            );
                        }
                        NavView::Devices => {
                            self.render_devices_view(ui, pal, &self_fp, local_addr, &mut act);
                        }
                        NavView::Clipboard => {
                            self.render_clipboard_hub(ui, pal, &mut act);
                        }
                        NavView::QuickDrop => {
                            self.render_quick_drop_view(ui, pal, self_id, files_hovering, &mut act);
                        }
                        NavView::Totp => {
                            self.render_totp_view(ui, pal, &mut act);
                        }
                        NavView::Settings => {
                            self.render_settings_view(ui, pal, &self_fp, local_addr, &mut act);
                        }
                    }
                });
            });

        if win_minimize {
            ui.minimize_window();
        }
        if win_toggle_max {
            ui.set_window_maximized(!is_maximized);
        }
        if win_close {
            ui.close_window();
        }

        // Modal dialogs
        self.render_dialogs(ui, pal, &mut act);

        // Apply deferred UI actions
        self.apply_actions(ui, act);

        // Keep Dock/taskbar unread badge and attention request in sync.
        let unread = self.total_unread_count();
        if self.last_badge_count != Some(unread) {
            self.last_badge_count = Some(unread);
            if unread > 0 {
                ui.set_badge(unread);
            } else {
                ui.clear_badge();
            }
        }
        if self.pending_attention && !self.window_focused {
            self.pending_attention = false;
            ui.request_attention(Attention::Informational);
        }
    }
}


impl BlinkApp {
    pub(crate) fn window_options(&self) -> Options {
        let opts = Options::new("BlinkIM")
            .size(1240, 780)
            .min_size(860, 580)
            .locale(to_cpui_locale(self.i18n.locale()))
            .theme(dsh_theme_scaled(self.dark_mode, self.accent, self.font_scale));
        #[cfg(target_os = "windows")]
        let opts = opts.icon(application_icon().clone());
        #[cfg(target_os = "macos")]
        let opts = opts.integrated_title_bar(true);
        #[cfg(not(target_os = "macos"))]
        let opts = opts.decorations(false);
        opts
    }

}
