//! Text, byte-size, transfer speed, HLC date/time, and message grouping formatters.

use crate::icons::BlinkIcon;
use blink_core::{DeviceId, PlatformOs};
use blink_i18n::Locale;

pub(crate) const CLIP_COLLAPSE_LINES: usize = 8;
pub(crate) const CLIP_COLLAPSE_CHARS: usize = 260;

/// Returns `(line_count, char_count)` for a clipboard text snapshot.
pub(crate) fn clip_text_stats(text: &str) -> (usize, usize) {
    let chars = text.chars().count();
    let lines = if text.is_empty() {
        0
    } else {
        text.lines().count().max(1)
    };
    (lines, chars)
}

/// Formats compact metadata such as `12 行 · 382 字` or `7 字`.
pub(crate) fn format_clip_meta(text: &str, lines_unit: &str, chars_unit: &str) -> String {
    let (lines, chars) = clip_text_stats(text);
    if lines > 1 {
        format!("{lines} {lines_unit} · {chars} {chars_unit}")
    } else {
        format!("{chars} {chars_unit}")
    }
}

pub(crate) fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub(crate) fn format_speed(bytes_per_sec: f64) -> String {
    if bytes_per_sec >= 1024.0 * 1024.0 {
        format!("{:.2} MB/s", bytes_per_sec / (1024.0 * 1024.0))
    } else if bytes_per_sec >= 1024.0 {
        format!("{:.1} KB/s", bytes_per_sec / 1024.0)
    } else {
        format!("{:.0} B/s", bytes_per_sec.max(0.0))
    }
}

pub(crate) fn format_eta(remaining_secs: u64) -> String {
    if remaining_secs >= 3600 {
        let h = remaining_secs / 3600;
        let m = (remaining_secs % 3600) / 60;
        format!("{h}h {m}m")
    } else if remaining_secs >= 60 {
        let m = remaining_secs / 60;
        let s = remaining_secs % 60;
        format!("{m}m {s:02}s")
    } else {
        format!("{}s", remaining_secs.max(1))
    }
}

pub(crate) fn file_type_icon_kind(file_name: &str) -> &'static str {
    let ext = std::path::Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "7z" | "rar" | "dmg" | "iso" => "archive",
        "rs" | "js" | "mjs" | "ts" | "tsx" | "jsx" | "py" | "go" | "java" | "kt" | "swift"
        | "c" | "cc" | "cpp" | "h" | "hpp" | "json" | "toml" | "yaml" | "yml" | "xml"
        | "html" | "css" | "sql" | "sh" | "zsh" => "code",
        "txt" | "md" | "pdf" | "doc" | "docx" | "csv" | "log" | "rtf" | "ftl" => "text",
        _ => "file",
    }
}

pub(crate) fn file_extension_badge(file_name: &str) -> String {
    let ext = std::path::Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .trim();
    if (1..=4).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) {
        ext.to_ascii_uppercase()
    } else {
        "?".to_string()
    }
}

/// Consecutive messages from the same sender within 5 minutes share one avatar/header group.
pub(crate) const MESSAGE_GROUP_WINDOW_MS: u64 = 5 * 60 * 1000;

pub(super) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m_adj = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * m_adj + 2) / 5 + (d - 1) as u64;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

/// Returns the system's local UTC offset in seconds (east-positive) at `unix_secs`,
/// accounting for DST at that instant, or `0` (UTC) if unavailable.
pub(crate) fn local_utc_offset_secs(unix_secs: i64) -> i64 {
    #[cfg(any(all(unix, target_pointer_width = "64"), windows))]
    {
        #[repr(C)]
        struct CTm {
            tm_sec: i32,
            tm_min: i32,
            tm_hour: i32,
            tm_mday: i32,
            tm_mon: i32,
            tm_year: i32,
            tm_wday: i32,
            tm_yday: i32,
            tm_isdst: i32,
            // Trailing padding for platform-specific fields (e.g. tm_gmtoff, tm_zone on Unix).
            _pad: [usize; 8],
        }

        let mut out = CTm {
            tm_sec: 0,
            tm_min: 0,
            tm_hour: 0,
            tm_mday: 0,
            tm_mon: 0,
            tm_year: 0,
            tm_wday: 0,
            tm_yday: 0,
            tm_isdst: 0,
            _pad: [0; 8],
        };

        #[cfg(all(unix, target_pointer_width = "64"))]
        let ok = {
            unsafe extern "C" {
                fn localtime_r(timep: *const i64, result: *mut CTm) -> *mut CTm;
            }
            // SAFETY: Both pointers are valid and aligned; `CTm` starts with the 9 ISO C `int`
            // fields of `struct tm` and reserves ample trailing padding for Unix extensions.
            unsafe { !localtime_r(&unix_secs, &mut out).is_null() }
        };

        #[cfg(windows)]
        let ok = {
            unsafe extern "C" {
                fn _localtime64_s(result: *mut CTm, timep: *const i64) -> i32;
            }
            // SAFETY: Both pointers are valid and aligned; `_localtime64_s` writes ISO C `tm`.
            unsafe { _localtime64_s(&mut out, &unix_secs) == 0 }
        };

        if !ok {
            return 0;
        }
        let year = i64::from(out.tm_year) + 1900;
        let month = i64::from(out.tm_mon) + 1;
        let day = i64::from(out.tm_mday);
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return 0;
        }
        let local_days = days_from_civil(year, month, day);
        let local_secs = local_days
            .saturating_mul(86_400)
            .saturating_add(i64::from(out.tm_hour) * 3_600)
            .saturating_add(i64::from(out.tm_min) * 60)
            .saturating_add(i64::from(out.tm_sec.clamp(0, 59)));
        let offset = local_secs.saturating_sub(unix_secs);
        if (-14 * 3_600..=14 * 3_600).contains(&offset) {
            offset
        } else {
            0
        }
    }
    #[cfg(not(any(all(unix, target_pointer_width = "64"), windows)))]
    {
        let _ = unix_secs;
        0
    }
}

#[inline]
fn wall_ms_to_shifted_secs(wall_ms: u64, offset_secs: i64) -> i64 {
    ((wall_ms / 1000) as i64).saturating_add(offset_secs)
}

pub(crate) fn format_hlc_time_with_offset(wall_ms: u64, offset_secs: i64) -> String {
    if wall_ms == 0 {
        return String::new();
    }
    let secs = wall_ms_to_shifted_secs(wall_ms, offset_secs).rem_euclid(86_400);
    let h = secs / 3_600;
    let m = (secs % 3_600) / 60;
    format!("{h:02}:{m:02}")
}

pub(crate) fn format_hlc_time(wall_ms: u64) -> String {
    if wall_ms == 0 {
        return String::new();
    }
    format_hlc_time_with_offset(wall_ms, local_utc_offset_secs((wall_ms / 1000) as i64))
}

pub(crate) fn hlc_day_key_with_offset(wall_ms: u64, offset_secs: i64) -> Option<i64> {
    (wall_ms > 0).then(|| wall_ms_to_shifted_secs(wall_ms, offset_secs).div_euclid(86_400))
}

pub(crate) fn hlc_day_key(wall_ms: u64) -> Option<i64> {
    if wall_ms == 0 {
        return None;
    }
    hlc_day_key_with_offset(wall_ms, local_utc_offset_secs((wall_ms / 1000) as i64))
}

pub(crate) fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (y + i64::from(m <= 2), m, d)
}

pub(crate) fn current_local_day_and_year() -> (i64, i64) {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let day = hlc_day_key(ms).unwrap_or(0);
    let (year, _, _) = civil_from_days(day);
    (day, year)
}

pub(crate) fn format_hlc_date_with_offset(
    wall_ms: u64,
    offset_secs: i64,
    locale: Locale,
    current_year: i64,
) -> Option<String> {
    let day = hlc_day_key_with_offset(wall_ms, offset_secs)?;
    let (year, month, dom) = civil_from_days(day);
    let text = match locale {
        Locale::ZhCn | Locale::JaJp => {
            if year == current_year {
                format!("{month}月{dom}日")
            } else {
                format!("{year}年{month}月{dom}日")
            }
        }
        Locale::KoKr => {
            if year == current_year {
                format!("{month}월 {dom}일")
            } else {
                format!("{year}년 {month}월 {dom}일")
            }
        }
        Locale::EnUs => {
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            let m_str = MONTHS
                .get((month.saturating_sub(1)) as usize)
                .copied()
                .unwrap_or("");
            if year == current_year {
                format!("{m_str} {dom}")
            } else {
                format!("{m_str} {dom}, {year}")
            }
        }
    };
    Some(text)
}

pub(crate) fn format_hlc_date(wall_ms: u64, locale: Locale, current_year: i64) -> Option<String> {
    if wall_ms == 0 {
        return None;
    }
    format_hlc_date_with_offset(
        wall_ms,
        local_utc_offset_secs((wall_ms / 1000) as i64),
        locale,
        current_year,
    )
}

#[cfg(test)]
pub(crate) fn should_group_messages_with_offset(
    prev_sender: DeviceId,
    prev_wall_ms: u64,
    prev_is_system: bool,
    curr_sender: DeviceId,
    curr_wall_ms: u64,
    curr_is_system: bool,
    offset_secs: i64,
) -> bool {
    if prev_is_system || curr_is_system || prev_sender != curr_sender {
        return false;
    }
    if hlc_day_key_with_offset(prev_wall_ms, offset_secs)
        != hlc_day_key_with_offset(curr_wall_ms, offset_secs)
    {
        return false;
    }
    curr_wall_ms.abs_diff(prev_wall_ms) <= MESSAGE_GROUP_WINDOW_MS
}

pub(crate) fn should_group_messages(
    prev_sender: DeviceId,
    prev_wall_ms: u64,
    prev_is_system: bool,
    curr_sender: DeviceId,
    curr_wall_ms: u64,
    curr_is_system: bool,
) -> bool {
    if prev_is_system || curr_is_system || prev_sender != curr_sender {
        return false;
    }
    if hlc_day_key(prev_wall_ms) != hlc_day_key(curr_wall_ms) {
        return false;
    }
    curr_wall_ms.abs_diff(prev_wall_ms) <= MESSAGE_GROUP_WINDOW_MS
}

/// Returns `(primary_label, optional_code_label)` without repeating the fingerprint when no distinct name exists.
pub(crate) fn format_sender_parts<'a>(
    name: &'a str,
    fingerprint: &'a str,
) -> (&'a str, Option<&'a str>) {
    let trimmed = name.trim();
    let fp = fingerprint.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case(fp) {
        (fp, None)
    } else if fp.is_empty() {
        (trimmed, None)
    } else {
        (trimmed, Some(fp))
    }
}

#[allow(dead_code)]
pub(crate) fn file_type_icon(file_name: &str) -> BlinkIcon {
    let path = std::path::Path::new(file_name);
    if is_image_extension(path) {
        return BlinkIcon::Image;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "zip" | "tar" | "gz" | "tgz" | "7z" | "rar" | "bz2" | "xz" | "dmg" => {
            BlinkIcon::FileArchive
        }
        "rs" | "kt" | "java" | "swift" | "ts" | "tsx" | "js" | "jsx" | "py" | "go" | "c"
        | "cpp" | "h" | "json" | "toml" | "yaml" | "yml" | "xml" | "html" | "css" | "sh" => {
            BlinkIcon::FileCode
        }
        "pdf" | "txt" | "md" | "doc" | "docx" | "rtf" | "csv" | "log" => BlinkIcon::FileText,
        _ => BlinkIcon::File,
    }
}

pub(crate) fn os_icon(os: PlatformOs) -> BlinkIcon {
    match os {
        PlatformOs::MacOs | PlatformOs::Linux => BlinkIcon::Laptop,
        PlatformOs::Windows | PlatformOs::Unknown => BlinkIcon::Monitor,
        PlatformOs::Android | PlatformOs::Ios => BlinkIcon::Smartphone,
    }
}

pub(crate) fn short_initial(title: &str) -> String {
    title
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "B".into())
}

pub(crate) fn is_image_extension(path: &std::path::Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "svg" | "tiff"
    )
}

