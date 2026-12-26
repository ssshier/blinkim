//! Desktop OS file-manager right-click / Quick Action menu registration for Quick Drop.

#[cfg(any(target_os = "macos", all(unix, not(target_os = "macos"))))]
use std::path::PathBuf;

/// Returns whether the OS right-click / Quick Action share entry is currently installed.
pub(crate) fn is_os_share_menu_installed() -> bool {
    #[cfg(target_os = "macos")]
    {
        macos_workflow_dir()
            .map(|dir| dir.join("Contents/document.wflow").exists())
            .unwrap_or(false)
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("reg")
            .args(["query", r"HKCU\Software\Classes\*\shell\BlinkIMQuickDrop"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux_desktop_entry_path()
            .map(|p| p.exists())
            .unwrap_or(false)
    }
}

/// Installs or removes the OS right-click / Quick Action entry for BlinkIM Quick Drop.
#[allow(unused_variables)]
pub(crate) fn set_os_share_menu_installed(enabled: bool, menu_label: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let dir = macos_workflow_dir().ok_or_else(|| "HOME is not set".to_string())?;
        if !enabled {
            if dir.exists() {
                std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let contents = dir.join("Contents");
        std::fs::create_dir_all(&contents).map_err(|e| e.to_string())?;
        let escaped_exe = exe.to_string_lossy().replace('\'', "'\\''");
        let shell_cmd = format!("'{}' --quick-drop \"$@\" </dev/null >/dev/null 2>&1 &", escaped_exe);
        let label = if menu_label.trim().is_empty() {
            "Send with BlinkIM"
        } else {
            menu_label.trim()
        };
        std::fs::write(
            contents.join("Info.plist"),
            build_macos_service_info_plist(label),
        )
        .map_err(|e| e.to_string())?;
        std::fs::write(
            contents.join("document.wflow"),
            build_macos_service_wflow(&shell_cmd),
        )
        .map_err(|e| e.to_string())?;
        let _ = std::process::Command::new("/System/Library/CoreServices/pbs")
            .arg("-update")
            .status();
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let keys = [
            r"HKCU\Software\Classes\*\shell\BlinkIMQuickDrop",
            r"HKCU\Software\Classes\Directory\shell\BlinkIMQuickDrop",
        ];
        if !enabled {
            for key in keys {
                let _ = std::process::Command::new("reg")
                    .args(["delete", key, "/f"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
            }
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_str = exe.to_string_lossy();
        let cmd_val = format!("\"{exe_str}\" --quick-drop \"%1\"");
        let icon_val = format!("\"{exe_str}\",0");
        let label = if menu_label.trim().is_empty() {
            "Send with BlinkIM"
        } else {
            menu_label.trim()
        };
        for key in keys {
            let status = std::process::Command::new("reg")
                .args(["add", key, "/ve", "/t", "REG_SZ", "/d", label, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| e.to_string())?;
            if !status.success() {
                return Err("reg add shell key failed".to_string());
            }
            let _ = std::process::Command::new("reg")
                .args(["add", key, "/v", "Icon", "/t", "REG_SZ", "/d", &icon_val, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
            let cmd_key = format!(r"{key}\command");
            let status = std::process::Command::new("reg")
                .args(["add", &cmd_key, "/ve", "/t", "REG_SZ", "/d", &cmd_val, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| e.to_string())?;
            if !status.success() {
                return Err("reg add command key failed".to_string());
            }
        }
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let path = linux_desktop_entry_path().ok_or_else(|| "HOME is not set".to_string())?;
        if !enabled {
            if path.exists() {
                std::fs::remove_file(&path).map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let label = if menu_label.trim().is_empty() {
            "Send with BlinkIM"
        } else {
            menu_label.trim()
        };
        let content = build_linux_desktop_entry(label, &exe.to_string_lossy());
        std::fs::write(&path, content).map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn build_linux_desktop_entry(label: &str, exe_path: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec=\"{}\" --quick-drop %F\nMimeType=application/octet-stream;inode/directory;\nNoDisplay=false\nCategories=Network;Utility;\n",
        label.replace('\n', " "),
        exe_path.replace('"', "\\\"")
    )
}

#[cfg(target_os = "macos")]
fn macos_workflow_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join("Library/Services")
            .join("Send with BlinkIM.workflow"),
    )
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_desktop_entry_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("applications").join("blinkim-quickdrop.desktop"))
}

#[cfg(any(target_os = "macos", test))]
fn build_macos_service_info_plist(label: &str) -> String {
    let escaped = super::xml_escape(label);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
  <key>NSServices</key>\n\
  <array>\n\
    <dict>\n\
      <key>NSMenuItem</key>\n\
      <dict><key>default</key><string>{escaped}</string></dict>\n\
      <key>NSMessage</key>\n\
      <string>runWorkflowAsService</string>\n\
      <key>NSSendFileTypes</key>\n\
      <array><string>public.item</string></array>\n\
    </dict>\n\
  </array>\n\
</dict>\n\
</plist>\n"
    )
}

#[cfg(any(target_os = "macos", test))]
fn build_macos_service_wflow(shell_cmd: &str) -> String {
    let escaped = super::xml_escape(shell_cmd);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
  <key>AMApplicationBuild</key><string>523</string>\n\
  <key>AMApplicationVersion</key><string>2.10</string>\n\
  <key>AMDocumentVersion</key><string>2</string>\n\
  <key>actions</key>\n\
  <array>\n\
    <dict>\n\
      <key>action</key>\n\
      <dict>\n\
        <key>AMActionVersion</key><string>2.0.3</string>\n\
        <key>AMApplication</key><array><string>Automator</string></array>\n\
        <key>AMParameterProperties</key><dict/>\n\
        <key>ActionBundlePath</key><string>/System/Library/Automator/Run Shell Script.action</string>\n\
        <key>ActionName</key><string>Run Shell Script</string>\n\
        <key>ActionParameters</key>\n\
        <dict>\n\
          <key>COMMAND_STRING</key><string>{escaped}</string>\n\
          <key>CheckedForUserDefaultShell</key><true/>\n\
          <key>inputMethod</key><integer>1</integer>\n\
          <key>shell</key><string>/bin/sh</string>\n\
          <key>source</key><string></string>\n\
        </dict>\n\
        <key>BundleIdentifier</key><string>com.apple.RunShellScript</string>\n\
      </dict>\n\
    </dict>\n\
  </array>\n\
  <key>workflowMetaData</key>\n\
  <dict>\n\
    <key>serviceApplicationBundleID</key><string>com.apple.finder</string>\n\
    <key>serviceApplicationPath</key><string>/System/Library/CoreServices/Finder.app</string>\n\
    <key>serviceInputTypeIdentifier</key><string>com.apple.Automator.fileSystemObject</string>\n\
    <key>workflowTypeIdentifier</key><string>com.apple.Automator.servicesMenu</string>\n\
  </dict>\n\
</dict>\n\
</plist>\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_workflow_and_linux_desktop_escape_and_include_quick_drop() {
        let info = build_macos_service_info_plist("Send & Drop <BlinkIM>");
        assert!(info.contains("Send &amp; Drop &lt;BlinkIM&gt;"));
        assert!(info.contains("public.item"));

        let cmd = "'/Applications/BlinkIM.app/Contents/MacOS/BlinkIM' --quick-drop \"$@\" </dev/null >/dev/null 2>&1 &";
        let wflow = build_macos_service_wflow(cmd);
        assert!(wflow.contains("--quick-drop"));
        assert!(wflow.contains("&lt;/dev/null &gt;/dev/null 2&gt;&amp;1 &amp;"));

        let desktop = build_linux_desktop_entry("Send with BlinkIM", "/opt/blink \"bin\"/blink");
        assert!(desktop.contains("Name=Send with BlinkIM"));
        assert!(desktop.contains("--quick-drop %F"));
        assert!(desktop.contains("\\\"bin\\\""));
    }
}
