//! Desktop application shell (`cpui::App` implementation & window chrome).

use crate::desktop_os;
use crate::state::{BlinkApp, NavView, UiActions};
use crate::theme::{dsh_theme, render_global_toast, DshPalette};
#[cfg(not(target_os = "macos"))]
use crate::application_icon;
use crate::to_cpui_locale;
use cpui::{App, AppControl, Attention, Options, Shortcut, TextScale, Ui, Window};

impl App for BlinkApp {
    fn update(&mut self, app: &mut AppControl<'_>) {
        self.ensure_event_waker(app.waker());
        if self.pending_restart_for_update {
            desktop_os::shutdown_tray();
            app.quit();
            return;
        }
        let tray_action = if self.prefs_file.is_some() {
            desktop_os::take_pending_tray_action()
        } else {
            None
        };
        if matches!(tray_action, Some(desktop_os::TrayAction::Quit)) {
            self.apply_pending_update_on_exit();
            if let Some(mut srv) = self.webdav.server.take() {
                srv.stop();
            }
            desktop_os::shutdown_tray();
            app.quit();
            return;
        }
        let open_conv = if self.prefs_file.is_some() {
            desktop_os::take_pending_open_conversation()
        } else {
            None
        };
        let os_share_paths = if self.prefs_file.is_some() {
            desktop_os::take_pending_os_share_paths()
        } else {
            Vec::new()
        };
        let has_os_share = !os_share_paths.is_empty();
        if has_os_share {
            let merged = std::mem::take(&mut self.pending_os_share_paths)
                .into_iter()
                .chain(os_share_paths);
            self.pending_os_share_paths = desktop_os::share_ipc::dedup_existing_paths(merged);
            self.os_share_dialog_requested = !self.pending_os_share_paths.is_empty();
        }
        let tray_show = matches!(tray_action, Some(desktop_os::TrayAction::Show));
        let should_present = app.reopened() || open_conv.is_some() || tray_show || has_os_share;
        if app.windows().is_empty() {
            self.window_focused = false;
            self.drain_events();
            if let Some(conv_id) = open_conv {
                self.open_conversation_from_notification(conv_id);
            }
            if should_present {
                if open_conv.is_some() || tray_show || has_os_share {
                    desktop_os::activate_app();
                }
                app.open_window(Window::named("main"), self.window_options());
            } else if !self.close_to_background {
                self.apply_pending_update_on_exit();
                if let Some(mut srv) = self.webdav.server.take() {
                    srv.stop();
                }
                desktop_os::shutdown_tray();
                app.quit();
            } else if self.prefs_file.is_some() {
                let unread = self.total_unread_count();
                if self.last_badge_count != Some(unread) {
                    self.last_badge_count = Some(unread);
                    desktop_os::set_dock_badge(unread);
                }
                if self.pending_attention {
                    self.pending_attention = false;
                    desktop_os::request_dock_attention();
                }
            }
        } else {
            if let Some(conv_id) = open_conv {
                self.drain_events();
                self.open_conversation_from_notification(conv_id);
            }
            if should_present {
                if let Some(&w) = app.windows().first() {
                    if open_conv.is_some() || tray_show || has_os_share {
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

        // Native drag-and-drop file transfer — strictly scoped to Quick Drop or active Chat
        // when no modal dialog is blocking the workspace.
        let modal_open = Self::has_open_dialog(ui);
        let dropped: Vec<std::path::PathBuf> = ui.dropped_files().to_vec();
        if !dropped.is_empty() && !modal_open {
            match self.nav {
                NavView::QuickDrop => {
                    let self_id = self.client.self_device_id();
                    if let Some(target) = self.resolve_quick_drop_target(self_id) {
                        self.spawn_send_quick_drop(target, dropped);
                    } else {
                        self.toast_msg = Some(self.i18n.t("qd-select-device-first"));
                    }
                }
                NavView::Chat => {
                    if let Some(cid) = self.active_conv {
                        for p in dropped {
                            self.spawn_send_file(cid, p);
                        }
                    }
                }
                _ => {}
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
        let files_hovering = ui.files_hovering() && !modal_open;
        let is_maximized = ui.window_maximized();
        let mut act = UiActions {
            open_cmd_palette: open_palette,
            ..Default::default()
        };

        let mut bar_h = 40.0;
        let mut win_minimize = false;
        let mut win_toggle_max = false;
        let mut win_close = false;

        ui.column()
            .fill()
            .bg_gradient(pal.backdrop_gradient())
            .children(|ui| {
                let tb = self.render_title_bar(ui, pal, &self_fp, &mut act);
                bar_h = tb.bar_h;
                win_minimize = tb.win_minimize;
                win_toggle_max = tb.win_toggle_max;
                win_close = tb.win_close;

                ui.row().fill().px(10).pb(10).gap(10).children(|ui| {
                    self.render_nav_rail(ui, pal, &self_fp);

                    // MAIN WORKSPACE ROUTER
                    match self.nav {
                        NavView::Chat => self.render_chat_workspace(
                            ui, pal, self_id, &self_fp, local_addr, files_hovering, &mut act,
                        ),
                        NavView::Devices => {
                            self.render_devices_view(ui, pal, &self_fp, local_addr, &mut act)
                        }
                        NavView::Clipboard => self.render_clipboard_hub(ui, pal, &mut act),
                        NavView::QuickDrop => {
                            self.render_quick_drop_view(ui, pal, self_id, files_hovering, &mut act)
                        }
                        NavView::Totp => self.render_totp_view(ui, pal, &mut act),
                        NavView::WebDav => self.render_webdav_view(ui, pal, &mut act),
                        NavView::Settings => {
                            self.render_settings_view(ui, pal, &self_fp, local_addr, &mut act)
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

        // Promote any toast raised inside this frame's views/dialogs so it renders immediately
        // above all views and active modal dialogs.
        if self.toast_msg.is_some() {
            if let Some(remaining) = self.update_toast(std::time::Instant::now()) {
                ui.request_repaint_after(remaining);
            }
        }
        if let Some((msg, _)) = self.active_toast.as_ref() {
            let close_tip = self.i18n.t("action-close");
            let bottom_margin = if self.nav == NavView::Chat { 88.0 } else { 28.0 };
            if render_global_toast(ui, pal, msg, &close_tip, bar_h + 12.0, bottom_margin) {
                act.clear_toast = true;
            }
        }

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
            .theme(dsh_theme(self.dark_mode, self.accent))
            .text_scale(TextScale::Fixed(self.font_scale.factor()));
        #[cfg(not(target_os = "macos"))]
        let opts = opts.icon(application_icon().clone());
        #[cfg(target_os = "macos")]
        let opts = opts.integrated_title_bar(true);
        #[cfg(not(target_os = "macos"))]
        let opts = opts.decorations(false);
        opts
    }
}
