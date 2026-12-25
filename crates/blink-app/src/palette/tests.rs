use super::*;
use crate::theme::{dsh_theme, DshAccent};
use blink_sdk::BlinkConfig;
use cpui::{Context, Offscreen, Shortcut};

fn app() -> BlinkApp {
    BlinkApp::initialize(BlinkConfig {
        data_dir: ":memory:".into(),
        enable_lan_discovery: false,
        ..Default::default()
    })
    .unwrap()
}

#[test]
fn keyboard_opens_selected_chat_and_filters_without_sending_draft() {
    let mut app = app();
    let first = app.active_conv.unwrap();
    app.composer_text = "Unsent draft".into();
    app.client.create_group("Design".into(), vec![]).unwrap();
    app.refresh();
    let mut theme = dsh_theme(false, DshAccent::Mist);
    theme.motion = 0.0;
    let mut ctx = Context::new(theme);
    let mut target = Offscreen::new(940.0, 650.0, 1.0).unwrap();
    let initial = app.conversations[0].conv_id;
    let expected = app.conversations[1].conv_id;
    app.active_conv = Some(initial);
    ctx.input.shortcuts.push(Shortcut::command('k'));
    for _ in 0..4 {
        ctx.frame(&mut target, &mut app);
    }
    ctx.input.keys.push(Key::Down);
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.palette.selected, 1);
    ctx.input.keys.push(Key::Enter);
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.active_conv, Some(expected));
    app.client
        .send_text(first, "report-2026.pdf".into(), None, vec![])
        .unwrap();
    app.refresh();
    ctx.frame(&mut target, &mut app);
    ctx.input.shortcuts.push(Shortcut::command('k'));
    for _ in 0..4 {
        ctx.frame(&mut target, &mut app);
    }
    ctx.input.text.push_str("report-202");
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.palette.query, "report-202");
    assert_eq!(app.palette_entries().len(), 1);
    ctx.input.text.push_str("xyz");
    ctx.frame(&mut target, &mut app);
    assert!(app.palette_entries().is_empty());
    ctx.input.keys.push(Key::Escape);
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.active_conv, Some(expected));
    assert!(app.composer_text.is_empty());
    assert_eq!(app.drafts.get(&initial).map(String::as_str), Some("Unsent draft"));
    assert!(app
        .client
        .list_messages(initial, None, 10)
        .unwrap()
        .iter()
        .all(|m| !matches!(&m.body, blink_core::MessageBody::Text { text, .. } if text == "Unsent draft")));
    app.select_conversation(initial);
    assert_eq!(app.composer_text, "Unsent draft");
    app.client.shutdown();
}

#[test]
fn clipboard_actions_use_original_text_or_image_hash() {
    let mut app = app();
    let mut item = ClipboardItemRecord {
        item_id: [0; 16],
        blake3_hash: [1; 32],
        source_device: app.client.self_device_id(),
        content_type: ClipboardContentType::Text,
        preview_text: "First\nSecond".into(),
        blob_hash: None,
        created_at: 0,
    };
    let mut act = UiActions::default();
    Entry::Clip(&item).activate(&mut act);
    assert_eq!(act.copy_text.as_deref(), Some("First\nSecond"));

    // Large text clipboard items with blob_hash must copy full blob rather than truncated preview.
    item.blob_hash = Some([9; 32]);
    let mut act = UiActions::default();
    Entry::Clip(&item).activate(&mut act);
    assert_eq!(
        act.copy_clip_blob,
        Some(([9; 32], "First\nSecond".to_string()))
    );
    assert!(act.copy_text.is_none());

    item.content_type = ClipboardContentType::Image;
    item.preview_text = "[Image 12 KB]".into();
    item.blob_hash = Some([2; 32]);
    app.clipboard_items.push(item);
    app.palette.scope = Scope::Clipboard;
    app.palette.query = "图片".into();
    let mut act = UiActions::default();
    app.palette_entries()[0].activate(&mut act);
    assert_eq!(act.copy_image_blob, Some([2; 32]));
    assert!(act.copy_text.is_none());

    // SelfCluster matches localized English title in command palette search.
    app.i18n = blink_i18n::I18n::new(blink_i18n::Locale::EnUs);
    app.palette.scope = Scope::Chats;
    app.palette.query = "My Devices".into();
    assert_eq!(app.palette_entries().len(), 1);
    app.client.shutdown();
}
