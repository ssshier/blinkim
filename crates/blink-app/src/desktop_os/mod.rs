//! Native desktop OS integration helpers (notifications and launch-at-login).
//!
//! - **macOS**: uses `UNUserNotificationCenter` + `UNUserNotificationCenterDelegate` inside an
//!   `.app` bundle (with `CFBundleIdentifier`), embedding `conv_id` in `userInfo` and grouping by
//!   `threadIdentifier`. Falls back to `osascript` only when executed as a bare binary (e.g.
//!   `cargo run`), where `UNUserNotificationCenter.currentNotificationCenter` throws an exception.
//! - **Windows**: sets explicit AUMID `dev.blinkim.windows`, registers per-user metadata under
//!   `HKCU\Software\Classes\AppUserModelId\dev.blinkim.windows`, and delivers in-process WinRT
//!   `ToastGeneric` notifications on a persistent MTA worker thread with `Activated` / `Dismissed`
//!   / `Failed` handlers so clicking a toast focuses BlinkIM and opens the target conversation.
//! - **Linux / other Unix**: uses `notify-send`.

use blink_core::ConversationId;
use std::sync::{Mutex, OnceLock};

#[cfg(any(target_os = "macos", target_os = "windows"))]
use std::sync::atomic::AtomicU64;

#[cfg(any(target_os = "macos", target_os = "windows"))]
static NOTIF_SEQ: AtomicU64 = AtomicU64::new(1);

#[cfg_attr(target_os = "macos", allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrayAction {
    Show,
    Quit,
}

static NOTIF_WAKER: OnceLock<Mutex<Option<cpui::Waker>>> = OnceLock::new();
static PENDING_OPEN_CONV: OnceLock<Mutex<Option<ConversationId>>> = OnceLock::new();
static PENDING_TRAY_ACTION: OnceLock<Mutex<Option<TrayAction>>> = OnceLock::new();
static PENDING_OS_SHARE: OnceLock<Mutex<Vec<std::path::PathBuf>>> = OnceLock::new();

fn waker_slot() -> &'static Mutex<Option<cpui::Waker>> {
    NOTIF_WAKER.get_or_init(|| Mutex::new(None))
}

fn pending_conv_slot() -> &'static Mutex<Option<ConversationId>> {
    PENDING_OPEN_CONV.get_or_init(|| Mutex::new(None))
}

fn pending_tray_slot() -> &'static Mutex<Option<TrayAction>> {
    PENDING_TRAY_ACTION.get_or_init(|| Mutex::new(None))
}

fn pending_os_share_slot() -> &'static Mutex<Vec<std::path::PathBuf>> {
    PENDING_OS_SHARE.get_or_init(|| Mutex::new(Vec::new()))
}

/// Initializes native desktop notifications as early as possible on app startup (before the UI
/// event loop starts and before the main window is created).
#[allow(unused_variables)]
pub(crate) fn init_notifications(request_permission: bool) {
    #[cfg(target_os = "macos")]
    macos::init(request_permission);

    #[cfg(target_os = "windows")]
    windows_notif::init();
}

/// Requests OS notification authorization when the user enables notifications.
pub(crate) fn request_notification_permission() {
    #[cfg(target_os = "macos")]
    macos::request_permission();
}

/// Registers the `cpui::Waker` used to wake the UI event loop when a notification is clicked.
pub(crate) fn register_notification_waker(waker: cpui::Waker) {
    if let Ok(mut guard) = waker_slot().lock() {
        *guard = Some(waker);
    }
    // If a notification click arrived before the waker was registered (e.g. cold launch), wake now.
    let has_pending = pending_conv_slot()
        .lock()
        .map(|g| g.is_some())
        .unwrap_or(false)
        || pending_tray_slot()
            .lock()
            .map(|g| g.is_some())
            .unwrap_or(false)
        || pending_os_share_slot()
            .lock()
            .map(|g| !g.is_empty())
            .unwrap_or(false);
    if has_pending {
        wake_ui();
    }
}

/// Enqueues file/folder paths received from OS right-click / Quick Action share.
pub(crate) fn enqueue_os_share_paths(paths: Vec<std::path::PathBuf>) {
    if paths.is_empty() {
        return;
    }
    if let Ok(mut guard) = pending_os_share_slot().lock() {
        guard.extend(paths);
    }
    wake_ui();
}

/// Returns and clears all pending OS-shared file/folder paths.
pub(crate) fn take_pending_os_share_paths() -> Vec<std::path::PathBuf> {
    pending_os_share_slot()
        .lock()
        .map(|mut g| std::mem::take(&mut *g))
        .unwrap_or_default()
}

/// Returns and clears the latest conversation requested by clicking an OS notification.
pub(crate) fn take_pending_open_conversation() -> Option<ConversationId> {
    pending_conv_slot().lock().ok()?.take()
}

/// Returns and clears the latest action triggered from the Windows / Linux system tray.
pub(crate) fn take_pending_tray_action() -> Option<TrayAction> {
    pending_tray_slot().lock().ok()?.take()
}

#[cfg(any(target_os = "windows", target_os = "linux", test))]
pub(super) fn enqueue_tray_action(action: TrayAction) {
    if let Ok(mut guard) = pending_tray_slot().lock() {
        *guard = Some(action);
    }
    wake_ui();
}

/// Initializes the Windows / Linux system tray icon (no-op on macOS where the Dock handles it).
#[allow(unused_variables)]
pub(crate) fn init_tray(open_label: &str, quit_label: &str) {
    #[cfg(target_os = "windows")]
    windows_tray::init(open_label, quit_label);

    #[cfg(target_os = "linux")]
    linux_tray::init(open_label, quit_label);
}

/// Updates localized menu labels on the system tray icon after a runtime language switch.
#[allow(unused_variables)]
pub(crate) fn update_tray_labels(open_label: &str, quit_label: &str) {
    #[cfg(target_os = "windows")]
    windows_tray::update_labels(open_label, quit_label);

    #[cfg(target_os = "linux")]
    linux_tray::update_labels(open_label, quit_label);
}

/// Removes the system tray icon cleanly before application exit.
pub(crate) fn shutdown_tray() {
    #[cfg(target_os = "windows")]
    windows_tray::shutdown();

    #[cfg(target_os = "linux")]
    linux_tray::shutdown();
}

fn wake_ui() {
    let waker = waker_slot().lock().ok().and_then(|g| g.clone());
    if let Some(waker) = waker {
        waker.wake();
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn enqueue_open_conversation(conv_id: ConversationId) {
    if let Ok(mut guard) = pending_conv_slot().lock() {
        *guard = Some(conv_id);
    }
    wake_ui();
}

/// Updates the macOS Dock unread badge while no window is open (background mode).
#[allow(unused_variables)]
pub(crate) fn set_dock_badge(unread: u32) {
    #[cfg(target_os = "macos")]
    macos::set_dock_badge(unread);
}

/// Requests macOS Dock attention bounce while no window is open (background mode).
pub(crate) fn request_dock_attention() {
    #[cfg(target_os = "macos")]
    macos::request_dock_attention();
}

/// Brings the desktop application to the foreground (called from the UI thread on click).
pub(crate) fn activate_app() {
    #[cfg(target_os = "macos")]
    macos::activate_app();

    #[cfg(target_os = "windows")]
    windows_notif::activate_app();
}

#[allow(unused_variables)]
pub(crate) fn send_os_notification(conv_id: ConversationId, title: &str, body: &str) {
    let title = sanitize_line(title, 80);
    let body = sanitize_line(body, 180);
    if title.is_empty() && body.is_empty() {
        return;
    }

    #[cfg(target_os = "macos")]
    macos::send(conv_id, title, body);

    #[cfg(target_os = "windows")]
    windows_notif::send(conv_id, title, body);

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::thread::Builder::new()
            .name("blink-os-notify".into())
            .spawn(move || {
                let _ = std::process::Command::new("notify-send")
                    .arg("--app-name=BlinkIM")
                    .arg("--")
                    .arg(&title)
                    .arg(&body)
                    .status();
            })
            .ok();
    }
}

/// Dismisses delivered notifications belonging to `conv_id` once the user opens or reads it.
#[allow(unused_variables)]
pub(crate) fn clear_conversation_notifications(conv_id: ConversationId) {
    #[cfg(target_os = "macos")]
    macos::clear_conversation(conv_id);

    #[cfg(target_os = "windows")]
    windows_notif::clear_conversation(conv_id);
}

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod windows_notif;

#[cfg(target_os = "windows")]
mod windows_tray;

#[cfg(target_os = "linux")]
mod linux_tray;

pub(crate) mod share_ipc;
pub(crate) mod share_menu;
pub(crate) mod updater;

pub(crate) fn set_launch_at_login(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME").ok_or_else(|| "HOME is not set".to_string())?;
        let agents_dir = std::path::PathBuf::from(home).join("Library/LaunchAgents");
        let plist_path = agents_dir.join("dev.blinkim.BlinkIM.plist");
        if !enabled {
            if plist_path.exists() {
                std::fs::remove_file(&plist_path).map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_str = exe.to_string_lossy();
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\">\n\
             <dict>\n\
               <key>Label</key>\n\
               <string>dev.blinkim.BlinkIM</string>\n\
               <key>ProgramArguments</key>\n\
               <array>\n\
                 <string>{}</string>\n\
               </array>\n\
               <key>RunAtLoad</key>\n\
               <true/>\n\
             </dict>\n\
             </plist>\n",
            xml_escape(&exe_str)
        );
        std::fs::create_dir_all(&agents_dir).map_err(|e| e.to_string())?;
        std::fs::write(&plist_path, plist).map_err(|e| e.to_string())?;
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if !enabled {
            let _ = std::process::Command::new("reg")
                .args(["delete", KEY, "/v", "BlinkIM", "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let quoted = format!("\"{}\"", exe.to_string_lossy());
        let status = std::process::Command::new("reg")
            .args(["add", KEY, "/v", "BlinkIM", "/t", "REG_SZ", "/d", &quoted, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("reg add returned non-zero status".to_string())
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
            })
            .ok_or_else(|| "HOME is not set".to_string())?;
        let dir = base.join("autostart");
        let desktop_path = dir.join("blinkim.desktop");
        if !enabled {
            if desktop_path.exists() {
                std::fs::remove_file(&desktop_path).map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        let exe = resolve_linux_launch_exe()?;
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=BlinkIM\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\n",
            exe.to_string_lossy().replace('"', "\\\"")
        );
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::write(&desktop_path, content).map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
pub(super) fn resolve_linux_launch_exe_from(
    appimage_env: Option<std::ffi::OsString>,
    current_exe: std::path::PathBuf,
) -> std::path::PathBuf {
    match appimage_env {
        Some(raw) if !raw.is_empty() => std::path::PathBuf::from(raw),
        _ => current_exe,
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(super) fn resolve_linux_launch_exe() -> Result<std::path::PathBuf, String> {
    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(resolve_linux_launch_exe_from(
        std::env::var_os("APPIMAGE"),
        current,
    ))
}

#[cfg(any(target_os = "linux", test))]
pub(super) fn is_appimage_env(appimage_env: Option<&std::ffi::OsStr>) -> bool {
    appimage_env.is_some_and(|v| !v.is_empty())
}

pub(crate) fn sanitize_line(input: &str, max_chars: usize) -> String {
    let collapsed: String = input.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = collapsed.chars();
    let trimmed: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{trimmed}…")
    } else {
        trimmed
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn encode_conv_id(conv_id: ConversationId) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for &b in &conv_id.0 {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn decode_conv_id(raw: &str) -> Option<ConversationId> {
    let bytes = raw.trim().as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let hex_val = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        let hi = hex_val(bytes[i * 2])?;
        let lo = hex_val(bytes[i * 2 + 1])?;
        *slot = (hi << 4) | lo;
    }
    Some(ConversationId(out))
}

#[cfg(any(target_os = "windows", test))]
fn format_toast_launch(conv_id: ConversationId) -> String {
    format!("conv={}", encode_conv_id(conv_id))
}

#[cfg(any(target_os = "windows", test))]
fn parse_toast_launch(args: &str) -> Option<ConversationId> {
    for part in args.trim().split('&') {
        if let Some(val) = part.trim().strip_prefix("conv=") {
            return decode_conv_id(val);
        }
    }
    None
}

#[cfg(any(target_os = "windows", test))]
fn toast_group_id(conv_id: ConversationId) -> String {
    encode_conv_id(conv_id).chars().take(16).collect()
}

#[cfg(any(target_os = "windows", test))]
fn toast_tag_id(seq: u64) -> String {
    format!("m{:015x}", seq & 0x0fff_ffff_ffff_ffff)
}

#[cfg(any(target_os = "windows", test))]
fn build_windows_toast_xml(conv_id: ConversationId, title: &str, body: &str) -> String {
    format!(
        "<toast launch=\"{}\" activationType=\"foreground\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        format_toast_launch(conv_id),
        xml_escape(title),
        xml_escape(body),
    )
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}


#[cfg(test)]
mod tests;
