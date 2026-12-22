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
