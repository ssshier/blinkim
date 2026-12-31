use super::*;

#[test]
fn sanitizes_and_truncates_notification_lines() {
    assert_eq!(sanitize_line("  hello\n\tworld  ", 20), "hello world");
    assert_eq!(sanitize_line("abcdef", 4), "abcd…");
}

#[test]
fn encodes_and_parses_notification_conv_payload() {
    let mut raw = [0u8; 32];
    for (i, b) in raw.iter_mut().enumerate() {
        *b = (i as u8).wrapping_mul(17);
    }
    let cid = ConversationId(raw);
    let hex = encode_conv_id(cid);
    assert_eq!(hex.len(), 64);
    assert_eq!(decode_conv_id(&hex), Some(cid));
    assert_eq!(decode_conv_id(&hex.to_uppercase()), Some(cid));
    assert_eq!(decode_conv_id("deadbeef"), None);
    assert_eq!(decode_conv_id(&"z".repeat(64)), None);

    let launch = format_toast_launch(cid);
    assert_eq!(parse_toast_launch(&launch), Some(cid));
    assert_eq!(parse_toast_launch(&format!("action=open&{launch}&v=1")), Some(cid));
    assert_eq!(parse_toast_launch("action=dismiss"), None);

    assert_eq!(toast_group_id(cid).len(), 16);
    assert_eq!(toast_tag_id(42).len(), 16);
}

#[test]
fn builds_escaped_windows_toast_xml() {
    let cid = ConversationId([0xab; 32]);
    let xml = build_windows_toast_xml(cid, "A & <B>", "say \"hi\" 'now'");
    assert!(xml.contains("template=\"ToastGeneric\""));
    assert!(xml.contains(&format!("launch=\"conv={}\"", "ab".repeat(32))));
    assert!(xml.contains("<text>A &amp; &lt;B&gt;</text>"));
    assert!(xml.contains("<text>say &quot;hi&quot; &apos;now&apos;</text>"));
}

#[test]
fn pending_open_conversation_keeps_latest_and_drains() {
    let a = ConversationId([1; 32]);
    let b = ConversationId([2; 32]);
    let _ = take_pending_open_conversation();
    enqueue_open_conversation(a);
    enqueue_open_conversation(b);
    assert_eq!(take_pending_open_conversation(), Some(b));
    assert_eq!(take_pending_open_conversation(), None);
}

#[test]
fn pending_tray_action_keeps_latest_and_drains() {
    let _ = take_pending_tray_action();
    enqueue_tray_action(TrayAction::Show);
    enqueue_tray_action(TrayAction::Quit);
    assert_eq!(take_pending_tray_action(), Some(TrayAction::Quit));
    assert_eq!(take_pending_tray_action(), None);
}

fn build_ustar_gz(entries: &[(&str, u8, &[u8])]) -> Vec<u8> {
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;

    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    for &(name, typeflag, data) in entries {
        let mut hdr = [0u8; 512];
        let nb = name.as_bytes();
        hdr[..nb.len()].copy_from_slice(nb);
        hdr[100..107].copy_from_slice(b"0000755");
        let size_oct = format!("{:011o}", data.len());
        hdr[124..135].copy_from_slice(size_oct.as_bytes());
        hdr[156] = typeflag;
        hdr[257..263].copy_from_slice(b"ustar\0");
        hdr[263..265].copy_from_slice(b"00");
        hdr[148..156].fill(b' ');
        let csum: u32 = hdr.iter().map(|&b| u32::from(b)).sum();
        let csum_oct = format!("{csum:06o}\0 ");
        hdr[148..156].copy_from_slice(csum_oct.as_bytes());
        enc.write_all(&hdr).unwrap();
        enc.write_all(data).unwrap();
        let rem = data.len() % 512;
        if rem != 0 {
            enc.write_all(&vec![0u8; 512 - rem]).unwrap();
        }
    }
    enc.write_all(&[0u8; 1024]).unwrap();
    enc.finish().unwrap()
}

#[test]
fn linux_tar_extracts_valid_blink_binary_and_rejects_zipslip() {
    let dir = std::env::temp_dir().join(format!(
        "blinkim-os-updater-t8-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();

    let good_tar = dir.join("good.tar.gz");
    let out_bin = dir.join(".blink.update.tmp");
    let payload = b"#!/bin/sh\necho blink-0.3.0\n";
    std::fs::write(
        &good_tar,
        build_ustar_gz(&[
            ("BlinkIM-0.3.0-linux-x86_64/", b'5', b""),
            ("BlinkIM-0.3.0-linux-x86_64/blink", b'0', payload),
            ("BlinkIM-0.3.0-linux-x86_64/LICENSE", b'0', b"MIT"),
        ]),
    )
    .unwrap();
    updater::extract_linux_blink_binary(&good_tar, &out_bin).unwrap();
    assert_eq!(std::fs::read(&out_bin).unwrap(), payload);

    for (bad_name, tf) in [
        ("../evil", b'0'),
        ("/etc/passwd", b'0'),
        ("pkg/../../blink", b'0'),
        ("BlinkIM-0.3.0-linux-x86_64/blink", b'2'),
    ] {
        let bad_tar = dir.join("bad.tar.gz");
        let bad_out = dir.join(".bad.tmp");
        std::fs::write(&bad_tar, build_ustar_gz(&[(bad_name, tf, b"pwn")])).unwrap();
        assert!(
            updater::extract_linux_blink_binary(&bad_tar, &bad_out).is_err(),
            "expected rejection for {bad_name} (typeflag={tf})"
        );
        assert!(!bad_out.exists());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn macos_resolves_app_bundle_path() {
    use std::path::{Path, PathBuf};

    assert_eq!(
        updater::resolve_macos_app_bundle(Path::new(
            "/Applications/BlinkIM.app/Contents/MacOS/blink"
        )),
        Some(PathBuf::from("/Applications/BlinkIM.app"))
    );
    assert_eq!(
        updater::resolve_macos_app_bundle(Path::new(
            "/Users/alice/Apps/BlinkIM.app/Contents/MacOS/blink"
        )),
        Some(PathBuf::from("/Users/alice/Apps/BlinkIM.app"))
    );
    assert_eq!(
        updater::resolve_macos_app_bundle(Path::new("/Users/alice/blinkim/target/debug/blink")),
        None
    );
}

#[test]
fn dir_writability_probe_works_for_temp_and_missing_dirs() {
    let dir = std::env::temp_dir().join(format!(
        "blinkim-writable-probe-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    assert!(!updater::is_dir_writable(&dir));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(updater::is_dir_writable(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn linux_launch_exe_prefers_appimage_env_when_non_empty() {
    use std::ffi::{OsStr, OsString};
    use std::path::PathBuf;

    let mounted = PathBuf::from("/tmp/.mount_BlinkI1234/usr/bin/blink");
    let appimage = PathBuf::from("/home/alice/Apps/BlinkIM-0.2.4-linux-x86_64.AppImage");

    assert_eq!(
        resolve_linux_launch_exe_from(Some(OsString::from(&appimage)), mounted.clone()),
        appimage
    );
    assert_eq!(
        resolve_linux_launch_exe_from(Some(OsString::new()), mounted.clone()),
        mounted
    );
    assert_eq!(resolve_linux_launch_exe_from(None, mounted.clone()), mounted);

    assert!(is_appimage_env(Some(OsStr::new("/opt/BlinkIM.AppImage"))));
    assert!(!is_appimage_env(Some(OsStr::new(""))));
    assert!(!is_appimage_env(None));
}
