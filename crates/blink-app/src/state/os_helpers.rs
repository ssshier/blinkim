//! Desktop OS clipboard file-list reader and file-manager launcher.

pub(crate) fn read_system_clipboard_files() -> Vec<std::path::PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let script = "ObjC.import('AppKit'); var pb = $.NSPasteboard.generalPasteboard; var items = pb.pasteboardItems; var out = []; if (items && items.count) { for (var i = 0; i < items.count; i++) { var s = items.objectAtIndex(i).stringForType('public.file-url'); if (s && s.js) { var u = $.NSURL.URLWithString(s); var fp = u ? (u.filePathURL || u) : null; if (fp && fp.path && fp.path.js) out.push(fp.path.js); } } } out.join('\\n');";
        if let Ok(output) = std::process::Command::new("osascript")
            .args(["-l", "JavaScript", "-e", script])
            .output()
        {
            if output.status.success() {
                return String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(std::path::PathBuf::from)
                    .filter(|p| p.is_file())
                    .collect();
            }
        }
        Vec::new()
    }
    #[cfg(target_os = "windows")]
    {
        read_windows_clipboard_files()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let raw = std::process::Command::new("wl-paste")
            .args(["--type", "text/uri-list"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .or_else(|| {
                std::process::Command::new("xclip")
                    .args(["-selection", "clipboard", "-t", "text/uri-list", "-o"])
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
            });
        let Some(output) = raw else {
            return Vec::new();
        };
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .filter_map(|l| l.strip_prefix("file://"))
            .map(|p| std::path::PathBuf::from(percent_decode_path(p)))
            .filter(|p| p.is_file())
            .collect()
    }
}

#[cfg(target_os = "windows")]
fn read_windows_clipboard_files() -> Vec<std::path::PathBuf> {
    use std::ffi::{c_void, OsString};
    use std::os::windows::ffi::OsStringExt;

    const CF_HDROP: u32 = 15;

    #[link(name = "user32")]
    extern "system" {
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn OpenClipboard(h_wnd_new_owner: *mut c_void) -> i32;
        fn GetClipboardData(u_format: u32) -> *mut c_void;
        fn CloseClipboard() -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn DragQueryFileW(
            h_drop: *mut c_void,
            i_file: u32,
            lpsz_file: *mut u16,
            cch: u32,
        ) -> u32;
    }

    struct ClipboardGuard;
    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }

    let raw_paths = unsafe {
        if IsClipboardFormatAvailable(CF_HDROP) == 0 {
            return Vec::new();
        }
        let mut opened = false;
        for _ in 0..5 {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        if !opened {
            return Vec::new();
        }
        let _guard = ClipboardGuard;
        let hdrop = GetClipboardData(CF_HDROP);
        if hdrop.is_null() {
            return Vec::new();
        }
        let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, std::ptr::null_mut(), 0).min(4096);
        let mut raw = Vec::with_capacity(count as usize);
        for i in 0..count {
            let len = DragQueryFileW(hdrop, i, std::ptr::null_mut(), 0);
            if len == 0 || len > 32_768 {
                continue;
            }
            let mut buf = vec![0u16; (len as usize) + 1];
            let written = DragQueryFileW(hdrop, i, buf.as_mut_ptr(), buf.len() as u32);
            let n = (written as usize).min(buf.len());
            if n > 0 {
                raw.push(std::path::PathBuf::from(OsString::from_wide(&buf[..n])));
            }
        }
        raw
    };
    // Perform filesystem `is_file()` checks after releasing the system clipboard lock
    // so slow network shares never block clipboard access for other apps.
    raw_paths.into_iter().filter(|p| p.is_file()).collect()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn percent_decode_path(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn open_in_file_manager(path: &std::path::Path) {
    let target = if path.is_file() {
        path.parent().unwrap_or(path)
    } else {
        path
    };
    let _ = std::fs::create_dir_all(target);
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(target).spawn();
    #[cfg(target_os = "macos")]
    {
        if path.is_file() {
            let _ = std::process::Command::new("open").args(["-R"]).arg(path).spawn();
        } else {
            let _ = std::process::Command::new("open").arg(target).spawn();
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(target).spawn();
}

pub(crate) fn open_external_url(url: &str) {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    let allowed = lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("mailto:");
    if !allowed
        || trimmed
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '"')
    {
        return;
    }
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(trimmed).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", trimmed])
        .spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(trimmed).spawn();
}
