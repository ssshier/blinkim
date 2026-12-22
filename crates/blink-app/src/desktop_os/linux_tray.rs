//! Linux StatusNotifierItem system tray via pure-Rust `ksni` (zero C library dependencies).

use super::{enqueue_tray_action, TrayAction};
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::StandardItem;
use std::sync::{Mutex, OnceLock};

const ICON_PNG: &[u8] = include_bytes!("../../../../assets/blinkim-windows.png");

struct BlinkLinuxTray {
    open_label: String,
    quit_label: String,
    icon: Vec<ksni::Icon>,
}

impl ksni::Tray for BlinkLinuxTray {
    fn id(&self) -> String {
        "dev.blinkim.BlinkIM".to_string()
    }

    fn title(&self) -> String {
        "BlinkIM".to_string()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icon.clone()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        enqueue_tray_action(TrayAction::Show);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        vec![
            StandardItem {
                label: self.open_label.clone(),
                activate: Box::new(|_| enqueue_tray_action(TrayAction::Show)),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: self.quit_label.clone(),
                activate: Box::new(|_| enqueue_tray_action(TrayAction::Quit)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

static TRAY_HANDLE: OnceLock<Mutex<Option<Handle<BlinkLinuxTray>>>> = OnceLock::new();

fn handle_slot() -> &'static Mutex<Option<Handle<BlinkLinuxTray>>> {
    TRAY_HANDLE.get_or_init(|| Mutex::new(None))
}

fn decode_tray_icon() -> Vec<ksni::Icon> {
    let Ok(img) = image::load_from_memory(ICON_PNG) else {
        return Vec::new();
    };
    let rgba = img
        .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let mut argb = Vec::with_capacity((rgba.width() * rgba.height() * 4) as usize);
    for px in rgba.pixels() {
        argb.push(px[3]);
        argb.push(px[0]);
        argb.push(px[1]);
        argb.push(px[2]);
    }
    vec![ksni::Icon {
        width: rgba.width() as i32,
        height: rgba.height() as i32,
        data: argb,
    }]
}

pub(super) fn init(open_label: &str, quit_label: &str) {
    let tray = BlinkLinuxTray {
        open_label: open_label.to_string(),
        quit_label: quit_label.to_string(),
        icon: decode_tray_icon(),
    };
    match tray.spawn() {
        Ok(handle) => {
            if let Ok(mut g) = handle_slot().lock() {
                *g = Some(handle);
            }
        }
        Err(err) => {
            tracing::debug!(error = %err, "Linux system tray unavailable (headless or no SNI host)");
        }
    }
}

pub(super) fn update_labels(open_label: &str, quit_label: &str) {
    let open = open_label.to_string();
    let quit = quit_label.to_string();
    if let Ok(g) = handle_slot().lock() {
        if let Some(handle) = g.as_ref() {
            let _ = handle.update(move |tray| {
                tray.open_label = open;
                tray.quit_label = quit;
            });
        }
    }
}

pub(super) fn shutdown() {
    if let Ok(mut g) = handle_slot().lock() {
        if let Some(handle) = g.take() {
            handle.shutdown();
        }
    }
}
