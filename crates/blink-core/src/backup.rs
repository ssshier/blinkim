use crate::device::PlatformOs;
use crate::ids::DeviceId;
use serde::{Deserialize, Serialize};

/// Controls which data categories are included when exporting an application backup.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppBackupScope {
    pub include_identity: bool,
    pub include_blobs: bool,
    pub include_clipboard: bool,
}

impl Default for AppBackupScope {
    fn default() -> Self {
        Self {
            include_identity: true,
            include_blobs: false,
            include_clipboard: true,
        }
    }
}

/// Strategy used when restoring a `.blinkbackup` archive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppRestoreMode {
    /// Replace local `DeviceIdentity` and full SQLite/managed blob state (device migration / reinstall).
    ReplaceIdentity,
    /// Preserve current `DeviceIdentity` and merge TOTP, history, and optional blobs into the active store.
    MergeIntoCurrent,
}

/// High-level summary returned after exporting or inspecting a `.blinkbackup` archive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppBackupSummary {
    pub format_version: u32,
    pub exported_at_ms: u64,
    pub source_device_id: Option<DeviceId>,
    pub source_nickname: Option<String>,
    pub source_os: Option<PlatformOs>,
    pub includes_identity: bool,
    pub includes_blobs: bool,
    pub device_count: u32,
    pub conversation_count: u32,
    pub message_count: u32,
    pub totp_count: u32,
    pub clipboard_count: u32,
    pub blob_count: u32,
    pub blob_total_bytes: u64,
    pub archive_size_bytes: u64,
}

/// Outcome metrics returned after restoring a `.blinkbackup` archive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppRestoreReport {
    pub mode: AppRestoreMode,
    pub identity_replaced: bool,
    pub devices_imported: u32,
    pub conversations_imported: u32,
    pub messages_imported: u32,
    pub totp_imported: u32,
    pub totp_skipped_duplicates: u32,
    pub clipboard_imported: u32,
    pub blobs_restored: u32,
    pub restart_required: bool,
}

/// Format a safe default `.blinkbackup` filename with UTC timestamp (`YYYYMMDD-HHMMSS`)
/// and an optional sanitized device nickname so repeated backups never collide.
pub fn default_backup_filename(device_name: Option<&str>, exported_at_ms: u64) -> String {
    let ts = format_utc_compact(exported_at_ms / 1000);
    let sanitized = device_name
        .map(sanitize_filename_segment)
        .filter(|s| !s.is_empty());
    match sanitized {
        Some(name) => format!("blinkim-backup-{name}-{ts}.blinkbackup"),
        None => format!("blinkim-backup-{ts}.blinkbackup"),
    }
}

fn sanitize_filename_segment(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.trim().chars() {
        if out.chars().count() >= 24 {
            break;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

/// Convert Unix epoch seconds to `YYYYMMDD-HHMMSS` in UTC without external date crates.
fn format_utc_compact(epoch_secs: u64) -> String {
    let secs_of_day = (epoch_secs % 86_400) as u32;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    // Howard Hinnant's civil_from_days algorithm (epoch 1970-01-01).
    let z = (epoch_secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if month <= 2 { 1 } else { 0 };

    format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_backup_filename_formats_utc_and_sanitizes_device_name() {
        // 2026-12-23T10:35:08Z = 1798022108s
        let ms = 1_798_022_108_000u64;
        assert_eq!(
            default_backup_filename(Some("MacBook Pro / 16\""), ms),
            "blinkim-backup-MacBook-Pro-16-20261223-103508.blinkbackup"
        );
        assert_eq!(
            default_backup_filename(Some("   "), ms),
            "blinkim-backup-20261223-103508.blinkbackup"
        );
        assert_eq!(
            default_backup_filename(None, 0),
            "blinkim-backup-19700101-000000.blinkbackup"
        );
    }

    #[test]
    fn backup_scope_defaults_to_core_without_blobs() {
        let scope = AppBackupScope::default();
        assert!(scope.include_identity);
        assert!(!scope.include_blobs);
        assert!(scope.include_clipboard);
    }
}
