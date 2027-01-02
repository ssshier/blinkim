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
    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Get-Clipboard -TextFormatType Html",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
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
