#[cfg(not(any(target_os = "android", target_os = "ios")))]
use blink_clipboard::SystemClipboard;
use blink_core::{BlinkError, BlinkEvent, BlinkResult, DEFAULT_AUTO_DOWNLOAD_LIMIT};
use parking_lot::Mutex;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct BlinkConfig {
    pub data_dir: String,
    pub device_name: String,
    pub listen_port: u16,
    pub auto_download_limit: u64,
    pub enable_lan_discovery: bool,
}

impl BlinkConfig {
    pub fn system_device_name() -> String {
        #[cfg(target_os = "macos")]
        if let Ok(output) = std::process::Command::new("/usr/sbin/scutil")
            .args(["--get", "ComputerName"])
            .output()
        {
            let name = String::from_utf8_lossy(&output.stdout);
            if output.status.success() && !name.trim().is_empty() {
                return name.trim().to_owned();
            }
        }
        #[cfg(unix)]
        if let Ok(output) = std::process::Command::new("/bin/hostname").output() {
            let name = String::from_utf8_lossy(&output.stdout);
            if output.status.success() && !name.trim().is_empty() {
                return name.trim().to_owned();
            }
        }
        ["COMPUTERNAME", "HOSTNAME"]
            .iter()
            .filter_map(|key| std::env::var(key).ok())
            .find(|name| !name.trim().is_empty())
            .unwrap_or_else(|| std::env::consts::OS.to_owned())
    }

    /// Returns the OS-standard per-user data directory for BlinkIM:
    /// - Windows: `%LOCALAPPDATA%\BlinkIM`
    /// - macOS: `~/Library/Application Support/BlinkIM`
    /// - Linux/Unix: `$XDG_DATA_HOME/blinkim` or `~/.local/share/blinkim`
    pub fn default_data_dir() -> PathBuf {
        #[cfg(target_os = "windows")]
        {
            if let Ok(local) = std::env::var("LOCALAPPDATA") {
                if !local.is_empty() {
                    return PathBuf::from(local).join("BlinkIM");
                }
            }
            if let Ok(profile) = std::env::var("USERPROFILE") {
                if !profile.is_empty() {
                    return PathBuf::from(profile)
                        .join("AppData")
                        .join("Local")
                        .join("BlinkIM");
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            if let Ok(home) = std::env::var("HOME") {
                if !home.is_empty() {
                    return PathBuf::from(home)
                        .join("Library")
                        .join("Application Support")
                        .join("BlinkIM");
                }
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
                if !xdg.is_empty() {
                    return PathBuf::from(xdg).join("blinkim");
                }
            }
            if let Ok(home) = std::env::var("HOME") {
                if !home.is_empty() {
                    return PathBuf::from(home)
                        .join(".local")
                        .join("share")
                        .join("blinkim");
                }
            }
        }
        PathBuf::from("./blinkim-data")
    }
}

impl Default for BlinkConfig {
    fn default() -> Self {
        Self {
            data_dir: Self::default_data_dir().to_string_lossy().to_string(),
            device_name: Self::system_device_name(),
            listen_port: 0,
            auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
            enable_lan_discovery: true,
        }
    }
}

/// Platform-specific capability adapter (KeyStore / Clipboard / Network / FileIO).
pub trait PlatformAdapters: Send + Sync {
    fn load_identity_secret(&self) -> Option<Vec<u8>>;
    fn save_identity_secret(&self, bytes: &[u8]) -> BlinkResult<()>;
    fn read_clipboard_text(&self) -> BlinkResult<String>;
    fn read_clipboard_html(&self) -> Option<String> {
        None
    }
    fn write_clipboard_text(&self, text: &str) -> BlinkResult<()>;
    fn read_clipboard_image_fingerprint(&self) -> Option<[u8; 32]> {
        None
    }
    fn read_clipboard_image_png(&self) -> BlinkResult<Vec<u8>> {
        Err(BlinkError::Clipboard("clipboard image unsupported".into()))
    }
    fn write_clipboard_image_png(&self, _png_bytes: &[u8]) -> BlinkResult<()> {
        Err(BlinkError::Clipboard("clipboard image unsupported".into()))
    }
}

/// Default desktop adapter storing identity secret in `data_dir`.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub struct DesktopAdapters {
    key_path: PathBuf,
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl DesktopAdapters {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        let mut p = data_dir.into();
        p.push("device_identity.key");
        Self { key_path: p }
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl PlatformAdapters for DesktopAdapters {
    fn load_identity_secret(&self) -> Option<Vec<u8>> {
        std::fs::read(&self.key_path).ok()
    }

    fn save_identity_secret(&self, bytes: &[u8]) -> BlinkResult<()> {
        if let Some(parent) = self.key_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| BlinkError::Storage(format!("create key dir failed: {e}")))?;
        }
        std::fs::write(&self.key_path, bytes)
            .map_err(|e| BlinkError::Storage(format!("save key failed: {e}")))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ =
                std::fs::set_permissions(&self.key_path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    fn read_clipboard_text(&self) -> BlinkResult<String> {
        SystemClipboard::read_text()
    }

    fn read_clipboard_html(&self) -> Option<String> {
        SystemClipboard::read_html()
    }

    fn write_clipboard_text(&self, text: &str) -> BlinkResult<()> {
        SystemClipboard::write_text(text)
    }

    fn read_clipboard_image_fingerprint(&self) -> Option<[u8; 32]> {
        SystemClipboard::read_image_fingerprint().ok()
    }

    fn read_clipboard_image_png(&self) -> BlinkResult<Vec<u8>> {
        SystemClipboard::read_image_png()
    }

    fn write_clipboard_image_png(&self, png_bytes: &[u8]) -> BlinkResult<()> {
        SystemClipboard::write_image_png(png_bytes)
    }
}

/// In-memory adapter ideal for unit/integration tests and headless CI.
#[derive(Default)]
pub struct MemoryAdapters {
    secret: Mutex<Option<Vec<u8>>>,
    clipboard: Mutex<String>,
    clipboard_html: Mutex<Option<String>>,
    clipboard_image: Mutex<Option<Vec<u8>>>,
}

impl MemoryAdapters {
    pub fn set_clipboard(&self, text: impl Into<String>) {
        *self.clipboard.lock() = text.into();
        *self.clipboard_html.lock() = None;
        *self.clipboard_image.lock() = None;
    }

    pub fn set_clipboard_rich(&self, html: impl Into<String>, plain: impl Into<String>) {
        *self.clipboard.lock() = plain.into();
        *self.clipboard_html.lock() = Some(html.into());
        *self.clipboard_image.lock() = None;
    }

    pub fn set_clipboard_image(&self, png_bytes: Vec<u8>) {
        *self.clipboard_image.lock() = Some(png_bytes);
        self.clipboard.lock().clear();
    }

    pub fn get_clipboard_image(&self) -> Option<Vec<u8>> {
        self.clipboard_image.lock().clone()
    }
}

impl PlatformAdapters for MemoryAdapters {
    fn load_identity_secret(&self) -> Option<Vec<u8>> {
        self.secret.lock().clone()
    }

    fn save_identity_secret(&self, bytes: &[u8]) -> BlinkResult<()> {
        *self.secret.lock() = Some(bytes.to_vec());
        Ok(())
    }

    fn read_clipboard_text(&self) -> BlinkResult<String> {
        Ok(self.clipboard.lock().clone())
    }

    fn read_clipboard_html(&self) -> Option<String> {
        self.clipboard_html.lock().clone()
    }

    fn write_clipboard_text(&self, text: &str) -> BlinkResult<()> {
        *self.clipboard.lock() = text.to_string();
        Ok(())
    }

    fn read_clipboard_image_png(&self) -> BlinkResult<Vec<u8>> {
        self.clipboard_image
            .lock()
            .clone()
            .ok_or_else(|| BlinkError::Clipboard("no clipboard image".into()))
    }

    fn write_clipboard_image_png(&self, png_bytes: &[u8]) -> BlinkResult<()> {
        *self.clipboard_image.lock() = Some(png_bytes.to_vec());
        Ok(())
    }
}

pub trait BlinkEventListener: Send + Sync {
    fn on_event(&self, event: BlinkEvent);
}
