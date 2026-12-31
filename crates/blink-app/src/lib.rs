//! BlinkIM Desktop Application built with `cpui` (Mist Glass design language).

#![allow(clippy::collapsible_if)]

mod actions;
mod app_shell;
mod app_shell_chrome;
mod components;
mod desktop_os;
mod desktop_prefs;
mod dialogs;
mod icons;
mod palette;
mod state;
mod stickers;
mod theme;
mod toolbox;
mod views;

pub use state::{decode_thumbnail_for_bench, BlinkApp, ClipFilter, DrawerTab, NavView, SettingsTab};
pub use theme::{DshAccent, FontScale};

use blink_core::{BlinkError, BlinkResult};
use blink_i18n::Locale;
use blink_sdk::BlinkConfig;

pub(crate) const CMD_PALETTE_SHORTCUT: &str = if cfg!(target_os = "macos") {
    "Cmd+K"
} else {
    "Ctrl+K"
};

pub(crate) fn to_cpui_locale(loc: Locale) -> cpui::Locale {
    match loc {
        Locale::ZhCn => cpui::Locale::zh_cn(),
        Locale::EnUs => cpui::Locale::en(),
        Locale::JaJp => cpui::Locale::ja(),
        Locale::KoKr => cpui::Locale::ko(),
    }
}

pub(crate) fn application_icon() -> &'static cpui::Bitmap {
    static ICON: std::sync::OnceLock<cpui::Bitmap> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        cpui::Bitmap::from_png(include_bytes!("../../../assets/blinkim-windows.png"))
            .expect("embedded application icon is valid PNG")
    })
}

pub fn run_desktop_app(config: BlinkConfig) -> BlinkResult<()> {
    run_desktop_app_with_args(config, &[])
}

pub fn run_desktop_app_with_args(config: BlinkConfig, args: &[String]) -> BlinkResult<()> {
    let initial_share_paths = desktop_os::share_ipc::parse_quick_drop_args(args);
    let data_dir_path = std::path::PathBuf::from(&config.data_dir);
    let is_memory = config.data_dir == ":memory:";

    if !is_memory
        && !initial_share_paths.is_empty()
        && desktop_os::share_ipc::try_forward_share_to_running_instance(
            &data_dir_path,
            &initial_share_paths,
        )
    {
        return Ok(());
    }

    let mut app = BlinkApp::initialize(config)?;
    let has_prefs = app.prefs_file.is_some();
    if !initial_share_paths.is_empty() {
        app.pending_os_share_paths = initial_share_paths;
        app.os_share_dialog_requested = true;
    }
    let _share_ipc_guard = if !is_memory && has_prefs {
        desktop_os::share_ipc::start_share_ipc_listener(&data_dir_path, |paths| {
            desktop_os::enqueue_os_share_paths(paths);
        })
    } else {
        None
    };

    desktop_os::init_notifications(app.notifications_enabled && has_prefs);
    if has_prefs {
        desktop_os::init_tray(&app.i18n.t("tray-open"), &app.i18n.t("tray-quit"));
    }
    let opts = app.window_options();
    let res = cpui::run(opts, app).map_err(|e| BlinkError::Internal(format!("cpui run failed: {e}")));
    desktop_os::shutdown_tray();
    res
}


#[cfg(test)]
mod tests;
