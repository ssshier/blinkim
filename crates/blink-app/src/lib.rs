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
mod theme;
mod toolbox;
mod views;

pub use state::{decode_thumbnail_for_bench, BlinkApp, ClipFilter, DrawerTab, NavView, SettingsTab};
pub use theme::{DshAccent, FontScale};

use blink_core::{BlinkError, BlinkResult};
use blink_i18n::Locale;
use blink_sdk::BlinkConfig;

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
    let app = BlinkApp::initialize(config)?;
    let has_prefs = app.prefs_file.is_some();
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
