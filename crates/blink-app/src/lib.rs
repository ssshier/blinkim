//! `blink-app`: Native desktop IM workbench implementing the
//! **BlinkIM — Floating Mist Glass** design system
//! on top of `cpui 0.4` + unified Lucide icons + `blink-sdk` + `blink-i18n`.

mod desktop_os;
mod desktop_prefs;
mod dialogs;
mod icons;
mod palette;
mod state;
mod theme;
mod views;

pub use state::{decode_thumbnail_for_bench, BlinkApp, ClipFilter, DrawerTab, NavView, SettingsTab};
pub use theme::{DshAccent, FontScale};

use blink_core::{BlinkError, BlinkResult};
use blink_i18n::{I18n, Locale};
use blink_sdk::BlinkConfig;
use cpui::{App, AppControl, Attention, Options, Shortcut, Ui, Window};
use icons::BlinkIcon;
use state::{format_bytes, open_in_file_manager, read_system_clipboard_files, UiActions};
use theme::{dsh_theme_scaled, typo, DshPalette};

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
                                let nav_items = [
                                    (NavView::Chat, BlinkIcon::MessageSquare, "nav-messages", unread_total),
                                    (NavView::Devices, BlinkIcon::Wifi, "nav-devices", online_peers as u32),
                                    (NavView::Clipboard, BlinkIcon::Clipboard, "nav-clipboard", 0),
                                    (NavView::QuickDrop, BlinkIcon::Forward, "nav-quick-drop", 0),
                                    (NavView::Totp, BlinkIcon::KeyRound, "nav-totp", 0),
                                ];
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
    fn window_options(&self) -> Options {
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

    fn apply_actions(&mut self, ui: &mut Ui<'_>, act: UiActions) {
        if let Some(cid) = act.select_conv {
            self.select_conversation(cid);
            self.refresh();
        }
        if act.open_devices_nav {
            self.nav = NavView::Devices;
        }
        if let Some((cid, pinned)) = act.toggle_pin_conv {
            match self.client.set_conversation_pinned(cid, pinned) {
                Ok(_) => {
                    self.toast_msg = Some(self.i18n.t(if pinned {
                        "toast-conv-pinned"
                    } else {
                        "toast-conv-unpinned"
                    }));
                    self.refresh();
                }
                Err(e) => self.toast_msg = Some(format!("Pin failed: {e}")),
            }
        }
        if let Some(cid) = act.delete_conv {
            let is_group = self
                .conversations
                .iter()
                .find(|c| c.conv_id == cid)
                .map(|c| c.conv_type == blink_core::ConversationType::Group)
                .unwrap_or(false);
            match self.client.delete_conversation(cid) {
                Ok(_) => {
                    self.conv_scroll.remove(&cid);
                    self.pending_attachments.remove(&cid);
                    self.typing_peers.remove(&cid);
                    if self.drafts.remove(&cid).is_some() {
                        self.save_prefs();
                    }
                    if self.scroll_to_bottom_conv == Some(cid) {
                        self.scroll_to_bottom_conv = None;
                    }
                    if self.active_conv == Some(cid) {
                        self.active_conv = None;
                        self.composer_text.clear();
                    }
                    self.toast_msg = Some(if is_group {
                        self.i18n.t("toast-group-deleted")
                    } else {
                        self.i18n.t("toast-conv-deleted")
                    });
                    self.refresh();
                }
                Err(e) => {
                    self.toast_msg = Some(format!("Delete failed: {e}"));
                }
            }
        }
        if let Some(cid) = act.leave_group {
            match self.client.leave_group(cid) {
                Ok(_) => {
                    self.conv_scroll.remove(&cid);
                    self.pending_attachments.remove(&cid);
                    self.typing_peers.remove(&cid);
                    if self.drafts.remove(&cid).is_some() {
                        self.save_prefs();
                    }
                    if self.active_conv == Some(cid) {
                        self.active_conv = None;
                        self.composer_text.clear();
                    }
                    self.toast_msg = Some(self.i18n.t("toast-group-left"));
                    self.refresh();
                }
                Err(e) => self.toast_msg = Some(format!("Leave group failed: {e}")),
            }
        }
        if let Some(cid) = act.rotate_group_key {
            match self.client.rotate_group_key(cid) {
                Ok(_) => {
                    self.toast_msg = Some(self.i18n.t("toast-key-rotated"));
                    self.refresh();
                }
                Err(e) => self.toast_msg = Some(format!("Rotate key failed: {e}")),
            }
        }
        if let Some((cid, target_id)) = act.remove_group_member {
            match self.client.remove_group_member(cid, target_id) {
                Ok(_) => {
                    self.toast_msg = Some(self.i18n.t("toast-member-removed"));
                    self.refresh();
                }
                Err(e) => self.toast_msg = Some(format!("Remove member failed: {e}")),
            }
        }
        if let Some((mid, target_conv)) = act.forward_msg_to {
            match self.client.forward_message(mid, target_conv) {
                Ok(_) => {
                    self.select_conversation(target_conv);
                    self.request_scroll_to_bottom(target_conv);
                    self.nav = NavView::Chat;
                    self.toast_msg = Some(self.i18n.t("toast-forwarded"));
                    self.refresh();
                }
                Err(e) => self.toast_msg = Some(format!("Forward failed: {e}")),
            }
        }
        if let Some(pid) = act.open_peer_chat {
            if let Ok(c) = self.client.open_direct_chat(pid) {
                self.select_conversation(c.conv_id);
                self.nav = NavView::Chat;
                self.refresh();
            }
        }
        if let Some(pid) = act.remove_device {
            match self.client.remove_device(pid) {
                Ok(_) => {
                    if self.pairing_target == Some(pid) {
                        self.pairing_target = None;
                        self.pairing_pin_display.clear();
                        self.pairing_pin_input.clear();
                    }
                    if self.incoming_self_upgrade == Some(pid) {
                        self.incoming_self_upgrade = None;
                    }
                    if self.outgoing_self_upgrade == Some(pid) {
                        self.outgoing_self_upgrade = None;
                    }
                    self.new_group_selected.remove(&pid);
                    self.invite_group_selected.remove(&pid);
                    self.toast_msg = Some(self.i18n.t("toast-device-deleted"));
                    self.refresh();
                }
                Err(e) => {
                    self.toast_msg = Some(format!("Remove device failed: {e}"));
                }
            }
        }
        if let Some(pid) = act.start_pair_peer {
            if let Some(prev) = self.pairing_target.take() {
                self.client.cancel_pairing(prev);
            }
            self.pairing_pin_display.clear();
            self.pairing_pin_input.clear();
            match self.client.start_pairing(pid) {
                Ok(pin) => {
                    self.pairing_target = Some(pid);
                    self.pairing_pin_display = pin;
                    self.toast_msg = Some(self.i18n.t("toast-pin-generated"));
                }
                Err(_) => self.toast_msg = Some(self.i18n.t("toast-pair-failed")),
            }
        }
        if act.cancel_pair {
            if let Some(pid) = self.pairing_target.take() {
                self.client.cancel_pairing(pid);
            }
            self.pairing_target = None;
            self.pairing_pin_display.clear();
            self.pairing_pin_input.clear();
        }
        if let Some(pid) = act.request_self_upgrade {
            if let Some(prev) = self.outgoing_self_upgrade.take() {
                if prev != pid {
                    self.client.cancel_self_upgrade(prev);
                }
            }
            match self.client.request_self_upgrade(pid) {
                Ok(_) => {
                    if self.incoming_self_upgrade == Some(pid) {
                        self.incoming_self_upgrade = None;
                    } else {
                        self.outgoing_self_upgrade = Some(pid);
                    }
                    self.toast_msg = Some(self.i18n.t("toast-self-upgrade-sent"));
                }
                Err(e) => {
                    self.toast_msg = Some(e.to_string());
                }
            }
        }
        if let Some((pid, accept)) = act.respond_self_upgrade {
            match self.client.respond_self_upgrade(pid, accept) {
                Ok(_) => {
                    if self.incoming_self_upgrade == Some(pid) {
                        self.incoming_self_upgrade = None;
                    }
                    if !accept {
                        self.toast_msg = Some(self.i18n.t("toast-self-upgrade-declined"));
                    }
                }
                Err(e) => {
                    self.toast_msg = Some(e.to_string());
                }
            }
        }
        if let Some(pid) = act.cancel_self_upgrade {
            self.client.cancel_self_upgrade(pid);
            if self.outgoing_self_upgrade == Some(pid) {
                self.outgoing_self_upgrade = None;
            }
            if self.incoming_self_upgrade == Some(pid) {
                self.incoming_self_upgrade = None;
            }
        }
        if let Some((conv_id, member_ids)) = act.invite_group_members {
            if !member_ids.is_empty() {
                match self.client.invite_to_group(conv_id, member_ids) {
                    Ok(_) => {
                        self.invite_group_selected.clear();
                        self.toast_msg = Some(self.i18n.t("toast-group-invited"));
                        self.refresh();
                    }
                    Err(e) => {
                        self.toast_msg = Some(format!("Invite failed: {e}"));
                    }
                }
            }
        }
        if let Some((target, is_self_cluster)) = act.confirm_pair {
            let pin = if self.pairing_pin_input.trim().is_empty() {
                self.pairing_pin_display.clone()
            } else {
                self.pairing_pin_input.trim().to_string()
            };
            match self.client.confirm_pairing(target, &pin, is_self_cluster) {
                Ok(_) => {
                    self.pairing_pin_input.clear();
                    self.toast_msg = Some(self.i18n.t("spake-waiting"));
                }
                Err(e) => {
                    self.toast_msg = Some(format!("SPAKE2 error: {e}"));
                }
            }
        }
        if act.connect_manual {
            let trimmed = self.manual_peer_addr.trim().to_string();
            if state::is_pairing_qr_uri(&trimmed) {
                match self.client.connect_and_pair_via_uri(&trimmed, true) {
                    Ok(_) => {
                        self.toast_msg = Some(self.i18n.t("pair-qr-connected"));
                        self.manual_peer_addr.clear();
                    }
                    Err(e) => {
                        self.toast_msg = Some(format!("Pairing link error: {e}"));
                    }
                }
            } else {
                match self.client.connect_manual_address(&trimmed) {
                    Ok(_) => {
                        self.toast_msg = Some(format!("QUIC → {trimmed}"));
                        self.manual_peer_addr.clear();
                    }
                    Err(e) => {
                        self.toast_msg = Some(format!("Invalid address: {e}"));
                    }
                }
            }
        }
        if let Some((prev_composer, clip_image_png)) = act.handle_composer_paste {
            let pasted_files = read_system_clipboard_files();
            if !pasted_files.is_empty() {
                // Undo any bare filename text inserted by OS pasteboard alongside file URLs
                self.composer_text = prev_composer;
                self.sync_active_draft();
                for path in pasted_files {
                    self.stage_file(path);
                }
            } else if let Some(png_bytes) = clip_image_png.filter(|b| !b.is_empty()) {
                self.composer_text = prev_composer;
                self.sync_active_draft();
                self.stage_pasted_image(&png_bytes);
            }
        }
        if let Some((cid, idx)) = act.remove_attachment {
            if let Some(files) = self.pending_attachments.get_mut(&cid) {
                if idx < files.len() {
                    files.remove(idx);
                }
                if files.is_empty() {
                    self.pending_attachments.remove(&cid);
                }
            }
        }
        if act.trigger_send {
            self.send_composer();
        }
        if self.pending_clip != self.active_conv || self.nav != NavView::Chat {
            self.pending_clip = None;
        }
        if act.request_clip_confirmation {
            self.pending_clip = self.active_conv;
            self.nav = NavView::Chat;
        }
        if let Some(cid) = act.send_clip {
            if self.nav == NavView::Chat && self.active_conv == Some(cid) {
                self.pending_clip = None;
                match self.client.push_clipboard(cid) {
                    Ok(_) => {
                        self.toast_msg = Some(self.i18n.t("toast-clip-pushed"));
                        self.request_scroll_to_bottom(cid);
                    }
                    Err(BlinkError::Clipboard(_)) => {
                        self.toast_msg = Some(self.i18n.t("toast-clip-unavailable"));
                    }
                    Err(e) => self.toast_msg = Some(format!("Clipboard error: {e}")),
                }
                self.refresh();
            }
        }
        if let Some(txt) = act.forward_clip_text {
            if let Some(cid) = self.active_conv {
                if self.client.send_text(cid, txt, None, vec![]).is_ok() {
                    self.request_scroll_to_bottom(cid);
                }
                self.nav = NavView::Chat;
                self.toast_msg = Some(self.i18n.t("toast-forwarded"));
                self.refresh();
            }
        }
        if let Some(txt) = act.copy_text {
            ui.copy_text(&txt);
            let _ = self.client.write_clipboard_text(&txt);
            self.toast_msg = Some(self.i18n.t("toast-copied"));
        }
        if let Some((hash, fallback)) = act.copy_clip_blob {
            let full = self
                .client
                .read_clipboard_full_text(&hash)
                .ok()
                .flatten()
                .unwrap_or(fallback);
            ui.copy_text(&full);
            let _ = self.client.write_clipboard_text(&full);
            self.toast_msg = Some(self.i18n.t("toast-copied"));
        }
        if act.sync_keys {
            self.refresh();
            self.toast_msg = Some(self.i18n.t("action-sync-keys"));
        }
        if let Some(mid) = act.toggle_clip_msg {
            if !self.expanded_clip_msgs.remove(&mid) {
                self.expanded_clip_msgs.insert(mid);
            }
        }
        if let Some(cid) = act.toggle_clip_item {
            if !self.expanded_clip_items.remove(&cid) {
                self.expanded_clip_items.insert(cid);
            }
        }
        if let Some((id, code)) = act.copy_totp_code {
            self.client.suppress_clipboard_sync_text(&code);
            let _ = self.client.write_sensitive_clipboard_text(&code);
            ui.copy_text(&code);
            self.totp_copied_id = Some((id, std::time::Instant::now() + std::time::Duration::from_millis(1600)));
            self.toast_msg = Some(self.i18n.t("totp-toast-copied"));
        }
        if let Some((id, pinned)) = act.toggle_pin_totp {
            if let Some(existing) = self.totp_codes.iter().find(|c| c.id == id).cloned() {
                match self.client.update_totp_entry(
                    id,
                    existing.issuer,
                    existing.account,
                    existing.note,
                    pinned,
                ) {
                    Ok(_) => {
                        self.refresh_totp();
                        self.toast_msg = Some(self.i18n.t("totp-toast-updated"));
                    }
                    Err(e) => self.toast_msg = Some(e.to_string()),
                }
            }
        }
        if act.sync_totp_now {
            self.client.sync_totp_vault_now();
            self.toast_msg = Some(self.i18n.t("totp-toast-synced"));
        }
        if let Some(hash) = act.copy_image_blob {
            match self.copy_preview_image(&hash) {
                Ok(_) => self.toast_msg = Some(self.i18n.t("toast-image-copied")),
                Err(e) => self.toast_msg = Some(format!("Copy image failed: {e}")),
            }
        }
        if let Some((peer_id, hash)) = act.download_clip_image {
            match self
                .client
                .request_clipboard_image_download(peer_id, hash, false)
            {
                Ok(_) => {
                    self.toast_msg = Some(self.i18n.t("image-loading"));
                    self.refresh();
                }
                Err(e) => {
                    self.toast_msg = Some(format!("Download failed: {e}"));
                }
            }
        }
        if let Some(mid) = act.recall_msg {
            let _ = self.client.recall_message(mid);
            self.refresh();
        }
        if let Some((mid, emoji)) = act.react_msg {
            let _ = self.client.add_reaction(mid, emoji);
            self.refresh();
        }
        if let Some(rep) = act.set_reply {
            self.reply_to = Some(rep);
        }
        if let Some(dark) = act.set_dark_mode {
            if self.dark_mode != dark {
                self.dark_mode = dark;
                ui.set_theme(dsh_theme_scaled(dark, self.accent, self.font_scale));
                self.save_prefs();
            }
        }
        if let Some(acc) = act.set_accent {
            if self.accent != acc {
                self.accent = acc;
                ui.set_theme(dsh_theme_scaled(self.dark_mode, acc, self.font_scale));
                self.save_prefs();
            }
        }
        if let Some(scale) = act.set_font_scale {
            if self.font_scale != scale {
                self.font_scale = scale;
                ui.set_theme(dsh_theme_scaled(self.dark_mode, self.accent, scale));
                self.save_prefs();
            }
        }
        if let Some(loc) = act.set_locale {
            self.i18n = I18n::new(loc);
            ui.set_locale(to_cpui_locale(loc));
            self.save_prefs();
        }
        if let Some(enabled) = act.set_auto_sync_clip {
            self.auto_sync_clip = enabled;
            self.client.set_auto_clipboard_sync(enabled);
            self.save_prefs();
        }
        if let Some(enabled) = act.set_notifications {
            self.notifications_enabled = enabled;
            self.save_prefs();
            if enabled && self.prefs_file.is_some() {
                desktop_os::request_notification_permission();
            }
        }
        if let Some(enabled) = act.set_close_to_bg {
            self.close_to_background = enabled;
            self.save_prefs();
        }
        if let Some(enabled) = act.set_launch_at_login {
            let res = if self.prefs_file.is_some() {
                desktop_os::set_launch_at_login(enabled)
            } else {
                Ok(())
            };
            match res {
                Ok(()) => {
                    self.launch_at_login = enabled;
                    self.save_prefs();
                }
                Err(e) => {
                    self.toast_msg = Some(format!("{}: {e}", self.i18n.t("toast-launch-login-failed")));
                }
            }
        }
        if let Some(p) = act.open_path {
            open_in_file_manager(&p);
        }
        if let Some((peer_id, hash, fname, size, chunks, fkey)) = act.download_file {
            match self.client.request_file_download(
                peer_id,
                hash,
                fname.clone(),
                size,
                chunks,
                fkey,
                self.client.downloads_dir(),
            ) {
                Ok(dest) => {
                    self.active_downloads.insert(hash);
                    self.toast_msg = Some(format!("{} → {}", fname, dest.display()));
                    self.refresh();
                }
                Err(e) => {
                    self.toast_msg = Some(format!("Download failed: {e}"));
                }
            }
        }
        if let Some(hash) = act.cancel_download {
            let _ = self.client.cancel_download(hash, true);
            self.active_downloads.remove(&hash);
            self.transfer_stats.remove(&hash);
            self.blob_cache.remove(&hash);
            self.toast_msg = Some(self.i18n.t("toast-download-cancelled"));
            self.refresh();
        }
        if act.run_blob_gc {
            match self.client.run_blob_gc(0, 0) {
                Ok(report) => {
                    self.blob_cache.clear();
                    self.storage_stats = self.client.blob_storage_stats().ok();
                    self.storage_stats_refreshed_at = Some(std::time::Instant::now());
                    let removed = report.removed_orphan_blobs
                        + report.evicted_quota_blobs
                        + report.removed_part_files
                        + report.removed_thumb_files;
                    if report.freed_bytes > 0 || removed > 0 {
                        self.toast_msg = Some(format!(
                            "{} {}",
                            self.i18n.t("toast-cache-cleaned"),
                            format_bytes(report.freed_bytes),
                        ));
                    } else {
                        self.toast_msg = Some(self.i18n.t("toast-cache-nothing"));
                    }
                }
                Err(e) => {
                    self.toast_msg = Some(format!("GC failed: {e}"));
                }
            }
        }
        if act.clear_toast {
            self.active_toast = None;
        }
        // Actions can post a new notice after the banner has already been drawn.
        if act.clear_toast || self.toast_msg.is_some() {
            ui.request_repaint();
        }
    }
}

fn to_cpui_locale(loc: Locale) -> cpui::Locale {
    match loc {
        Locale::ZhCn => cpui::Locale::zh_cn(),
        Locale::EnUs => cpui::Locale::en(),
        Locale::JaJp => cpui::Locale::ja(),
        Locale::KoKr => cpui::Locale::ko(),
    }
}

fn application_icon() -> &'static cpui::Bitmap {
    static ICON: std::sync::OnceLock<cpui::Bitmap> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        cpui::Bitmap::from_png(include_bytes!("../../../assets/blinkim-windows.png"))
            .expect("embedded application icon is valid PNG")
    })
}

pub fn run_desktop_app(config: BlinkConfig) -> BlinkResult<()> {
    let app = BlinkApp::initialize(config)?;
    desktop_os::init_notifications(app.notifications_enabled && app.prefs_file.is_some());
    let opts = app.window_options();
    cpui::run(opts, app).map_err(|e| BlinkError::Internal(format!("cpui run failed: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle_frames(ctx: &mut cpui::Context, target: &mut cpui::Offscreen, app: &mut BlinkApp) {
        for _ in 0..8 {
            let out = ctx.frame(target, app);
            if !out.repaint {
                return;
            }
        }
    }

    fn scroll_chat_by(
        ctx: &mut cpui::Context,
        target: &mut cpui::Offscreen,
        app: &mut BlinkApp,
        delta_y: f32,
    ) {
        ctx.input.pointer = Some((600.0, 400.0));
        ctx.input.scroll = delta_y;
        ctx.input.scroll_notches = false;
        ctx.input.scroll_began = true;
        let _ = ctx.frame(target, app);
        ctx.input.scroll = 0.0;
        ctx.input.scroll_began = false;
        settle_frames(ctx, target, app);
    }

    struct PostUiAction {
        app: BlinkApp,
        pending: Option<UiActions>,
    }

    impl cpui::App for PostUiAction {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            self.app.ui(ui);
            if let Some(act) = self.pending.take() {
                self.app.apply_actions(ui, act);
            }
        }
    }

    fn run_action_frame(
        ctx: &mut cpui::Context,
        target: &mut cpui::Offscreen,
        app: BlinkApp,
        act: UiActions,
    ) -> (BlinkApp, cpui::FrameOutput) {
        let mut probe = PostUiAction { app, pending: Some(act) };
        let out = ctx.frame(target, &mut probe);
        (probe.app, out)
    }

    #[test]
    fn toast_expires_from_latest_notice_and_can_be_dismissed() {
        use std::time::{Duration, Instant};

        let mut cfg = BlinkConfig::default();
        cfg.data_dir = ":memory:".into();
        cfg.enable_lan_discovery = false;
        let mut app = BlinkApp::initialize(cfg).unwrap();
        let start = Instant::now();
        let seconds = Duration::from_secs;
        app.toast_msg = Some("文件已发送".into());
        assert_eq!(app.update_toast(start), Some(seconds(3)));
        assert_eq!(app.update_toast(start + seconds(1)), Some(seconds(2)));
        app.toast_msg = Some("文件已发送".into());
        assert_eq!(app.update_toast(start + seconds(2)), Some(seconds(3)));
        assert_eq!(app.update_toast(start + seconds(3)), Some(seconds(2)));
        assert_eq!(app.update_toast(start + seconds(5)), None);
        assert!(app.active_toast.is_none());

        let mut target = cpui::Offscreen::new(1240.0, 780.0, 1.0).unwrap();
        let mut ctx = cpui::Context::new(dsh_theme_scaled(false, DshAccent::Mist, FontScale::Standard));
        app.toast_msg = Some("文件已发送".into());
        let out = ctx.frame(&mut target, &mut app);
        assert!(out.wake.is_some());
        let act = UiActions {
            clear_toast: true,
            ..Default::default()
        };
        let (app, out) = run_action_frame(&mut ctx, &mut target, app, act);
        assert!(out.repaint);
        assert!(app.active_toast.is_none());
        app.client.shutdown();
    }

    #[test]
    fn app_state_initializes_and_sends_message() {
        let mut cfg = BlinkConfig::default();
        cfg.data_dir = ":memory:".into();
        cfg.enable_lan_discovery = false;
        let mut app = BlinkApp::initialize(cfg).unwrap();
        assert!(!app.conversations.is_empty());
        app.composer_text = "Hello Floating Mist Glass BlinkIM".into();
        app.send_composer();
        assert_eq!(app.messages.len(), 1);
        assert_eq!(
            app.messages[0].body.plain_text(),
            "Hello Floating Mist Glass BlinkIM"
        );
        app.client.shutdown();
    }

    #[test]
    fn chat_scroll_follows_new_messages_and_restores_per_conversation() {
        let mut cfg = BlinkConfig::default();
        cfg.data_dir = ":memory:".into();
        cfg.enable_lan_discovery = false;
        let mut app = BlinkApp::initialize(cfg).unwrap();
        let conv_a = app.active_conv.expect("self conversation");
        let conv_b = app
            .client
            .create_group("Short".into(), vec![])
            .unwrap()
            .conv_id;

        for i in 0..45 {
            app.client
                .send_text(conv_a, format!("message {i} payload"), None, vec![])
                .unwrap();
        }
        app.client
            .send_text(conv_b, "only one".into(), None, vec![])
            .unwrap();
        app.refresh();

        let mut target = cpui::Offscreen::new(1240.0, 780.0, 1.0).unwrap();
        let mut ctx = cpui::Context::new(dsh_theme_scaled(false, DshAccent::Mist, FontScale::Standard));
        settle_frames(&mut ctx, &mut target, &mut app);

        // 1. Initial load of a long conversation lands at bottom.
        let m0 = app.last_chat_scroll.expect("initial scroll metrics");
        assert!(m0.max_offset() > 300.0, "expected overflow, got {m0:?}");
        assert!((m0.offset - m0.max_offset()).abs() <= 1.0, "{m0:?}");
        assert_eq!(app.conv_scroll.get(&conv_a), Some(&crate::state::SavedScroll::Bottom));

        // 2. Sending while at bottom advances to the new bottom.
        app.composer_text = "new at bottom".into();
        app.send_composer();
        settle_frames(&mut ctx, &mut target, &mut app);
        let m1 = app.last_chat_scroll.unwrap();
        assert!(m1.max_offset() > m0.max_offset());
        assert!((m1.offset - m1.max_offset()).abs() <= 1.0, "{m1:?}");

        // 3. Scroll up to ~120.0, then verify sending jumps back to the new bottom.
        let target_offset = 120.0_f32;
        scroll_chat_by(&mut ctx, &mut target, &mut app, target_offset - m1.offset);
        let m_up = app.last_chat_scroll.unwrap();
        assert!((m_up.offset - target_offset).abs() <= 1.0, "{m_up:?}");
        app.composer_text = "jump to bottom".into();
        app.send_composer();
        settle_frames(&mut ctx, &mut target, &mut app);
        let m2 = app.last_chat_scroll.unwrap();
        assert!(m2.max_offset() > m1.max_offset());
        assert!((m2.offset - m2.max_offset()).abs() <= 1.0, "{m2:?}");

        // 4. Scroll up to ~120.0; incoming message (without request_scroll_to_bottom) stays put.
        scroll_chat_by(&mut ctx, &mut target, &mut app, target_offset - m2.offset);
        let m_up2 = app.last_chat_scroll.unwrap();
        assert!((m_up2.offset - target_offset).abs() <= 1.0, "{m_up2:?}");
        app.client
            .send_text(conv_a, "incoming while reading".into(), None, vec![])
            .unwrap();
        app.refresh();
        settle_frames(&mut ctx, &mut target, &mut app);
        let m_after_incoming = app.last_chat_scroll.unwrap();
        assert!(m_after_incoming.max_offset() > m2.max_offset());
        assert!(
            (m_after_incoming.offset - target_offset).abs() <= 1.0,
            "{m_after_incoming:?}"
        );

        // 5. Switch A (120.0) -> short B -> Devices -> Chat -> A restores A to 120.0.
        app.active_conv = Some(conv_b);
        app.refresh();
        settle_frames(&mut ctx, &mut target, &mut app);
        let mb = app.last_chat_scroll.unwrap();
        assert_eq!(mb.max_offset(), 0.0);

        app.nav = crate::state::NavView::Devices;
        settle_frames(&mut ctx, &mut target, &mut app);
        app.nav = crate::state::NavView::Chat;
        app.active_conv = Some(conv_a);
        app.refresh();
        settle_frames(&mut ctx, &mut target, &mut app);
        let m_restored = app.last_chat_scroll.unwrap();
        assert!((m_restored.offset - target_offset).abs() <= 1.0, "{m_restored:?}");

        // 6. Scroll A to very top (0.0) -> B -> A restores 0.0 (not bottom).
        scroll_chat_by(&mut ctx, &mut target, &mut app, -5000.0);
        let m_top = app.last_chat_scroll.unwrap();
        assert!(m_top.offset <= 0.5, "{m_top:?}");
        app.active_conv = Some(conv_b);
        app.refresh();
        settle_frames(&mut ctx, &mut target, &mut app);
        app.active_conv = Some(conv_a);
        app.refresh();
        settle_frames(&mut ctx, &mut target, &mut app);
        let m_top_restored = app.last_chat_scroll.unwrap();
        assert!(m_top_restored.offset <= 0.5, "{m_top_restored:?}");

        // 7. Leave A at bottom -> B -> append message to A -> A lands at new bottom.
        app.composer_text = "back to bottom".into();
        app.send_composer();
        settle_frames(&mut ctx, &mut target, &mut app);
        let m_bot = app.last_chat_scroll.unwrap();
        assert!((m_bot.offset - m_bot.max_offset()).abs() <= 1.0, "{m_bot:?}");
        app.active_conv = Some(conv_b);
        app.refresh();
        settle_frames(&mut ctx, &mut target, &mut app);
        app.client
            .send_text(conv_a, "arrived while away".into(), None, vec![])
            .unwrap();
        app.active_conv = Some(conv_a);
        app.refresh();
        settle_frames(&mut ctx, &mut target, &mut app);
        let m_bot_new = app.last_chat_scroll.unwrap();
        assert!(m_bot_new.max_offset() > m_bot.max_offset());
        assert!((m_bot_new.offset - m_bot_new.max_offset()).abs() <= 1.0, "{m_bot_new:?}");

        // 8. Sending via post-UI apply_actions (Enter / Send button pass order) while scrolled up.
        scroll_chat_by(&mut ctx, &mut target, &mut app, target_offset - m_bot_new.offset);
        let m_up3 = app.last_chat_scroll.unwrap();
        assert!((m_up3.offset - target_offset).abs() <= 1.0, "{m_up3:?}");
        app.composer_text = "via enter action".into();
        ctx.input.keys.push(cpui::Key::Enter);
        let mut act = UiActions::default();
        act.trigger_send = true;
        let (mut app, out) = run_action_frame(&mut ctx, &mut target, app, act);
        assert!(out.repaint || app.scroll_to_bottom_conv.is_none());
        settle_frames(&mut ctx, &mut target, &mut app);
        let m_after_action = app.last_chat_scroll.unwrap();
        assert!(m_after_action.max_offset() > m_bot_new.max_offset());
        assert!(
            (m_after_action.offset - m_after_action.max_offset()).abs() <= 1.0,
            "{m_after_action:?}"
        );

        // 9. Forwarding clipboard text from Clipboard tab while A was scrolled up lands at bottom.
        scroll_chat_by(&mut ctx, &mut target, &mut app, target_offset - m_after_action.offset);
        app.nav = crate::state::NavView::Clipboard;
        settle_frames(&mut ctx, &mut target, &mut app);
        ctx.input.pressed = true;
        ctx.input.released = true;
        let mut fwd = UiActions::default();
        fwd.forward_clip_text = Some("forwarded clip".into());
        let (mut app, _) = run_action_frame(&mut ctx, &mut target, app, fwd);
        settle_frames(&mut ctx, &mut target, &mut app);
        let m_after_fwd = app.last_chat_scroll.unwrap();
        assert_eq!(app.nav, crate::state::NavView::Chat);
        assert!(m_after_fwd.max_offset() > m_after_action.max_offset());
        assert!(
            (m_after_fwd.offset - m_after_fwd.max_offset()).abs() <= 1.0,
            "{m_after_fwd:?}"
        );

        // 10. Deleting a conversation clears its saved scroll state.
        assert!(app.conv_scroll.contains_key(&conv_b));
        app.client.delete_conversation(conv_b).unwrap();
        app.drain_events();
        assert!(!app.conv_scroll.contains_key(&conv_b));

        app.client.shutdown();
    }
}
