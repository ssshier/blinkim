//! BlinkIM Desktop Application built with `cpui` (Mist Glass design language).

#![allow(clippy::collapsible_if)]

mod actions;
mod app_shell;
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
    desktop_os::init_notifications(app.notifications_enabled && app.prefs_file.is_some());
    let opts = app.window_options();
    cpui::run(opts, app).map_err(|e| BlinkError::Internal(format!("cpui run failed: {e}")))
}


#[cfg(test)]
mod tests;
