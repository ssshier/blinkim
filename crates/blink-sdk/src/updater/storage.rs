//! Disk staging (`<data_dir>/updates/`), atomic `pending.json` persistence,
//! filename sanitization, and Ed25519 + SHA-256 manifest/artifact verification.

use super::http;
use blink_core::{
    is_newer_release, meets_min_version, BlinkError, BlinkResult, PendingUpdateRecord,
    UpdateManifest, UpdatePlatform, UpdateReleaseInfo, MAX_UPDATE_ARTIFACT_BYTES,
};
use blink_crypto::update_sig::verify_update_manifest_signature_with_keys;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

pub(super) const PENDING_FILE_NAME: &str = "pending.json";

pub(super) fn updates_dir(data_dir: &str) -> Option<PathBuf> {
    if data_dir == ":memory:" {
        return None;
    }
    Some(PathBuf::from(data_dir).join("updates"))
}

pub(super) fn pending_json_path(data_dir: &str) -> Option<PathBuf> {
    updates_dir(data_dir).map(|d| d.join(PENDING_FILE_NAME))
}

pub(super) fn read_pending_from_disk(data_dir: &str) -> Option<PendingUpdateRecord> {
    let path = pending_json_path(data_dir)?;
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub(super) fn write_pending_atomic(
    data_dir: &str,
    record: &PendingUpdateRecord,
) -> BlinkResult<()> {
    let Some(dir) = updates_dir(data_dir) else {
        return Err(BlinkError::InvalidArgument(
            "updates unavailable in memory mode".into(),
        ));
    };
    fs::create_dir_all(&dir).map_err(|e| BlinkError::Storage(e.to_string()))?;
    let tmp_path = dir.join("pending.json.tmp");
    let final_path = dir.join(PENDING_FILE_NAME);
    let bytes = serde_json::to_vec_pretty(record)
        .map_err(|e| BlinkError::Internal(format!("serialize pending.json failed: {e}")))?;
    let mut f = File::create(&tmp_path).map_err(|e| BlinkError::Storage(e.to_string()))?;
    f.write_all(&bytes)
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
    f.sync_all()
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
    drop(f);
    fs::rename(&tmp_path, &final_path).map_err(|e| BlinkError::Storage(e.to_string()))?;
    Ok(())
}

pub(super) fn remove_pending_and_artifact(data_dir: &str, record: Option<&PendingUpdateRecord>) {
    if let Some(rec) = record {
        let _ = fs::remove_file(&rec.artifact_path);
    }
    if let Some(path) = pending_json_path(data_dir) {
        let _ = fs::remove_file(path);
    }
}

pub(super) fn cleanup_unreferenced_files(data_dir: &str, keep_artifact: Option<&Path>) {
    let Some(dir) = updates_dir(data_dir) else {
        return;
    };
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name == PENDING_FILE_NAME {
            continue;
        }
        if keep_artifact.is_some_and(|k| k == path) {
            continue;
        }
        if path.is_dir() {
            let _ = fs::remove_dir_all(&path);
        } else {
            let _ = fs::remove_file(&path);
        }
    }
}

pub(super) fn sanitize_artifact_filename(
    version: &str,
    url: &str,
    platform: UpdatePlatform,
) -> String {
    let raw_name = url
        .split('?')
        .next()
        .unwrap_or(url)
        .rsplit('/')
        .next()
        .unwrap_or("");
    let cleaned: String = raw_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let fallback = match platform {
        UpdatePlatform::WindowsX64 => format!("BlinkIM-{version}-windows-x86_64-setup.exe"),
        UpdatePlatform::MacosArm64 => format!("BlinkIM-{version}-macos-arm64.zip"),
        UpdatePlatform::LinuxX64 => format!("BlinkIM-{version}-linux-x86_64.tar.gz"),
        UpdatePlatform::AndroidUniversal => format!("BlinkIM-{version}-android-universal.apk"),
    };
    if cleaned.is_empty() || cleaned.starts_with('.') || cleaned.contains("..") {
        fallback
    } else {
        format!("{version}-{cleaned}")
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn verify_and_extract_release(
    manifest_bytes: &[u8],
    sig_text: &str,
    trusted_keys: &[(String, [u8; 32])],
    platform: UpdatePlatform,
    locale: &str,
    current_version: &str,
    current_version_code: Option<u32>,
    allow_insecure_http: bool,
) -> BlinkResult<Option<UpdateReleaseInfo>> {
    let manifest: UpdateManifest = serde_json::from_slice(manifest_bytes)
        .map_err(|e| BlinkError::InvalidArgument(format!("invalid latest.json: {e}")))?;
    if manifest.schema_version != 1 {
        return Err(BlinkError::InvalidArgument(format!(
            "unsupported update schema_version: {}",
            manifest.schema_version
        )));
    }
    let key_refs: Vec<(&str, [u8; 32])> = trusted_keys
        .iter()
        .map(|(id, pk)| (id.as_str(), *pk))
        .collect();
    verify_update_manifest_signature_with_keys(
        &key_refs,
        &manifest.key_id,
        manifest_bytes,
        sig_text,
    )?;

    let Some(asset) = manifest.platforms.get(platform.as_key()) else {
        return Ok(None);
    };
    if !meets_min_version(current_version, asset.min_version.as_deref()) {
        return Ok(None);
    }
    if !is_newer_release(
        current_version,
        current_version_code,
        &manifest.version,
        asset.version_code,
    ) {
        return Ok(None);
    }
    http::validate_update_url(&asset.url, allow_insecure_http)?;
    if asset.size_bytes == 0 || asset.size_bytes > MAX_UPDATE_ARTIFACT_BYTES {
        return Err(BlinkError::InvalidArgument(
            "manifest asset size out of bounds".into(),
        ));
    }
    if asset.sha256.len() != 64 || !asset.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(BlinkError::Crypto("invalid manifest sha256 format".into()));
    }
    Ok(Some(UpdateReleaseInfo {
        version: manifest.version.clone(),
        published_at: manifest.published_at.clone(),
        release_notes: manifest.release_notes_for(locale),
        download_url: asset.url.clone(),
        sha256_hex: asset.sha256.to_ascii_lowercase(),
        size_bytes: asset.size_bytes,
        version_code: asset.version_code,
    }))
}
