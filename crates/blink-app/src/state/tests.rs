use super::*;
use super::formatters::*;
use super::media::*;
use super::quick_drop_and_qr::*;
use crate::icons::BlinkIcon;
use blink_core::{current_wall_ms, MessageBody};

#[test]
fn preview_fits_portrait_panorama_and_small_images() {
    assert_eq!(fit_image_size(712, 468, 280.0, 220.0), (280.0, 184.0));
    assert_eq!(fit_image_size(400, 672, 452.0, 520.0), (310.0, 520.0));
    assert_eq!(fit_image_size(3200, 80, 280.0, 220.0), (280.0, 7.0));
    assert_eq!(fit_image_size(8, 6, 280.0, 220.0), (8.0, 6.0));
}

#[test]
fn preview_rejects_invalid_image_data() {
    assert!(decode_bitmap_from_bytes(&[]).is_none());
    assert!(decode_bitmap_from_bytes(b"not a PNG").is_none());
    assert!(decode_bitmap_from_bytes(b"\x89PNG\r\n\x1a\n").is_none());
}

#[test]
fn jpeg_preview_copies_decoded_pixels_as_png() {
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut bytes)
        .encode(&[75; 3 * 8 * 16], 8, 16, image::ExtendedColorType::Rgb8)
        .unwrap();
    assert!(is_image_extension(std::path::Path::new("portrait.JPEG")));
    let bitmap = decode_bitmap_from_bytes(&bytes).unwrap();
    assert_eq!(bitmap.size(), (8, 16));
    let config = BlinkConfig {
        data_dir: ":memory:".into(),
        enable_lan_discovery: false,
        ..BlinkConfig::default()
    };
    let mut app = BlinkApp::initialize(config.clone()).unwrap();
    let adapter = Arc::new(MemoryAdapters::default());
    app.client.shutdown();
    app.client = BlinkClient::start(config, adapter.clone()).unwrap();
    let hash = [42; 32];
    app.image_cache.insert(hash, Some(bitmap.clone()));
    app.copy_preview_image(&hash).unwrap();
    let png = adapter.get_clipboard_image().unwrap();
    let copied = cpui::Bitmap::from_png(&png).unwrap();
    assert_eq!(copied.size(), bitmap.size());
    assert_eq!(copied.rgba(), bitmap.rgba());
    app.client.shutdown();
}

#[test]
fn app_backup_replace_prevalidates_before_shutdown_and_reloads_client() {
    let base = std::env::temp_dir().join(format!("blink-app-bk-{}", std::process::id()));
    let dir_a = base.join("a");
    let dir_b = base.join("b");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&dir_a).unwrap();
    std::fs::create_dir_all(&dir_b).unwrap();
    let backup_with_id = dir_a.join("with_id.blinkbackup");
    let backup_no_id = dir_a.join("no_id.blinkbackup");

    let cfg_a = BlinkConfig {
        data_dir: dir_a.to_string_lossy().to_string(),
        enable_lan_discovery: false,
        ..BlinkConfig::default()
    };
    let app_a = BlinkApp::initialize(cfg_a).unwrap();
    let orig_id_a = app_a.client.self_device_id();
    let pass = "StrongPass123!";
    app_a
        .client
        .export_app_backup_to_file(
            &backup_with_id,
            pass,
            &blink_core::AppBackupScope {
                include_identity: true,
                include_blobs: false,
                include_clipboard: false,
            },
        )
        .unwrap();
    app_a
        .client
        .export_app_backup_to_file(
            &backup_no_id,
            pass,
            &blink_core::AppBackupScope {
                include_identity: false,
                include_blobs: false,
                include_clipboard: false,
            },
        )
        .unwrap();
    app_a.client.shutdown();

    let cfg_b = BlinkConfig {
        data_dir: dir_b.to_string_lossy().to_string(),
        enable_lan_discovery: false,
        ..BlinkConfig::default()
    };
    let mut app_b = BlinkApp::initialize(cfg_b).unwrap();
    let orig_id_b = app_b.client.self_device_id();
    assert_ne!(orig_id_a, orig_id_b);

    // Wrong passphrase must fail WITHOUT shutting down app_b
    assert!(app_b
        .replace_identity_and_reload(&backup_with_id, "WrongPass999!")
        .is_err());
    assert_eq!(app_b.client.self_device_id(), orig_id_b);
    assert!(app_b.client.list_conversations().is_ok());

    // Archive without identity must fail WITHOUT shutting down app_b
    assert!(app_b
        .replace_identity_and_reload(&backup_no_id, pass)
        .is_err());
    assert_eq!(app_b.client.self_device_id(), orig_id_b);
    assert!(app_b.client.list_conversations().is_ok());

    // Valid archive replaces on disk AND hot-reloads app_b.client with identity A
    let reloaded = app_b
        .replace_identity_and_reload(&backup_with_id, pass)
        .unwrap();
    assert!(reloaded);
    assert_eq!(app_b.client.self_device_id(), orig_id_a);
    assert!(app_b.client.list_conversations().is_ok());
    app_b.client.shutdown();
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn message_grouping_respects_sender_window_day_and_system() {
    let a = DeviceId::from_slice(&[1; 32]).unwrap();
    let b = DeviceId::from_slice(&[2; 32]).unwrap();
    let base = 1_765_400_000_000u64;
    assert!(should_group_messages_with_offset(
        a,
        base,
        false,
        a,
        base + 60_000,
        false,
        0,
    ));
    assert!(should_group_messages_with_offset(
        a,
        base,
        false,
        a,
        base + MESSAGE_GROUP_WINDOW_MS,
        false,
        0,
    ));
    assert!(!should_group_messages_with_offset(
        a,
        base,
        false,
        a,
        base + MESSAGE_GROUP_WINDOW_MS + 1,
        false,
        0,
    ));
    assert!(!should_group_messages_with_offset(
        a,
        base,
        false,
        b,
        base + 1_000,
        false,
        0,
    ));
    assert!(!should_group_messages_with_offset(
        a,
        base,
        true,
        a,
        base + 1_000,
        false,
        0,
    ));
    assert!(!should_group_messages_with_offset(
        a,
        base,
        false,
        a,
        base + 1_000,
        true,
        0,
    ));
    // Crossing midnight breaks grouping in UTC, while staying grouped at UTC+8 (08:00 local).
    let before_utc_midnight = (base / 86_400_000 + 1) * 86_400_000 - 1_000;
    assert!(!should_group_messages_with_offset(
        a,
        before_utc_midnight,
        false,
        a,
        before_utc_midnight + 2_000,
        false,
        0,
    ));
    assert!(should_group_messages_with_offset(
        a,
        before_utc_midnight,
        false,
        a,
        before_utc_midnight + 2_000,
        false,
        8 * 3_600,
    ));
    // Crossing local midnight at UTC+8 (16:00 UTC) breaks grouping.
    let before_utc8_midnight = before_utc_midnight - 8 * 3_600 * 1_000;
    assert!(!should_group_messages_with_offset(
        a,
        before_utc8_midnight,
        false,
        a,
        before_utc8_midnight + 2_000,
        false,
        8 * 3_600,
    ));
}

#[test]
fn format_eta_and_file_type_kind() {
    assert_eq!(format_eta(0), "1s");
    assert_eq!(format_eta(42), "42s");
    assert_eq!(format_eta(75), "1m 15s");
    assert_eq!(format_eta(3661), "1h 1m");
    assert_eq!(file_type_icon_kind("backup.tar.gz"), "archive");
    assert_eq!(file_type_icon_kind("main.rs"), "code");
    assert_eq!(file_type_icon_kind("report.pdf"), "text");
    assert_eq!(file_type_icon_kind("blob.bin"), "file");
}

#[test]
fn clip_text_stats_and_meta_format() {
    assert_eq!(clip_text_stats(""), (0, 0));
    assert_eq!(clip_text_stats("Phase 1"), (1, 7));
    assert_eq!(format_clip_meta("Phase 1", "行", "字"), "7 字");
    let multi = "生日:\n1/1\n测试角色";
    assert_eq!(clip_text_stats(multi), (3, multi.chars().count()));
    assert_eq!(
        format_clip_meta(multi, "行", "字"),
        format!("3 行 · {} 字", multi.chars().count())
    );
}

#[test]
fn sender_parts_and_date_formatting() {
    assert_eq!(
        format_sender_parts("MacBook Pro", "A1B2-C3D4"),
        ("MacBook Pro", Some("A1B2-C3D4"))
    );
    assert_eq!(format_sender_parts("  ", "A1B2-C3D4"), ("A1B2-C3D4", None));
    assert_eq!(
        format_sender_parts("a1b2-c3d4", "A1B2-C3D4"),
        ("A1B2-C3D4", None)
    );
    assert_eq!(short_initial("macbook"), "M");
    assert_eq!(short_initial("  张三"), "张");
    assert_eq!(civil_from_days(20_432), (2025, 12, 10));
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(days_from_civil(2025, 12, 10), 20_432);
    assert_eq!(format_hlc_date(0, Locale::ZhCn, 2026), None);
    assert_eq!(format_hlc_time(0), "");
    // 2025-12-10T00:00:00Z across UTC, UTC+8, and UTC-8.
    let dec10_utc_ms = 20_432 * 86_400_000u64;
    assert_eq!(format_hlc_time_with_offset(dec10_utc_ms, 0), "00:00");
    assert_eq!(format_hlc_time_with_offset(dec10_utc_ms, 8 * 3_600), "08:00");
    assert_eq!(format_hlc_time_with_offset(dec10_utc_ms, -8 * 3_600), "16:00");
    assert_eq!(
        format_hlc_date_with_offset(dec10_utc_ms, 0, Locale::ZhCn, 2025),
        Some("12月10日".into())
    );
    assert_eq!(
        format_hlc_date_with_offset(dec10_utc_ms, -8 * 3_600, Locale::ZhCn, 2025),
        Some("12月9日".into())
    );
    // Year rollover: 2025-12-31T20:30:00Z -> 2026-01-01 04:30 at UTC+8.
    let nye_utc_ms = (days_from_civil(2025, 12, 31) as u64) * 86_400_000 + (20 * 3_600 + 30 * 60) * 1_000;
    assert_eq!(format_hlc_time_with_offset(nye_utc_ms, 8 * 3_600), "04:30");
    assert_eq!(
        format_hlc_date_with_offset(nye_utc_ms, 8 * 3_600, Locale::ZhCn, 2025),
        Some("2026年1月1日".into())
    );
    assert_eq!(
        format_hlc_date_with_offset(nye_utc_ms, 8 * 3_600, Locale::EnUs, 2025),
        Some("Jan 1, 2026".into())
    );
    // Smoke check local UTC offset lies within valid IANA bounds.
    let offset = local_utc_offset_secs((dec10_utc_ms / 1_000) as i64);
    assert!((-14 * 3_600..=14 * 3_600).contains(&offset));
    assert_eq!(offset % 900, 0);
    assert_eq!(file_type_icon("archive.zip"), BlinkIcon::FileArchive);
    assert_eq!(file_type_icon("main.rs"), BlinkIcon::FileCode);
    assert_eq!(file_type_icon("report.pdf"), BlinkIcon::FileText);
    assert_eq!(file_type_icon("photo.png"), BlinkIcon::Image);
    assert_eq!(file_extension_badge("Winc-0.3.601.dmg"), "DMG");
    assert_eq!(file_extension_badge("archive.zip"), "ZIP");
    assert_eq!(file_extension_badge("README"), "?");
    assert_eq!(file_extension_badge("file.verylong"), "?");
    assert_eq!(format_speed(500.0), "500 B/s");
    assert_eq!(format_speed(2048.0), "2.0 KB/s");
    assert_eq!(format_speed(17.64 * 1024.0 * 1024.0), "17.64 MB/s");
    let t0 = std::time::Instant::now();
    let s0 = update_transfer_stat(None, 2, 10, t0);
    assert!(s0.bytes_per_sec.is_none());
    let s1 = update_transfer_stat(Some(&s0), 4, 10, t0 + std::time::Duration::from_secs(1));
    assert!((s1.bytes_per_sec.unwrap() - (2 * TRANSFER_CHUNK_BYTES) as f64).abs() < 1.0);
}

#[test]
fn decodes_webp_and_gif_bitmaps() {
    let img = image::RgbaImage::from_pixel(4, 3, image::Rgba([24, 128, 220, 255]));
    let dyn_img = image::DynamicImage::ImageRgba8(img);

    let mut webp_buf = std::io::Cursor::new(Vec::new());
    dyn_img.write_to(&mut webp_buf, image::ImageFormat::WebP).unwrap();
    let webp_bmp = decode_bitmap_from_bytes(&webp_buf.into_inner()).expect("decode webp");
    assert_eq!(webp_bmp.size(), (4, 3));

    let mut gif_buf = Vec::new();
    {
        let palette = [24u8, 128, 220, 0, 0, 0];
        let mut encoder = gif::Encoder::new(&mut gif_buf, 4, 3, &palette).unwrap();
        let frame = gif::Frame::from_indexed_pixels(4, 3, [0u8; 12], None);
        encoder.write_frame(&frame).unwrap();
    }
    let gif_bmp = decode_bitmap_from_bytes(&gif_buf).expect("decode gif");
    assert_eq!(gif_bmp.size(), (4, 3));
}
#[test]
fn image_cache_lru_evicts_least_recently_used_entry() {
    let mut app = BlinkApp::initialize(BlinkConfig {
        data_dir: ":memory:".into(),
        device_name: "LRU-Test".into(),
        listen_port: 0,
        auto_download_limit: blink_core::DEFAULT_AUTO_DOWNLOAD_LIMIT,
        enable_lan_discovery: false,
    })
    .unwrap();
    let make_hash = |i: usize| -> [u8; 32] {
        let mut h = [0u8; 32];
        h[..8].copy_from_slice(&(i as u64).to_le_bytes());
        h
    };
    for i in 0..MAX_IMAGE_CACHE_ENTRIES {
        app.insert_image_cache(make_hash(i), None);
    }
    // Touch entry 0 so entry 1 becomes the oldest.
    app.touch_image_cache(&make_hash(0));
    app.insert_image_cache(make_hash(MAX_IMAGE_CACHE_ENTRIES), None);
    assert_eq!(app.image_cache.len(), MAX_IMAGE_CACHE_ENTRIES);
    assert!(app.image_cache.contains_key(&make_hash(0)));
    assert!(!app.image_cache.contains_key(&make_hash(1)));
    assert!(app.image_cache.contains_key(&make_hash(MAX_IMAGE_CACHE_ENTRIES)));
    app.client.shutdown();
}

#[test]
fn thumbnail_cache_downscales_and_reuses_disk_jpeg() {
    let tmp = std::env::temp_dir().join(format!("blink-thumb-{}", current_wall_ms()));
    std::fs::create_dir_all(&tmp).unwrap();
    let src = tmp.join("big.png");
    let thumb = tmp.join("thumbs").join("big.jpg");
    let img = image::RgbaImage::from_pixel(1600, 1200, image::Rgba([40, 140, 220, 255]));
    image::DynamicImage::ImageRgba8(img).save(&src).unwrap();

    let (w1, h1, hit1) = decode_thumbnail_for_bench(&src, Some(&thumb)).unwrap();
    assert!(!hit1);
    assert!(thumb.is_file());
    assert_eq!((w1, h1), (THUMB_MAX_DIM, THUMB_MAX_DIM * 3 / 4));

    let (w2, h2, hit2) = decode_thumbnail_for_bench(&src, Some(&thumb)).unwrap();
    assert!(hit2);
    assert_eq!((w2, h2), (w1, h1));
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn pagination_loads_initial_page_and_prepends_older_messages() {
    let mut app = BlinkApp::initialize(BlinkConfig {
        data_dir: ":memory:".into(),
        device_name: "Page-Test".into(),
        listen_port: 0,
        auto_download_limit: blink_core::DEFAULT_AUTO_DOWNLOAD_LIMIT,
        enable_lan_discovery: false,
    })
    .unwrap();
    let cid = app.client.self_conversation_id();
    for i in 0..235 {
        app.client
            .send_text(cid, format!("msg-{i:03}"), None, Vec::new())
            .unwrap();
    }
    app.select_conversation(cid);
    app.refresh_scoped(false, true, false, false, false);
    assert_eq!(app.messages.len(), MESSAGE_PAGE_SIZE);
    assert!(app.has_more_messages);
    let first_text = |m: &MessageView| match &m.body {
        MessageBody::Text { text, .. } => text.clone(),
        _ => String::new(),
    };
    assert_eq!(first_text(&app.messages[0]), "msg-135");
    assert_eq!(first_text(app.messages.last().unwrap()), "msg-234");

    assert!(app.load_older_messages());
    assert_eq!(app.messages.len(), MESSAGE_PAGE_SIZE * 2);
    assert!(app.has_more_messages);
    assert_eq!(first_text(&app.messages[0]), "msg-035");

    // Refresh preserves already-loaded depth.
    app.refresh_scoped(false, true, false, false, false);
    assert_eq!(app.messages.len(), MESSAGE_PAGE_SIZE * 2);
    assert!(app.has_more_messages);

    assert!(app.load_older_messages());
    assert_eq!(app.messages.len(), 235);
    assert!(!app.has_more_messages);
    assert_eq!(first_text(&app.messages[0]), "msg-000");
    assert!(!app.load_older_messages());
    app.client.shutdown();
}

#[test]
fn pairing_qr_uri_detection_and_totp_batch_parsing() {
    assert!(is_pairing_qr_uri("blinkim://pair?v=1&id=abc&addr=1.2.3.4:4433&code=123456"));
    assert!(is_pairing_qr_uri("  BLINKIM://PAIR?v=1  "));
    assert!(!is_pairing_qr_uri("192.168.1.24:4433"));
    assert!(!is_pairing_qr_uri("otpauth://totp/GitHub:alice?secret=JBSWY3DPEHPK3PXP"));

    let batch = "\n  otpauth://totp/GitHub:a?secret=JBSWY3DPEHPK3PXP\n  otpauth-migration://offline?data=abc123\n  garbage-line\n  OTPAUTH://totp/Cloudflare:b?secret=JBSWY3DPEHPK3PXP\n";
    let (migrations, uris) = parse_totp_batch_uris(batch);
    assert_eq!(migrations, vec!["otpauth-migration://offline?data=abc123"]);
    assert_eq!(uris.len(), 2);
    assert!(uris[0].starts_with("otpauth://"));
    assert!(uris[1].starts_with("OTPAUTH://"));
}

#[test]
fn render_qr_bitmap_produces_valid_square_bitmap() {
    let bmp = render_qr_bitmap("blinkim://pair?v=1&code=123456", 220).expect("qr bitmap");
    let (w, h) = bmp.size();
    assert_eq!(w, h);
    assert!(w >= 100);
    assert_eq!(bmp.rgba().len(), (w as usize) * (h as usize) * 4);
}
