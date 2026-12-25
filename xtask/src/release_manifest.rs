//! `xtask` helpers for generating Ed25519 release signing keys and producing signed
//! `latest.json` + `latest.json.sig` manifests from release artifacts.

use blink_core::{UpdateManifest, UpdatePlatform, UpdatePlatformAsset};
use blink_crypto::update_sig::{
    generate_update_signing_keypair, sha256_file_hex, sign_update_manifest,
    verify_update_manifest_signature, DEFAULT_UPDATE_KEY_ID,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub fn gen_update_key() -> Result<(), String> {
    let (seed, pubk) = generate_update_signing_keypair();
    println!("UPDATE_SIGNING_KEY_HEX (store strictly in CI Secrets, never commit):");
    println!("  {}", hex::encode(seed));
    println!();
    println!("Public key bytes for crates/blink-crypto/src/update_sig.rs:");
    let formatted: Vec<String> = pubk.iter().map(|b| format!("0x{b:02x}")).collect();
    println!("  [{}]", formatted.join(", "));
    Ok(())
}

pub fn build_release_manifest(args: &[String]) -> Result<(), String> {
    let mut version = String::new();
    let mut assets_dir = PathBuf::from("release-assets");
    let mut base_url = String::new();
    let mut key_id = DEFAULT_UPDATE_KEY_ID.to_string();
    let mut android_version_code: Option<u32> = None;
    let mut min_version: Option<String> = None;
    let mut published_at = String::new();
    let mut signing_key_hex = env::var("UPDATE_SIGNING_KEY_HEX").ok();
    let mut require_signature = false;
    let mut notes_file: Option<PathBuf> = None;
    let mut notes_en = String::new();
    let mut notes_zh = String::new();

    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let next = || {
            args.get(i + 1)
                .cloned()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag {
            "--version" => {
                version = next()?;
                i += 2;
            }
            "--assets-dir" => {
                assets_dir = PathBuf::from(next()?);
                i += 2;
            }
            "--base-url" => {
                base_url = next()?;
                i += 2;
            }
            "--key-id" => {
                key_id = next()?;
                i += 2;
            }
            "--android-version-code" => {
                let raw = next()?;
                android_version_code = Some(
                    raw.parse::<u32>()
                        .map_err(|_| format!("invalid --android-version-code: {raw}"))?,
                );
                i += 2;
            }
            "--min-version" => {
                min_version = Some(next()?);
                i += 2;
            }
            "--published-at" => {
                published_at = next()?;
                i += 2;
            }
            "--signing-key-hex" => {
                signing_key_hex = Some(next()?);
                i += 2;
            }
            "--require-signature" => {
                require_signature = true;
                i += 1;
            }
            "--notes-file" => {
                notes_file = Some(PathBuf::from(next()?));
                i += 2;
            }
            "--notes-en" => {
                notes_en = next()?;
                i += 2;
            }
            "--notes-zh" => {
                notes_zh = next()?;
                i += 2;
            }
            other => return Err(format!("unknown flag: {other}")),
        }
    }

    let version = version.trim().trim_start_matches('v').to_string();
    if version.is_empty() || base_url.trim().is_empty() {
        return Err(
            "usage: xtask build-release-manifest --version <ver> --assets-dir <dir> --base-url <https-prefix>".into(),
        );
    }
    let base_url = base_url.trim_end_matches('/');
    let platforms = scan_platform_assets(&assets_dir, base_url, android_version_code, min_version)?;

    let mut release_notes = BTreeMap::new();
    if let Some(path) = notes_file {
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("failed to read notes file {}: {e}", path.display()))?;
        release_notes.extend(parse_localized_notes(&raw));
    }
    if !notes_en.trim().is_empty() {
        release_notes.insert("en-US".to_string(), notes_en.trim().to_string());
    }
    if !notes_zh.trim().is_empty() {
        release_notes.insert("zh-CN".to_string(), notes_zh.trim().to_string());
    }

    let manifest = UpdateManifest {
        schema_version: 1,
        key_id,
        version,
        published_at,
        release_notes,
        platforms,
    };
    finalize_manifest_and_sig(
        &assets_dir,
        &manifest,
        signing_key_hex,
        require_signature,
        false,
    )
}

/// Merge newly built platform assets (e.g. local `macos-arm64`) into an existing `latest.json`
/// and re-sign `latest.json.sig` without re-downloading other platforms' installers.
pub fn merge_release_manifest(args: &[String]) -> Result<(), String> {
    let mut manifest_in = PathBuf::new();
    let mut assets_dir = PathBuf::new();
    let mut out_dir: Option<PathBuf> = None;
    let mut base_url = String::new();
    let mut signing_key_hex = env::var("UPDATE_SIGNING_KEY_HEX").ok();
    let mut require_signature = false;
    let mut verify_builtin = false;

    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let next = || {
            args.get(i + 1)
                .cloned()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag {
            "--manifest" => {
                manifest_in = PathBuf::from(next()?);
                i += 2;
            }
            "--assets-dir" => {
                assets_dir = PathBuf::from(next()?);
                i += 2;
            }
            "--out-dir" => {
                out_dir = Some(PathBuf::from(next()?));
                i += 2;
            }
            "--base-url" => {
                base_url = next()?;
                i += 2;
            }
            "--signing-key-hex" => {
                signing_key_hex = Some(next()?);
                i += 2;
            }
            "--require-signature" => {
                require_signature = true;
                i += 1;
            }
            "--verify-builtin-key" => {
                verify_builtin = true;
                i += 1;
            }
            other => return Err(format!("unknown flag: {other}")),
        }
    }

    if manifest_in.as_os_str().is_empty()
        || assets_dir.as_os_str().is_empty()
        || base_url.trim().is_empty()
    {
        return Err(
            "usage: xtask merge-release-manifest --manifest <latest.json> --assets-dir <dir> --base-url <https-prefix>".into(),
        );
    }

    let raw = fs::read(&manifest_in)
        .map_err(|e| format!("failed to read {}: {e}", manifest_in.display()))?;
    let mut manifest: UpdateManifest = serde_json::from_slice(&raw)
        .map_err(|e| format!("invalid {}: {e}", manifest_in.display()))?;
    let added = scan_platform_assets(&assets_dir, base_url.trim_end_matches('/'), None, None)?;
    if added.is_empty() {
        return Err(format!(
            "no recognized release artifacts found in {}",
            assets_dir.display()
        ));
    }
    for (k, v) in added {
        manifest.platforms.insert(k, v);
    }
    let target_dir = out_dir.unwrap_or(assets_dir);
    finalize_manifest_and_sig(
        &target_dir,
        &manifest,
        signing_key_hex,
        require_signature,
        verify_builtin,
    )
}

fn scan_platform_assets(
    assets_dir: &Path,
    base_url: &str,
    android_version_code: Option<u32>,
    min_version: Option<String>,
) -> Result<BTreeMap<String, UpdatePlatformAsset>, String> {
    let mut platforms = BTreeMap::new();
    let entries = fs::read_dir(assets_dir)
        .map_err(|e| format!("failed to read {}: {e}", assets_dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(platform) = classify_artifact(name) else {
            continue;
        };
        let (sha256, size_bytes) =
            sha256_file_hex(&path).map_err(|e| format!("hashing {}: {e}", path.display()))?;
        let vc = if platform == UpdatePlatform::AndroidUniversal {
            android_version_code
        } else {
            None
        };
        platforms.insert(
            platform.as_key().to_string(),
            UpdatePlatformAsset {
                url: format!("{base_url}/{name}"),
                sha256,
                size_bytes,
                version_code: vc,
                min_version: min_version.clone(),
            },
        );
    }
    Ok(platforms)
}

fn finalize_manifest_and_sig(
    out_dir: &Path,
    manifest: &UpdateManifest,
    signing_key_hex: Option<String>,
    require_signature: bool,
    verify_builtin: bool,
) -> Result<(), String> {
    let manifest_bytes = serde_json::to_vec_pretty(manifest)
        .map_err(|e| format!("serialize latest.json failed: {e}"))?;
    let manifest_path = out_dir.join("latest.json");
    fs::write(&manifest_path, &manifest_bytes)
        .map_err(|e| format!("write {} failed: {e}", manifest_path.display()))?;
    println!(
        "Wrote {} ({} platforms, {} note locales)",
        manifest_path.display(),
        manifest.platforms.len(),
        manifest.release_notes.len()
    );

    if let Some(hex_seed) = signing_key_hex.filter(|s| !s.trim().is_empty()) {
        let sig_b64 = write_signature(out_dir, &manifest_bytes, hex_seed.trim())?;
        if verify_builtin {
            verify_update_manifest_signature(&manifest.key_id, &manifest_bytes, &sig_b64)
                .map_err(|e| format!("built-in pubkey verification failed: {e}"))?;
            println!("Verified latest.json.sig against built-in trusted pubkey");
        }
    } else if require_signature {
        return Err(
            "UPDATE_SIGNING_KEY_HEX is required (--require-signature) to generate latest.json.sig"
                .into(),
        );
    } else {
        println!("UPDATE_SIGNING_KEY_HEX not set; skipped writing latest.json.sig");
    }
    Ok(())
}

/// Parses optional locale headings (`## zh-CN`, `## en-US`, `## ja-JP`, `## ko-KR`) from a
/// Markdown release-notes document; falls back to storing plain text under `en-US`.
fn parse_localized_notes(raw: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut current_locale: Option<&'static str> = None;
    let mut buf: Vec<&str> = Vec::new();
    let mut saw_locale_heading = false;

    let flush = |out: &mut BTreeMap<String, String>, loc: Option<&'static str>, buf: &mut Vec<&str>| {
        if let Some(code) = loc {
            let text = sanitize_concise_notes(buf);
            if !text.is_empty() {
                out.insert(code.to_string(), text);
            }
        }
        buf.clear();
    };

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(heading) = trimmed.strip_prefix("## ") {
            if let Some(loc) = normalize_notes_locale(heading.trim()) {
                flush(&mut out, current_locale, &mut buf);
                current_locale = Some(loc);
                saw_locale_heading = true;
                continue;
            }
        }
        if current_locale.is_some() {
            buf.push(line);
        }
    }
    flush(&mut out, current_locale, &mut buf);

    if !saw_locale_heading {
        let lines: Vec<&str> = raw.lines().collect();
        let text = sanitize_concise_notes(&lines);
        if !text.is_empty() {
            out.insert("en-US".to_string(), text);
        }
    }
    out
}

/// Keeps in-app release notes clean and concise by stripping raw Markdown heading lines (`#`, `###`)
/// so update dialogs never display unrendered heading tokens.
fn sanitize_concise_notes(lines: &[&str]) -> String {
    let mut cleaned = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        cleaned.push(trimmed);
    }
    cleaned.join("\n")
}

fn normalize_notes_locale(heading: &str) -> Option<&'static str> {
    match heading.to_ascii_lowercase().as_str() {
        "zh" | "zh-cn" | "zh_cn" | "中文" => Some("zh-CN"),
        "en" | "en-us" | "en_us" | "english" => Some("en-US"),
        "ja" | "ja-jp" | "ja_jp" | "日本語" => Some("ja-JP"),
        "ko" | "ko-kr" | "ko_kr" | "한국어" => Some("ko-KR"),
        _ => None,
    }
}

fn write_signature(assets_dir: &Path, manifest_bytes: &[u8], hex_seed: &str) -> Result<String, String> {
    let raw = hex::decode(hex_seed).map_err(|e| format!("invalid UPDATE_SIGNING_KEY_HEX: {e}"))?;
    let seed: [u8; 32] = raw
        .try_into()
        .map_err(|_| "UPDATE_SIGNING_KEY_HEX must decode to 32 bytes".to_string())?;
    let sig_b64 = sign_update_manifest(&seed, manifest_bytes);
    let sig_path = assets_dir.join("latest.json.sig");
    fs::write(&sig_path, format!("{sig_b64}\n"))
        .map_err(|e| format!("write {} failed: {e}", sig_path.display()))?;
    println!("Signed {}", sig_path.display());
    Ok(sig_b64)
}

fn classify_artifact(name: &str) -> Option<UpdatePlatform> {
    if name.ends_with("-windows-x86_64-setup.exe") {
        Some(UpdatePlatform::WindowsX64)
    } else if name.ends_with("-macos-arm64.zip") {
        Some(UpdatePlatform::MacosArm64)
    } else if name.ends_with("-linux-x86_64.tar.gz") {
        Some(UpdatePlatform::LinuxX64)
    } else if name.ends_with("-android-universal.apk") {
        // Unsigned `-android-universal-unsigned.apk` is intentionally excluded from auto-update.
        Some(UpdatePlatform::AndroidUniversal)
    } else {
        None
    }
}

#[cfg(test)]
#[path = "release_manifest_tests.rs"]
mod tests;
