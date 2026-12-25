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
    if !notes_en.is_empty() {
        release_notes.insert("en-US".to_string(), notes_en);
    }
    if !notes_zh.is_empty() {
        release_notes.insert("zh-CN".to_string(), notes_zh);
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
        "Wrote {} ({} platforms)",
        manifest_path.display(),
        manifest.platforms.len()
    );

    if let Some(hex_seed) = signing_key_hex.filter(|s| !s.trim().is_empty()) {
        write_signature(&assets_dir, &manifest_bytes, hex_seed.trim())?;
    } else {
        println!("UPDATE_SIGNING_KEY_HEX not set; skipped writing latest.json.sig");
    }
    Ok(())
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
