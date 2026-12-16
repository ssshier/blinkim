//! `blink-app`: Native desktop IM workbench implementing the
//! **BlinkIM — Floating Mist Glass** design system
//! on top of `cpui 0.3` + `cpui-icons` + `blink-sdk` + `blink-i18n`.

mod dialogs;
mod state;
mod theme;
mod views;

pub use state::{BlinkApp, ClipFilter, DrawerTab, NavView, SettingsTab};
pub use theme::DshAccent;

use blink_core::{BlinkError, BlinkResult};
use blink_i18n::{I18n, Locale};
use blink_sdk::BlinkConfig;
use cpui::{App, IconName, Options, Shortcut, Ui};
use state::{open_in_file_manager, read_system_clipboard_files, UiActions};
use theme::{dsh_theme, DshPalette};

impl App for BlinkApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        // Ensure background BlinkEvents immediately wake cpui to repaint without user interaction
        self.ensure_event_waker(ui);
        // Real-time event-driven refresh from BlinkClient broadcast channel
        self.drain_events();

        if ui.shortcut_pressed(Shortcut::command('k')) {
            ui.open_dialog("cmd_palette");
        }

        // Native drag-and-drop file transfer onto the workspace
        let dropped: Vec<std::path::PathBuf> = ui.dropped_files().to_vec();
        if !dropped.is_empty() {
            if let Some(cid) = self.active_conv {
                for p in dropped {
                    if let Some(s) = p.to_str() {
                        let _ = self.client.send_file(cid, s);
                    }
                }
                self.toast_msg = Some(self.i18n.t("toast-file-sent"));
                self.refresh();
            }
        }

        let pal = DshPalette::for_mode(self.dark_mode, self.accent);
        let self_id = self.client.self_device_id();
        let self_fp = self.client.self_fingerprint();
        let local_addr = self.client.local_addr();
        let files_hovering = ui.files_hovering();
        let mut act = UiActions::default();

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
                                .icon(IconName::Globe)
                                .small()
                                .ghost()
                                .tooltip(self.i18n.t("settings-lang-title"))
                                .clicked()
                            {
                                act.set_locale = Some(self.i18n.locale().next());
                            }

                            let theme_icon = if self.dark_mode {
                                IconName::Sun
                            } else {
                                IconName::Moon
                            };
                            let theme_tip = if self.dark_mode {
                                self.i18n.t("theme-to-light")
                            } else {
                                self.i18n.t("theme-to-dark")
                            };
                            if ui
                                .button("")
                                .icon(theme_icon)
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
                                    .icon(IconName::Minus)
                                    .icon_only()
                                    .small()
                                    .ghost()
                                    .tooltip(self.i18n.t("win-minimize"))
                                    .clicked()
                                {
                                    win_minimize = true;
                                }

                                let max_icon = if is_maximized {
                                    IconName::WindowRestore
                                } else {
                                    IconName::WindowMaximize
                                };
                                let max_tip = if is_maximized {
                                    self.i18n.t("win-restore")
                                } else {
                                    self.i18n.t("win-maximize")
                                };
                                if ui
                                    .button("")
                                    .icon(max_icon)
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
                                    .icon(IconName::Close)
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
                    // ZONE 1: 56px Floating Frosted Glass Navigation Rail
                    // ================================================================
                    ui.column()
                        .w(56)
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

                            ui.column().gap(10).items_center().children(|ui| {
                                let nav_items = [
                                    (NavView::Chat, IconName::MessageSquare, "nav-messages"),
                                    (NavView::Devices, IconName::Wifi, "nav-devices"),
                                    (NavView::Clipboard, IconName::Clipboard, "nav-clipboard"),
                                ];
                                for (view, icon, tip_key) in nav_items {
                                    let active = self.nav == view;
                                    let tip = self.i18n.t(tip_key);
                                    let btn = if active {
                                        ui.button("").icon(icon).icon_only().primary().tooltip(tip)
                                    } else {
                                        ui.button("").icon(icon).icon_only().ghost().tooltip(tip)
                                    };
                                    if btn.clicked() {
                                        self.nav = view;
                                        self.refresh();
                                    }
                                }
                            });

                            ui.spacer();

                            let settings_active = self.nav == NavView::Settings;
                            let settings_tip = self.i18n.t("nav-settings");
                            let set_btn = if settings_active {
                                ui.button("")
                                    .icon(IconName::Settings)
                                    .icon_only()
                                    .primary()
                                    .tooltip(settings_tip)
                            } else {
                                ui.button("")
                                    .icon(IconName::Settings)
                                    .icon_only()
                                    .ghost()
                                    .tooltip(settings_tip)
                            };
                            if set_btn.clicked() {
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
    }
}

impl BlinkApp {
    fn apply_actions(&mut self, ui: &mut Ui<'_>, act: UiActions) {
        if let Some(cid) = act.select_conv {
            self.active_conv = Some(cid);
            self.refresh();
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
                    if self.active_conv == Some(cid) {
                        self.active_conv = None;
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
        if let Some(pid) = act.open_peer_chat {
            if let Ok(c) = self.client.open_direct_chat(pid) {
                self.active_conv = Some(c.conv_id);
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
            match self.client.connect_manual_address(&self.manual_peer_addr) {
                Ok(_) => {
                    self.toast_msg = Some(format!("QUIC → {}", self.manual_peer_addr));
                    self.manual_peer_addr.clear();
                }
                Err(e) => {
                    self.toast_msg = Some(format!("Invalid address: {e}"));
                }
            }
        }
        if let Some((prev_composer, clip_image_png)) = act.handle_composer_paste {
            let pasted_files = read_system_clipboard_files();
            if !pasted_files.is_empty() {
                // Undo any bare filename text inserted by OS pasteboard alongside file URLs
                self.composer_text = prev_composer;
                for path in pasted_files {
                    self.stage_pasted_file(path);
                }
            } else if let Some(png_bytes) = clip_image_png.filter(|b| !b.is_empty()) {
                self.composer_text = prev_composer;
                self.stage_pasted_image(&png_bytes);
            }
        }
        if let Some(idx) = act.remove_attachment {
            if idx < self.pending_attachments.len() {
                self.pending_attachments.remove(idx);
            }
        }
        if act.trigger_send {
            self.send_composer();
        }
        if self.pending_clip != self.active_conv || self.nav != NavView::Chat {
            self.pending_clip = None;
        }
        if act.trigger_clip {
            self.pending_clip = self.active_conv;
            self.nav = NavView::Chat;
        }
        if let Some(cid) = act.confirm_clip {
            if self.pending_clip.take() == Some(cid) && self.active_conv == Some(cid) {
                match self.client.push_clipboard(cid) {
                    Ok(_) => self.toast_msg = Some(self.i18n.t("toast-clip-pushed")),
                    Err(e) => self.toast_msg = Some(format!("Clipboard error: {e}")),
                }
                self.refresh();
            }
        }
        if let Some(txt) = act.forward_clip_text {
            if let Some(cid) = self.active_conv {
                let _ = self.client.send_text(cid, txt, None, vec![]);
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
                ui.set_theme(dsh_theme(dark, self.accent));
            }
        }
        if let Some(acc) = act.set_accent {
            if self.accent != acc {
                self.accent = acc;
                ui.set_theme(dsh_theme(self.dark_mode, acc));
            }
        }
        if let Some(loc) = act.set_locale {
            self.i18n = I18n::new(loc);
            ui.set_locale(to_cpui_locale(loc));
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
        if act.clear_toast {
            self.toast_msg = None;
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
    let opts = Options::new("BlinkIM")
        .size(1240, 780)
        .min_size(860, 580)
        .locale(to_cpui_locale(app.i18n.locale()))
        .theme(dsh_theme(false, DshAccent::Mist));
    #[cfg(target_os = "windows")]
    let opts = opts.icon(application_icon().clone());
    #[cfg(target_os = "macos")]
    let opts = opts.integrated_title_bar(true);
    #[cfg(not(target_os = "macos"))]
    let opts = opts.decorations(false);
    cpui::run(opts, app).map_err(|e| BlinkError::Internal(format!("cpui run failed: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
