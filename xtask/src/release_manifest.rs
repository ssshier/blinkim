//! `xtask` helpers for generating Ed25519 release signing keys and producing signed
//! `latest.json` + `latest.json.sig` manifests from release artifacts.

use blink_core::{UpdateManifest, UpdatePlatform, UpdatePlatformAsset};
use blink_crypto::update_sig::{
    generate_update_signing_keypair, sha256_file_hex, sign_update_manifest,
    DEFAULT_UPDATE_KEY_ID,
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

    let mut platforms = BTreeMap::new();
    let entries = fs::read_dir(&assets_dir)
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
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| format!("serialize latest.json failed: {e}"))?;
    let manifest_path = assets_dir.join("latest.json");
    fs::write(&manifest_path, &manifest_bytes)
        .map_err(|e| format!("write {} failed: {e}", manifest_path.display()))?;
    println!(
        "Wrote {} ({} platforms, {} note locales)",
        manifest_path.display(),
        manifest.platforms.len(),
        manifest.release_notes.len()
    );

    if let Some(hex_seed) = signing_key_hex.filter(|s| !s.trim().is_empty()) {
        write_signature(&assets_dir, &manifest_bytes, hex_seed.trim())?;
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
            let text = buf.join("\n").trim().to_string();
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
        let text = raw.trim().to_string();
        if !text.is_empty() {
            out.insert("en-US".to_string(), text);
        }
    }
    out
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

fn write_signature(assets_dir: &Path, manifest_bytes: &[u8], hex_seed: &str) -> Result<(), String> {
    let raw = hex::decode(hex_seed).map_err(|e| format!("invalid UPDATE_SIGNING_KEY_HEX: {e}"))?;
    let seed: [u8; 32] = raw
        .try_into()
        .map_err(|_| "UPDATE_SIGNING_KEY_HEX must decode to 32 bytes".to_string())?;
    let sig_b64 = sign_update_manifest(&seed, manifest_bytes);
    let sig_path = assets_dir.join("latest.json.sig");
    fs::write(&sig_path, format!("{sig_b64}\n"))
        .map_err(|e| format!("write {} failed: {e}", sig_path.display()))?;
    println!("Signed {}", sig_path.display());
    Ok(())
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
mod tests {
    use super::*;
    use blink_crypto::update_sig::verify_update_manifest_signature_with_keys;

    #[test]
    fn parse_localized_notes_supports_bilingual_and_plain_markdown() {
        let bilingual = "\
# Release v0.2.1

## zh-CN
- 修复桌面端图片预览分辨率换行
- 新增 Mist Glass 悬浮胶囊提示

## en-US
- Fix single-line resolution label in image preview
- Add Mist Glass floating pill toasts
";
        let map = parse_localized_notes(bilingual);
        assert_eq!(map.len(), 2);
        assert!(map["zh-CN"].contains("悬浮胶囊"));
        assert!(map["en-US"].contains("floating pill toasts"));

        let plain = "- fix(desktop): keep image preview dimensions on a single line\n";
        let fallback = parse_localized_notes(plain);
        assert_eq!(fallback.len(), 1);
        assert_eq!(
            fallback["en-US"],
            "- fix(desktop): keep image preview dimensions on a single line"
        );
    }

    #[test]
    fn build_release_manifest_enforces_signature_and_embeds_notes_file() {
        let dir = env::temp_dir().join(format!(
            "blinkim_xtask_manifest_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let apk = dir.join("BlinkIM-0.2.1-android-universal.apk");
        fs::write(&apk, b"fake-apk-bytes").unwrap();
        let notes = dir.join("notes.md");
        fs::write(&notes, "## zh-CN\n更新日志\n\n## en-US\nRelease notes\n").unwrap();

        let err = build_release_manifest(&[
            "--version".into(),
            "0.2.1".into(),
            "--assets-dir".into(),
            dir.to_string_lossy().into_owned(),
            "--base-url".into(),
            "https://example.com/releases/download/v0.2.1".into(),
            "--notes-file".into(),
            notes.to_string_lossy().into_owned(),
            "--signing-key-hex".into(),
            "".into(),
            "--require-signature".into(),
        ])
        .unwrap_err();
        assert!(err.contains("UPDATE_SIGNING_KEY_HEX"));

        let (seed, pubk) = generate_update_signing_keypair();
        build_release_manifest(&[
            "--version".into(),
            "0.2.1".into(),
            "--assets-dir".into(),
            dir.to_string_lossy().into_owned(),
            "--base-url".into(),
            "https://example.com/releases/download/v0.2.1".into(),
            "--android-version-code".into(),
            "3".into(),
            "--notes-file".into(),
            notes.to_string_lossy().into_owned(),
            "--signing-key-hex".into(),
            hex::encode(seed),
            "--require-signature".into(),
        ])
        .unwrap();

        let manifest_bytes = fs::read(dir.join("latest.json")).unwrap();
        let sig_b64 = fs::read_to_string(dir.join("latest.json.sig")).unwrap();
        verify_update_manifest_signature_with_keys(
            &[(DEFAULT_UPDATE_KEY_ID, pubk)],
            DEFAULT_UPDATE_KEY_ID,
            &manifest_bytes,
            &sig_b64,
        )
        .unwrap();
        let parsed: UpdateManifest = serde_json::from_slice(&manifest_bytes).unwrap();
        assert_eq!(parsed.release_notes_for("zh-CN"), "更新日志");
        assert_eq!(parsed.release_notes_for("en-US"), "Release notes");
        assert_eq!(
            parsed.platforms["android-universal"].version_code,
            Some(3)
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
