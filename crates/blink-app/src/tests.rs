use super::*;
use crate::state::UiActions;
use crate::theme::dsh_theme_scaled;
use cpui::Ui;

fn settle_frames(ctx: &mut cpui::Context, target: &mut cpui::Offscreen, app: &mut BlinkApp) {
    for _ in 0..8 {
        let out = ctx.frame(target, app);
        if !out.repaint {
            return;
        }
    }
}

fn scroll_chat_by(
    ctx: &mut cpui::Context,
    target: &mut cpui::Offscreen,
    app: &mut BlinkApp,
    delta_y: f32,
) {
    ctx.input.pointer = Some((600.0, 400.0));
    ctx.input.scroll = delta_y;
    ctx.input.scroll_notches = false;
    ctx.input.scroll_began = true;
    let _ = ctx.frame(target, app);
    ctx.input.scroll = 0.0;
    ctx.input.scroll_began = false;
    settle_frames(ctx, target, app);
}

struct PostUiAction {
    app: BlinkApp,
    pending: Option<UiActions>,
}

impl cpui::App for PostUiAction {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.app.ui(ui);
        if let Some(act) = self.pending.take() {
            self.app.apply_actions(ui, act);
        }
    }
}

fn run_action_frame(
    ctx: &mut cpui::Context,
    target: &mut cpui::Offscreen,
    app: BlinkApp,
    act: UiActions,
) -> (BlinkApp, cpui::FrameOutput) {
    let mut probe = PostUiAction { app, pending: Some(act) };
    let out = ctx.frame(target, &mut probe);
    (probe.app, out)
}

#[test]
fn toast_expires_from_latest_notice_and_can_be_dismissed() {
    use std::time::{Duration, Instant};

    let cfg = BlinkConfig {
        data_dir: ":memory:".into(),
        enable_lan_discovery: false,
        ..Default::default()
    };
    let mut app = BlinkApp::initialize(cfg).unwrap();
    let start = Instant::now();
    let seconds = Duration::from_secs;
    app.toast_msg = Some("文件已发送".into());
    assert_eq!(app.update_toast(start), Some(seconds(3)));
    assert_eq!(app.update_toast(start + seconds(1)), Some(seconds(2)));
    app.toast_msg = Some("文件已发送".into());
    assert_eq!(app.update_toast(start + seconds(2)), Some(seconds(3)));
    assert_eq!(app.update_toast(start + seconds(3)), Some(seconds(2)));
    assert_eq!(app.update_toast(start + seconds(5)), None);
    assert!(app.active_toast.is_none());

    let mut target = cpui::Offscreen::new(1240.0, 780.0, 1.0).unwrap();
    let mut ctx = cpui::Context::new(dsh_theme_scaled(false, DshAccent::Mist, FontScale::Standard));
    app.toast_msg = Some("文件已发送".into());
    let out = ctx.frame(&mut target, &mut app);
    assert!(out.wake.is_some());
    let act = UiActions {
        clear_toast: true,
        ..Default::default()
    };
    let (app, out) = run_action_frame(&mut ctx, &mut target, app, act);
    assert!(out.repaint);
    assert!(app.active_toast.is_none());
    app.client.shutdown();
}

#[test]
fn app_state_initializes_and_sends_message() {
    let cfg = BlinkConfig {
        data_dir: ":memory:".into(),
        enable_lan_discovery: false,
        ..Default::default()
    };
    let mut app = BlinkApp::initialize(cfg).unwrap();
    assert!(!app.conversations.is_empty());
    app.composer_text = "Hello Floating Mist Glass BlinkIM".into();
    app.send_composer();
    assert_eq!(app.messages.len(), 1);
    assert_eq!(
        app.messages[0].body.plain_text(),
        "Hello Floating Mist Glass BlinkIM"
    );
    app.client.shutdown();
}

#[test]
fn chat_scroll_follows_new_messages_and_restores_per_conversation() {
    let cfg = BlinkConfig {
        data_dir: ":memory:".into(),
        enable_lan_discovery: false,
        ..Default::default()
    };
    let mut app = BlinkApp::initialize(cfg).unwrap();
    let conv_a = app.active_conv.expect("self conversation");
    let conv_b = app
        .client
        .create_group("Short".into(), vec![])
        .unwrap()
        .conv_id;

    for i in 0..45 {
        app.client
            .send_text(conv_a, format!("message {i} payload"), None, vec![])
            .unwrap();
    }
    app.client
        .send_text(conv_b, "only one".into(), None, vec![])
        .unwrap();
    app.refresh();

    let mut target = cpui::Offscreen::new(1240.0, 780.0, 1.0).unwrap();
    let mut ctx = cpui::Context::new(dsh_theme_scaled(false, DshAccent::Mist, FontScale::Standard));
    settle_frames(&mut ctx, &mut target, &mut app);

    // 1. Initial load of a long conversation lands at bottom.
    let m0 = app.last_chat_scroll.expect("initial scroll metrics");
    assert!(m0.max_offset() > 300.0, "expected overflow, got {m0:?}");
    assert!((m0.offset - m0.max_offset()).abs() <= 1.0, "{m0:?}");
    assert_eq!(app.conv_scroll.get(&conv_a), Some(&crate::state::SavedScroll::Bottom));

    // 2. Sending while at bottom advances to the new bottom.
    app.composer_text = "new at bottom".into();
    app.send_composer();
    settle_frames(&mut ctx, &mut target, &mut app);
    let m1 = app.last_chat_scroll.unwrap();
    assert!(m1.max_offset() > m0.max_offset());
    assert!((m1.offset - m1.max_offset()).abs() <= 1.0, "{m1:?}");

    // 3. Scroll up to ~120.0, then verify sending jumps back to the new bottom.
    let target_offset = 120.0_f32;
    scroll_chat_by(&mut ctx, &mut target, &mut app, target_offset - m1.offset);
    let m_up = app.last_chat_scroll.unwrap();
    assert!((m_up.offset - target_offset).abs() <= 1.0, "{m_up:?}");
    app.composer_text = "jump to bottom".into();
    app.send_composer();
    settle_frames(&mut ctx, &mut target, &mut app);
    let m2 = app.last_chat_scroll.unwrap();
    assert!(m2.max_offset() > m1.max_offset());
    assert!((m2.offset - m2.max_offset()).abs() <= 1.0, "{m2:?}");

    // 4. Scroll up to ~120.0; incoming message (without request_scroll_to_bottom) stays put.
    scroll_chat_by(&mut ctx, &mut target, &mut app, target_offset - m2.offset);
    let m_up2 = app.last_chat_scroll.unwrap();
    assert!((m_up2.offset - target_offset).abs() <= 1.0, "{m_up2:?}");
    app.client
        .send_text(conv_a, "incoming while reading".into(), None, vec![])
        .unwrap();
    app.refresh();
    settle_frames(&mut ctx, &mut target, &mut app);
    let m_after_incoming = app.last_chat_scroll.unwrap();
    assert!(m_after_incoming.max_offset() > m2.max_offset());
    assert!(
        (m_after_incoming.offset - target_offset).abs() <= 1.0,
        "{m_after_incoming:?}"
    );

    // 5. Switch A (120.0) -> short B -> Devices -> Chat -> A restores A to 120.0.
    app.active_conv = Some(conv_b);
    app.refresh();
    settle_frames(&mut ctx, &mut target, &mut app);
    let mb = app.last_chat_scroll.unwrap();
    assert_eq!(mb.max_offset(), 0.0);

    app.nav = crate::state::NavView::Devices;
    settle_frames(&mut ctx, &mut target, &mut app);
    app.nav = crate::state::NavView::Chat;
    app.active_conv = Some(conv_a);
    app.refresh();
    settle_frames(&mut ctx, &mut target, &mut app);
    let m_restored = app.last_chat_scroll.unwrap();
    assert!((m_restored.offset - target_offset).abs() <= 1.0, "{m_restored:?}");

    // 6. Scroll A to very top (0.0) -> B -> A restores 0.0 (not bottom).
    scroll_chat_by(&mut ctx, &mut target, &mut app, -5000.0);
    let m_top = app.last_chat_scroll.unwrap();
    assert!(m_top.offset <= 0.5, "{m_top:?}");
    app.active_conv = Some(conv_b);
    app.refresh();
    settle_frames(&mut ctx, &mut target, &mut app);
    app.active_conv = Some(conv_a);
    app.refresh();
    settle_frames(&mut ctx, &mut target, &mut app);
    let m_top_restored = app.last_chat_scroll.unwrap();
    assert!(m_top_restored.offset <= 0.5, "{m_top_restored:?}");

    // 7. Leave A at bottom -> B -> append message to A -> A lands at new bottom.
    app.composer_text = "back to bottom".into();
    app.send_composer();
    settle_frames(&mut ctx, &mut target, &mut app);
    let m_bot = app.last_chat_scroll.unwrap();
    assert!((m_bot.offset - m_bot.max_offset()).abs() <= 1.0, "{m_bot:?}");
    app.active_conv = Some(conv_b);
    app.refresh();
    settle_frames(&mut ctx, &mut target, &mut app);
    app.client
        .send_text(conv_a, "arrived while away".into(), None, vec![])
        .unwrap();
    app.active_conv = Some(conv_a);
    app.refresh();
    settle_frames(&mut ctx, &mut target, &mut app);
    let m_bot_new = app.last_chat_scroll.unwrap();
    assert!(m_bot_new.max_offset() > m_bot.max_offset());
    assert!((m_bot_new.offset - m_bot_new.max_offset()).abs() <= 1.0, "{m_bot_new:?}");

    // 8. Sending via post-UI apply_actions (Enter / Send button pass order) while scrolled up.
    scroll_chat_by(&mut ctx, &mut target, &mut app, target_offset - m_bot_new.offset);
    let m_up3 = app.last_chat_scroll.unwrap();
    assert!((m_up3.offset - target_offset).abs() <= 1.0, "{m_up3:?}");
    app.composer_text = "via enter action".into();
    ctx.input.keys.push(cpui::Key::Enter);
    let act = UiActions {
        trigger_send: true,
        ..Default::default()
    };
    let (mut app, out) = run_action_frame(&mut ctx, &mut target, app, act);
    assert!(out.repaint || app.scroll_to_bottom_conv.is_none());
    settle_frames(&mut ctx, &mut target, &mut app);
    let m_after_action = app.last_chat_scroll.unwrap();
    assert!(m_after_action.max_offset() > m_bot_new.max_offset());
    assert!(
        (m_after_action.offset - m_after_action.max_offset()).abs() <= 1.0,
        "{m_after_action:?}"
    );

    // 9. Forwarding clipboard text from Clipboard tab while A was scrolled up lands at bottom.
    scroll_chat_by(&mut ctx, &mut target, &mut app, target_offset - m_after_action.offset);
    app.nav = crate::state::NavView::Clipboard;
    settle_frames(&mut ctx, &mut target, &mut app);
    ctx.input.pressed = true;
    ctx.input.released = true;
    let fwd = UiActions {
        forward_clip_text: Some((None, "forwarded clip".into())),
        ..Default::default()
    };
    let (mut app, _) = run_action_frame(&mut ctx, &mut target, app, fwd);
    settle_frames(&mut ctx, &mut target, &mut app);
    let m_after_fwd = app.last_chat_scroll.unwrap();
    assert_eq!(app.nav, crate::state::NavView::Chat);
    assert!(m_after_fwd.max_offset() > m_after_action.max_offset());
    assert!(
        (m_after_fwd.offset - m_after_fwd.max_offset()).abs() <= 1.0,
        "{m_after_fwd:?}"
    );

    // 10. Deleting a conversation clears its saved scroll state.
    assert!(app.conv_scroll.contains_key(&conv_b));
    app.client.delete_conversation(conv_b).unwrap();
    app.drain_events();
    assert!(!app.conv_scroll.contains_key(&conv_b));

    app.client.shutdown();
}

#[test]
fn chat_jump_to_bottom_state_tracks_scroll_and_resets() {
    let cfg = BlinkConfig {
        data_dir: ":memory:".into(),
        enable_lan_discovery: false,
        ..Default::default()
    };
    let mut app = BlinkApp::initialize(cfg).unwrap();
    let conv_a = app.active_conv.expect("self conversation");
    for i in 0..40 {
        app.client
            .send_text(conv_a, format!("pill test {i}"), None, vec![])
            .unwrap();
    }
    app.refresh();

    let mut target = cpui::Offscreen::new(1240.0, 780.0, 1.0).unwrap();
    let mut ctx = cpui::Context::new(dsh_theme_scaled(false, DshAccent::Mist, FontScale::Standard));
    settle_frames(&mut ctx, &mut target, &mut app);
    assert!(!app.chat_away_from_bottom);
    assert_eq!(app.chat_unread_below, 0);

    let m0 = app.last_chat_scroll.unwrap();
    scroll_chat_by(&mut ctx, &mut target, &mut app, 80.0 - m0.offset);
    assert!(app.chat_away_from_bottom);

    app.chat_unread_below = 3;
    app.request_scroll_to_bottom(conv_a);
    assert!(!app.chat_away_from_bottom);
    assert_eq!(app.chat_unread_below, 0);
    settle_frames(&mut ctx, &mut target, &mut app);
    let m1 = app.last_chat_scroll.unwrap();
    assert!((m1.offset - m1.max_offset()).abs() <= 1.0, "{m1:?}");
    app.client.shutdown();
}

#[test]
fn clip_filter_matches_content_types() {
    use blink_core::ClipboardContentType;

    assert!(ClipFilter::All.matches(ClipboardContentType::Text));
    assert!(ClipFilter::All.matches(ClipboardContentType::Image));
    assert!(ClipFilter::All.matches(ClipboardContentType::FileRef));

    assert!(ClipFilter::TextCode.matches(ClipboardContentType::Text));
    assert!(!ClipFilter::TextCode.matches(ClipboardContentType::Image));
    assert!(!ClipFilter::TextCode.matches(ClipboardContentType::FileRef));

    assert!(!ClipFilter::Files.matches(ClipboardContentType::Text));
    assert!(ClipFilter::Files.matches(ClipboardContentType::Image));
    assert!(ClipFilter::Files.matches(ClipboardContentType::FileRef));
}

#[test]
fn toggle_switch_checked_thumb_meets_wcag_contrast_all_accents() {
    use crate::components::toggle_switch_thumb_color;
    use crate::theme::DshPalette;

    fn linearize(c: f32) -> f64 {
        let c = c as f64;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    fn luminance(col: cpui::Color) -> f64 {
        0.2126 * linearize(col.r) + 0.7152 * linearize(col.g) + 0.0722 * linearize(col.b)
    }
    fn contrast(a: cpui::Color, b: cpui::Color) -> f64 {
        let (l1, l2) = (luminance(a), luminance(b));
        let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    for dark in [false, true] {
        for accent in DshAccent::ALL {
            let pal = DshPalette::for_mode(dark, accent);
            let thumb = toggle_switch_thumb_color(true, pal);
            let ratio = contrast(pal.primary, thumb);
            assert!(
                ratio >= 4.5,
                "low contrast {ratio:.2}:1 for dark={dark} accent={accent:?}"
            );
        }
    }
}

#[test]
fn self_cluster_localized_search_and_notification_title() {
    let cfg = BlinkConfig {
        data_dir: ":memory:".into(),
        enable_lan_discovery: false,
        ..Default::default()
    };
    let mut app = BlinkApp::initialize(cfg).unwrap();
    app.i18n = blink_i18n::I18n::new(Locale::EnUs);
    let self_conv = app.client.self_conversation_id();
    let self_id = app.client.self_device_id();

    app.search_query = "my devices".into();
    let filtered = app.filtered_conversations();
    assert!(
        filtered.iter().any(|c| c.conv_id == self_conv),
        "expected SelfCluster to match localized English title"
    );
    assert_eq!(app.notification_title_for(self_conv, self_id), "My Devices");
    app.client.shutdown();
}

#[test]
fn chat_layout_metrics_keeps_center_pane_usable_at_min_width() {
    use crate::views::chat::chat_layout_metrics;

    for win_w in [860.0_f32, 960.0, 1040.0, 1120.0, 1240.0] {
        for drawer_open in [false, true] {
            let (show_sidebar, drawer_w) = chat_layout_metrics(win_w, drawer_open);
            let mut used = 20.0 + 60.0 + 10.0; // outer padding + nav rail + gap
            if show_sidebar {
                used += crate::theme::layout::PANEL_SIDEBAR_W + 10.0;
            }
            if drawer_open {
                used += drawer_w + 10.0;
            }
            let center_w = win_w - used;
            assert!(
                center_w >= 360.0,
                "center chat pane too narrow ({center_w}px) at win_w={win_w}, drawer_open={drawer_open}"
            );
        }
    }
}

#[test]
fn global_toast_visible_outside_chat_and_drop_scoped_to_chat() {
    let cfg = BlinkConfig {
        data_dir: ":memory:".into(),
        enable_lan_discovery: false,
        ..Default::default()
    };
    let mut app = BlinkApp::initialize(cfg).unwrap();
    let conv_id = app.active_conv.expect("self conversation");
    app.nav = NavView::Settings;
    app.toast_msg = Some("Settings saved".into());

    let mut target = cpui::Offscreen::new(1024.0, 700.0, 1.0).unwrap();
    let mut ctx = cpui::Context::new(dsh_theme_scaled(false, DshAccent::Mist, FontScale::Standard));
    ctx.input
        .dropped
        .push(std::path::PathBuf::from("/tmp/should_not_send.txt"));
    let out = ctx.frame(&mut target, &mut app);
    assert!(out.wake.is_some());
    assert_eq!(
        app.active_toast.as_ref().map(|(m, _)| m.as_str()),
        Some("Settings saved")
    );
    // File dropped while on Settings view must NOT be sent to hidden active_conv.
    assert!(app
        .client
        .list_messages(conv_id, None, 10)
        .unwrap()
        .is_empty());
    app.client.shutdown();
}
