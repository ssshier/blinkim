//! Platform-specific HTML/RTF clipboard readers for rich-text Markdown conversion.
//! Only invoked on explicit user paste or explicit clipboard push (never in background polling).

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) fn read_system_clipboard_html() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        read_macos_pasteboard_html()
    }
    #[cfg(target_os = "windows")]
    {
        read_windows_clipboard_html()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        read_linux_clipboard_html()
    }
}

#[cfg(target_os = "macos")]
fn read_macos_pasteboard_html() -> Option<String> {
    // Prefer `public.html`; fall back to converting `public.rtf` (Apple Notes / Pages / TextEdit)
    // into HTML via AppKit NSAttributedString in a single fast JXA invocation.
    let script = concat!(
        "ObjC.import('AppKit');",
        "var pb = $.NSPasteboard.generalPasteboard;",
        "var html = pb.stringForType('public.html');",
        "if (html && html.js && html.js.length > 0) { html.js; } else {",
        "  var rtf = pb.dataForType('public.rtf');",
        "  if (rtf && rtf.length > 0) {",
        "    var attr = $.NSAttributedString.alloc.initWithRTFDocumentAttributes(rtf, null);",
        "    if (attr && attr.length > 0) {",
        "      var opts = $.NSDictionary.dictionaryWithObjectForKey('NSHTML', 'DocumentType');",
        "      var data = attr.dataFromRangeDocumentAttributesError({location: 0, length: attr.length}, opts, null);",
        "      if (data && data.length > 0) {",
        "        var s = $.NSString.alloc.initWithDataEncoding(data, $.NSUTF8StringEncoding);",
        "        s && s.js ? s.js : '';",
        "      } else { ''; }",
        "    } else { ''; }",
        "  } else { ''; }",
        "}"
    );
    let output = std::process::Command::new("osascript")
        .args(["-l", "JavaScript", "-e", script])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

#[cfg(target_os = "windows")]
fn read_windows_clipboard_html() -> Option<String> {
    use std::ffi::c_void;

    // "HTML Format\0" encoded as UTF-16LE for RegisterClipboardFormatW.
    const HTML_FORMAT_W: [u16; 12] = [
        b'H' as u16,
        b'T' as u16,
        b'M' as u16,
        b'L' as u16,
        b' ' as u16,
        b'F' as u16,
        b'o' as u16,
        b'r' as u16,
        b'm' as u16,
        b'a' as u16,
        b't' as u16,
        0,
    ];
    const MAX_CLIP_HTML_BYTES: usize = 4 * 1024 * 1024;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClipboardFormatW(lpsz_format: *const u16) -> u32;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn OpenClipboard(h_wnd_new_owner: *mut c_void) -> i32;
        fn GetClipboardData(u_format: u32) -> *mut c_void;
        fn CloseClipboard() -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalLock(h_mem: *mut c_void) -> *const u8;
        fn GlobalUnlock(h_mem: *mut c_void) -> i32;
        fn GlobalSize(h_mem: *mut c_void) -> usize;
    }

    struct ClipboardGuard;
    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }

    struct GlobalLockGuard(*mut c_void);
    impl Drop for GlobalLockGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = GlobalUnlock(self.0);
            }
        }
    }

    unsafe {
        let fmt = RegisterClipboardFormatW(HTML_FORMAT_W.as_ptr());
        if fmt == 0 || IsClipboardFormatAvailable(fmt) == 0 {
            return None;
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
            return None;
        }
        let _clip = ClipboardGuard;
        let handle = GetClipboardData(fmt);
        if handle.is_null() {
            return None;
        }
        let size = GlobalSize(handle);
        if size == 0 || size > MAX_CLIP_HTML_BYTES {
            return None;
        }
        let ptr = GlobalLock(handle);
        if ptr.is_null() {
            return None;
        }
        let _lock = GlobalLockGuard(handle);
        let bytes = std::slice::from_raw_parts(ptr, size);
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        let text = String::from_utf8_lossy(&bytes[..end]).trim().to_string();
        (!text.is_empty()).then_some(text)
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn read_linux_clipboard_html() -> Option<String> {
    let output = std::process::Command::new("wl-paste")
        .args(["--no-newline", "--type", "text/html"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .or_else(|| {
            std::process::Command::new("xclip")
                .args(["-selection", "clipboard", "-t", "text/html", "-o"])
                .output()
                .ok()
                .filter(|o| o.status.success())
        })?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}
