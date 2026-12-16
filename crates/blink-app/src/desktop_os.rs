//! Native desktop OS integration helpers (notifications and launch-at-login) without extra dependencies.

#[allow(unused_variables)]
pub(crate) fn send_os_notification(title: &str, body: &str) {
    let title = sanitize_line(title, 80);
    let body = sanitize_line(body, 180);
    if title.is_empty() && body.is_empty() {
        return;
    }
    std::thread::Builder::new()
        .name("blink-os-notify".into())
        .spawn(move || {
            #[cfg(target_os = "macos")]
            {
                let _ = std::process::Command::new("osascript")
                    .arg("-e")
                    .arg("on run {notifBody, notifTitle}")
                    .arg("-e")
                    .arg("display notification notifBody with title notifTitle")
                    .arg("-e")
                    .arg("end run")
                    .arg("--")
                    .arg(&body)
                    .arg(&title)
                    .status();
            }

            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null
$esc = { param($s) [System.Security.SecurityElement]::Escape($s) }
$t = & $esc $env:BLINK_NOTIF_TITLE
$b = & $esc $env:BLINK_NOTIF_BODY
$xml = New-Object Windows.Data.Xml.Dom.XmlDocument
$xml.LoadXml("<toast><visual><binding template='ToastText02'><text id='1'>$t</text><text id='2'>$b</text></binding></visual></toast>")
$toast = New-Object Windows.UI.Notifications.ToastNotification $xml
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('BlinkIM').Show($toast)
"#;
                let _ = std::process::Command::new("powershell")
                    .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
                    .env("BLINK_NOTIF_TITLE", &title)
                    .env("BLINK_NOTIF_BODY", &body)
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
            }

            #[cfg(all(unix, not(target_os = "macos")))]
            {
                let _ = std::process::Command::new("notify-send")
                    .arg("--app-name=BlinkIM")
                    .arg("--")
                    .arg(&title)
                    .arg(&body)
                    .status();
            }
        })
        .ok();
}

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
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=BlinkIM\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\n",
            exe.to_string_lossy().replace('"', "\\\"")
        );
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::write(&desktop_path, content).map_err(|e| e.to_string())?;
        Ok(())
    }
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

#[cfg(target_os = "macos")]
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_and_truncates_notification_lines() {
        assert_eq!(sanitize_line("  hello\n\tworld  ", 20), "hello world");
        assert_eq!(sanitize_line("abcdef", 4), "abcd…");
    }
}
