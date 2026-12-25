//! Cross-platform application auto-update domain types, SemVer comparison,
//! signed release manifest schema, and persisted `pending.json` records.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// Default GitHub Releases endpoint serving `latest.json` (paired with `latest.json.sig`).
pub const DEFAULT_UPDATE_MANIFEST_URL: &str =
    "https://github.com/ssshier/blinkim/releases/latest/download/latest.json";

/// Maximum accepted size of `latest.json` (512 KiB).
pub const MAX_UPDATE_MANIFEST_BYTES: u64 = 512 * 1024;

/// Maximum accepted size of a downloaded update package (256 MiB).
pub const MAX_UPDATE_ARTIFACT_BYTES: u64 = 256 * 1024 * 1024;

/// Circuit-breaker cap: skip a pending update after this many install handoff attempts.
pub const MAX_UPDATE_INSTALL_ATTEMPTS: u32 = 2;

/// Supported auto-update target platforms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UpdatePlatform {
    #[serde(rename = "windows-x86_64")]
    WindowsX64,
    #[serde(rename = "macos-arm64")]
    MacosArm64,
    #[serde(rename = "linux-x86_64")]
    LinuxX64,
    #[serde(rename = "android-universal")]
    AndroidUniversal,
}

impl UpdatePlatform {
    pub fn as_key(self) -> &'static str {
        match self {
            Self::WindowsX64 => "windows-x86_64",
            Self::MacosArm64 => "macos-arm64",
            Self::LinuxX64 => "linux-x86_64",
            Self::AndroidUniversal => "android-universal",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "windows-x86_64" => Some(Self::WindowsX64),
            "macos-arm64" => Some(Self::MacosArm64),
            "linux-x86_64" => Some(Self::LinuxX64),
            "android-universal" => Some(Self::AndroidUniversal),
            _ => None,
        }
    }

    /// Detect the compile-time host target platform (returns `None` on iOS or unsupported arches).
    pub fn current_host() -> Option<Self> {
        #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
        {
            Some(Self::WindowsX64)
        }
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            Some(Self::MacosArm64)
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            Some(Self::LinuxX64)
        }
        #[cfg(target_os = "android")]
        {
            Some(Self::AndroidUniversal)
        }
        #[cfg(not(any(
            all(target_os = "windows", target_arch = "x86_64"),
            all(target_os = "macos", target_arch = "aarch64"),
            all(target_os = "linux", target_arch = "x86_64"),
            target_os = "android",
        )))]
        {
            None
        }
    }
}

/// Platform-specific installer entry inside `latest.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatePlatformAsset {
    pub url: String,
    pub sha256: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub version_code: Option<u32>,
    #[serde(default)]
    pub min_version: Option<String>,
}

/// Signed `latest.json` manifest published with each release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub schema_version: u32,
    pub key_id: String,
    pub version: String,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub release_notes: BTreeMap<String, String>,
    #[serde(default)]
    pub platforms: BTreeMap<String, UpdatePlatformAsset>,
}

impl UpdateManifest {
    /// Select localized release notes with fallback: exact locale -> language prefix -> en-US -> first entry.
    pub fn release_notes_for(&self, locale: &str) -> String {
        if let Some(note) = self.release_notes.get(locale) {
            return note.clone();
        }
        if let Some(prefix) = locale.split('-').next() {
            if let Some((_, note)) = self
                .release_notes
                .iter()
                .find(|(k, _)| k.starts_with(prefix))
            {
                return note.clone();
            }
        }
        self.release_notes
            .get("en-US")
            .or_else(|| self.release_notes.values().next())
            .cloned()
            .unwrap_or_default()
    }
}

/// Resolved update metadata for the current platform.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateReleaseInfo {
    pub version: String,
    pub published_at: String,
    pub release_notes: String,
    pub download_url: String,
    pub sha256_hex: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub version_code: Option<u32>,
}

/// Persisted `<data_dir>/updates/pending.json` record for a verified downloaded installer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingUpdateRecord {
    pub version: String,
    #[serde(default)]
    pub version_code: Option<u32>,
    pub platform: UpdatePlatform,
    pub artifact_path: String,
    pub sha256_hex: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub attempts: u32,
    #[serde(default)]
    pub created_at_ms: u64,
    #[serde(default)]
    pub last_error: Option<String>,
}

/// Unified updater state machine shared by Desktop and Android.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking {
        manual: bool,
    },
    Available {
        info: UpdateReleaseInfo,
    },
    Downloading {
        info: UpdateReleaseInfo,
        downloaded_bytes: u64,
        total_bytes: u64,
    },
    ReadyToInstall {
        info: UpdateReleaseInfo,
        pending: PendingUpdateRecord,
    },
    Failed {
        manual: bool,
        message: String,
    },
}

/// Parsed SemVer 2.0.0 version (major.minor.patch with optional pre-release).
#[derive(Clone, Debug, PartialEq, Eq)]
struct ParsedSemVer<'a> {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Option<&'a str>,
}

fn parse_semver(raw: &str) -> Option<ParsedSemVer<'_>> {
    let trimmed = raw.trim().strip_prefix('v').unwrap_or(raw.trim());
    let without_build = trimmed.split('+').next()?;
    let (core, pre) = match without_build.split_once('-') {
        Some((c, p)) if !p.is_empty() => (c, Some(p)),
        Some(_) => return None,
        None => (without_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(ParsedSemVer {
        major,
        minor,
        patch,
        pre,
    })
}

fn cmp_prerelease(a: &str, b: &str) -> Ordering {
    let mut ia = a.split('.');
    let mut ib = b.split('.');
    loop {
        match (ia.next(), ib.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(sa), Some(sb)) => {
                let ord = match (sa.parse::<u64>(), sb.parse::<u64>()) {
                    (Ok(na), Ok(nb)) => na.cmp(&nb),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => sa.cmp(sb),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

/// Compare two SemVer strings (`v0.2.0`, `0.3.0-rc.1`, etc.).
pub fn compare_semver(a: &str, b: &str) -> Option<Ordering> {
    let pa = parse_semver(a)?;
    let pb = parse_semver(b)?;
    let core_ord = (pa.major, pa.minor, pa.patch).cmp(&(pb.major, pb.minor, pb.patch));
    if core_ord != Ordering::Equal {
        return Some(core_ord);
    }
    Some(match (pa.pre, pb.pre) {
        (None, None) => Ordering::Equal,
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (Some(xa), Some(xb)) => cmp_prerelease(xa, xb),
    })
}

/// Returns true iff `candidate` is strictly newer than `current` (checking SemVer and,
/// when both sides supply Android `version_code`, also requiring `candidate_code > current_code`).
pub fn is_newer_release(
    current_version: &str,
    current_version_code: Option<u32>,
    candidate_version: &str,
    candidate_version_code: Option<u32>,
) -> bool {
    let Some(ver_ord) = compare_semver(candidate_version, current_version) else {
        return false;
    };
    if ver_ord != Ordering::Greater {
        return false;
    }
    if let (Some(cur_code), Some(cand_code)) = (current_version_code, candidate_version_code) {
        if cand_code <= cur_code {
            return false;
        }
    }
    true
}

/// Returns true if `current_version` satisfies an optional `min_version` floor.
pub fn meets_min_version(current_version: &str, min_version: Option<&str>) -> bool {
    let Some(min_v) = min_version.filter(|s| !s.trim().is_empty()) else {
        return true;
    };
    matches!(
        compare_semver(current_version, min_v),
        Some(Ordering::Greater | Ordering::Equal)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_ordering_handles_prefix_and_prerelease() {
        assert_eq!(compare_semver("0.2.0", "v0.2.0"), Some(Ordering::Equal));
        assert_eq!(compare_semver("0.3.0", "0.2.9"), Some(Ordering::Greater));
        assert_eq!(compare_semver("0.3.0-rc.1", "0.3.0"), Some(Ordering::Less));
        assert_eq!(
            compare_semver("0.3.0-rc.2", "0.3.0-rc.1"),
            Some(Ordering::Greater)
        );
        assert_eq!(compare_semver("bad", "0.2.0"), None);
    }

    #[test]
    fn is_newer_release_enforces_semver_and_android_version_code() {
        assert!(is_newer_release("0.2.0", Some(2), "0.3.0", Some(3)));
        assert!(!is_newer_release("0.2.0", Some(2), "0.3.0", Some(2)));
        assert!(!is_newer_release("0.2.0", Some(2), "0.2.0", Some(3)));
        assert!(!is_newer_release("0.3.0", None, "0.2.9", None));
        assert!(is_newer_release("0.3.0-rc.1", None, "0.3.0", None));
        assert!(meets_min_version("0.2.0", Some("0.2.0")));
        assert!(!meets_min_version("0.1.9", Some("0.2.0")));
    }
}
