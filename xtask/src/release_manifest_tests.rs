use super::*;
use blink_crypto::update_sig::verify_update_manifest_signature_with_keys;

#[test]
fn parse_localized_notes_supports_bilingual_and_plain_markdown() {
    let bilingual = "\
# Release v0.2.1

## zh-CN
### Features
- 新增自动更新

## en-US
### Features
- Add auto-update
";
    let map = parse_localized_notes(bilingual);
    assert_eq!(map.len(), 2);
    assert!(map["zh-CN"].contains("### Features"));
    assert!(map["zh-CN"].contains("新增自动更新"));
    assert!(map["en-US"].contains("Add auto-update"));

    let plain = "- fix(desktop): keep image preview dimensions on a single line\n";
    let fallback = parse_localized_notes(plain);
    assert_eq!(fallback.len(), 1);
    assert_eq!(
        fallback["en-US"],
        "- fix(desktop): keep image preview dimensions on a single line"
    );
}

#[test]
fn build_and_merge_release_manifest_enforce_signature_and_preserve_platforms() {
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

    let mac_dir = dir.join("mac");
    fs::create_dir_all(&mac_dir).unwrap();
    fs::write(mac_dir.join("BlinkIM-0.2.1-macos-arm64.zip"), b"fake-mac-zip").unwrap();
    merge_release_manifest(&[
        "--manifest".into(),
        dir.join("latest.json").to_string_lossy().into_owned(),
        "--assets-dir".into(),
        mac_dir.to_string_lossy().into_owned(),
        "--base-url".into(),
        "https://example.com/releases/download/v0.2.1".into(),
        "--signing-key-hex".into(),
        hex::encode(seed),
        "--require-signature".into(),
    ])
    .unwrap();
    let merged_bytes = fs::read(mac_dir.join("latest.json")).unwrap();
    let merged_sig = fs::read_to_string(mac_dir.join("latest.json.sig")).unwrap();
    verify_update_manifest_signature_with_keys(
        &[(DEFAULT_UPDATE_KEY_ID, pubk)],
        DEFAULT_UPDATE_KEY_ID,
        &merged_bytes,
        &merged_sig,
    )
    .unwrap();
    let merged: UpdateManifest = serde_json::from_slice(&merged_bytes).unwrap();
    assert!(merged.platforms.contains_key("android-universal"));
    assert!(merged.platforms.contains_key("macos-arm64"));
    assert_eq!(merged.release_notes_for("zh-CN"), "更新日志");
    let _ = fs::remove_dir_all(&dir);
}
