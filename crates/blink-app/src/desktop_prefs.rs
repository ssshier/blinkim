//! Persistent desktop UI preferences and per-conversation drafts stored under `<data_dir>/desktop_prefs.json`.

use crate::theme::{DshAccent, FontScale};
use blink_core::ConversationId;
use blink_i18n::Locale;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const PREFS_FILE_NAME: &str = "desktop_prefs.json";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct WebDavSharePref {
    pub alias: String,
    pub path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub(crate) struct WebDavPrefs {
    pub enabled: bool,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub allow_write: bool,
    pub shares: Vec<WebDavSharePref>,
}

impl Default for WebDavPrefs {
    fn default() -> Self {
        Self {
            enabled: false,
            port: 18080,
            username: "blink".to_string(),
            password: String::new(),
            allow_write: false,
            shares: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub(crate) struct DesktopPrefs {
    pub dark_mode: bool,
    pub accent: String,
    pub font_scale: String,
    pub locale: String,
    pub auto_sync_clip: bool,
    pub notifications_enabled: bool,
    pub close_to_background: bool,
    pub launch_at_login: bool,
    pub auto_check_updates: bool,
    pub dismissed_update_version: Option<String>,
    pub drafts: HashMap<String, String>,
    pub webdav: WebDavPrefs,
    pub last_backup_dir: Option<String>,
}

impl Default for DesktopPrefs {
    fn default() -> Self {
        Self {
            dark_mode: false,
            accent: DshAccent::Mist.id().to_string(),
            font_scale: FontScale::Standard.id().to_string(),
            locale: Locale::ZhCn.tag().to_string(),
            auto_sync_clip: false,
            notifications_enabled: true,
            close_to_background: true,
            launch_at_login: false,
            auto_check_updates: true,
            dismissed_update_version: None,
            drafts: HashMap::new(),
            webdav: WebDavPrefs::default(),
            last_backup_dir: None,
        }
    }
}

pub(crate) fn prefs_path(data_dir: &str) -> Option<PathBuf> {
    if data_dir.is_empty() || data_dir == ":memory:" {
        return None;
    }
    Some(Path::new(data_dir).join(PREFS_FILE_NAME))
}

impl DesktopPrefs {
    pub(crate) fn load(path: Option<&Path>) -> Self {
        let Some(path) = path else {
            return Self::default();
        };
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let mut parsed: Self = serde_json::from_str(&raw).unwrap_or_default();
        parsed.drafts.retain(|_, v| !v.trim().is_empty());
        parsed
    }

    pub(crate) fn save(&self, path: Option<&Path>) {
        let Some(path) = path else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let Ok(bytes) = serde_json::to_vec_pretty(self) else {
            return;
        };
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, path).or_else(|_| {
                let _ = std::fs::remove_file(path);
                std::fs::rename(&tmp, path)
            });
        }
    }

    pub(crate) fn parsed_accent(&self) -> DshAccent {
        DshAccent::from_id(&self.accent).unwrap_or(DshAccent::Mist)
    }

    pub(crate) fn parsed_font_scale(&self) -> FontScale {
        FontScale::from_id(&self.font_scale).unwrap_or(FontScale::Standard)
    }

    pub(crate) fn parsed_locale(&self) -> Locale {
        Locale::from_tag(&self.locale).unwrap_or(Locale::ZhCn)
    }

    pub(crate) fn parsed_drafts(&self) -> HashMap<ConversationId, String> {
        self.drafts
            .iter()
            .filter_map(|(hex_id, text)| {
                let normalized = normalize_draft(text)?;
                let raw = decode_hex(hex_id)?;
                let cid = ConversationId::from_slice(&raw).ok()?;
                Some((cid, normalized))
            })
            .collect()
    }

    pub(crate) fn encode_drafts(drafts: &HashMap<ConversationId, String>) -> HashMap<String, String> {
        drafts
            .iter()
            .filter_map(|(cid, text)| Some((cid.to_hex(), normalize_draft(text)?)))
            .collect()
    }
}

pub(crate) fn normalize_draft(text: &str) -> Option<String> {
    if text.trim().is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

fn decode_hex(s: &str) -> Option<Vec<u8>> {
    let bytes = s.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_prefs_and_drafts() {
        let dir = std::env::temp_dir().join(format!(
            "blinkim-prefs-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join(PREFS_FILE_NAME);
        let cid = ConversationId::new_group();
        let mut drafts = HashMap::new();
        drafts.insert(cid, "unsent hello".to_string());
        drafts.insert(ConversationId::new_group(), "   ".to_string());

        let prefs = DesktopPrefs {
            dark_mode: true,
            accent: DshAccent::Turquoise.id().to_string(),
            font_scale: FontScale::Comfortable.id().to_string(),
            locale: Locale::EnUs.tag().to_string(),
            auto_sync_clip: true,
            notifications_enabled: false,
            close_to_background: true,
            launch_at_login: true,
            auto_check_updates: true,
            dismissed_update_version: Some("0.2.1".to_string()),
            drafts: DesktopPrefs::encode_drafts(&drafts),
            webdav: WebDavPrefs {
                enabled: true,
                port: 18081,
                username: "alice".to_string(),
                password: "secret-password".to_string(),
                allow_write: true,
                shares: vec![WebDavSharePref {
                    alias: "Movies".to_string(),
                    path: "/tmp/movies".to_string(),
                }],
            },
            last_backup_dir: Some("/tmp/backups".to_string()),
        };
        prefs.save(Some(&path));
        let loaded = DesktopPrefs::load(Some(&path));
        assert_eq!(loaded, prefs);
        assert_eq!(loaded.parsed_accent(), DshAccent::Turquoise);
        assert_eq!(loaded.parsed_font_scale(), FontScale::Comfortable);
        assert_eq!(loaded.parsed_locale(), Locale::EnUs);
        let parsed = loaded.parsed_drafts();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed.get(&cid).map(String::as_str), Some("unsent hello"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_prefs_json_defaults_webdav_to_disabled_readonly() {
        let legacy = r#"{"dark_mode":true,"locale":"en-US"}"#;
        let parsed: DesktopPrefs = serde_json::from_str(legacy).unwrap();
        assert!(!parsed.webdav.enabled);
        assert!(!parsed.webdav.allow_write);
        assert_eq!(parsed.webdav.port, 18080);
        assert_eq!(parsed.webdav.username, "blink");
        assert!(parsed.webdav.shares.is_empty());
    }

    #[test]
    fn memory_dir_skips_prefs_path() {
        assert!(prefs_path(":memory:").is_none());
        assert!(prefs_path("").is_none());
        assert!(prefs_path("/tmp/blink").is_some());
    }
}
