use super::helpers::{BubbleCtx, FileDlState};
use crate::state::{BlinkApp, UiActions};
use crate::theme::{dsh_theme, DshAccent, DshPalette};
use blink_core::{DeliveryState, DeviceId, MessageId};
use blink_sdk::BlinkConfig;
use cpui::{Color, Context, Offscreen, Rect, Response, Ui};

fn test_app() -> BlinkApp {
    let cfg = BlinkConfig {
        data_dir: ":memory:".into(),
        enable_lan_discovery: false,
        ..Default::default()
    };
    BlinkApp::initialize(cfg).expect("init BlinkApp")
}

fn make_ctx<'a>(pal: DshPalette, self_id: DeviceId, plain_text: &'a str) -> BubbleCtx<'a> {
    BubbleCtx {
        pal,
        self_id,
        has_reactions: false,
        file_ready: "Ready",
        file_preparing: "Preparing",
        file_paused: "Paused",
        file_eta_prefix: "ETA",
        dark_mode: true,
        is_self: false,
        is_group: false,
        show_inner_header: false,
        primary_label: "Peer",
        sender_color: pal.primary,
        r_tl: 12.0,
        r_tr: 12.0,
        r_br: 12.0,
        r_bl: 12.0,
        bubble_bg: pal.surface_container,
        bubble_border: pal.outline_variant,
        bubble_fg: pal.on_surface,
        meta_fg: pal.on_surface_variant,
        time_str: "22:08",
        time_color: pal.on_surface_variant.alpha(0.68),
        status_color: pal.on_surface_variant.alpha(0.68),
        reply_info: &None,
        reaction_pills: &[],
        msg_id: MessageId::new(),
        state: DeliveryState::Delivered,
        plain_text,
        image_click_preview: "Preview",
        action_open_file: "Open",
        action_download_file: "Download",
        action_cancel_download: "Cancel download",
        action_cancel_short: "Cancel",
        action_resume_download: "Resume",
        clip_snapshot: "Clipboard",
        clip_expand: "Expand",
        clip_collapse: "Collapse",
        clip_meta_lines: "lines",
        clip_meta_chars: "chars",
        clip_full_blob: "Full",
        action_write_clip: "Copy",
        mention_names: &[],
    }
}

struct FileBubbleHarness {
    app: BlinkApp,
    file_name: String,
    size_label: String,
    card_rect: Rect,
    name_rect: Rect,
}

impl cpui::App for FileBubbleHarness {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let pal = DshPalette::for_mode(true, DshAccent::Mist);
        let self_id = self.app.client.self_device_id();
        let ctx = make_ctx(pal, self_id, &self.file_name);
        let dl_args = (self_id, [1u8; 32], self.file_name.clone(), 612_659, 1, [2u8; 32]);
        let mut menu_targets: Vec<Response> = Vec::new();
        let mut act = UiActions::default();

        ui.column()
            .fill()
            .p(20)
            .bg(Color::hex(0x181A22))
            .items_start()
            .children(|ui| {
                self.app.render_file_card_bubble(
                    ui,
                    &ctx,
                    &self.file_name,
                    &self.size_label,
                    &FileDlState::NotDownloaded,
                    &dl_args,
                    &mut menu_targets,
                    &mut act,
                );
            });

        self.card_rect = menu_targets[0].rect();
        self.name_rect = menu_targets[1].rect();
    }
}

struct TextBubbleHarness {
    self_id: DeviceId,
    text: String,
    bubble_rect: Rect,
    text_rect: Rect,
}

impl cpui::App for TextBubbleHarness {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let pal = DshPalette::for_mode(true, DshAccent::Mist);
        let ctx = make_ctx(pal, self.self_id, &self.text);
        let mut menu_targets: Vec<Response> = Vec::new();
        let mut act = UiActions::default();

        ui.column()
            .fill()
            .p(20)
            .bg(Color::hex(0x181A22))
            .items_start()
            .children(|ui| {
                BlinkApp::render_text_bubble(ui, &ctx, &mut menu_targets, &mut act);
            });

        self.bubble_rect = menu_targets[0].rect();
        self.text_rect = menu_targets[1].rect();
    }
}

#[test]
fn file_card_bubble_does_not_overflow_long_unbroken_filename() {
    let mut harness = FileBubbleHarness {
        app: test_app(),
        file_name: "Screenshot_2026-12-22-19-03-52-399_com.android.chrome.jpg".into(),
        size_label: "598.3 KB".into(),
        card_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
        name_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
    };
    let mut target = Offscreen::new(900.0, 260.0, 1.0).unwrap();
    let mut ctx = Context::new(dsh_theme(true, DshAccent::Mist));
    for _ in 0..3 {
        ctx.frame(&mut target, &mut harness);
    }
    let snap = target.snapshot();

    assert!(
        harness.card_rect.w <= 420.5,
        "card exceeded max_w(420): {:?}",
        harness.card_rect
    );
    assert!(
        harness.card_rect.h >= 60.0,
        "card height collapsed unexpectedly: {:?}",
        harness.card_rect
    );
    assert!(
        harness.name_rect.right() <= harness.card_rect.right() - 10.0,
        "filename overflowed card: name={:?}, card={:?}",
        harness.name_rect,
        harness.card_rect
    );

    // Verify no pixels (text or Download pill) are painted past the card's right or bottom edges.
    let w = snap.width as usize;
    let h = snap.height as usize;
    let bg = snap.pixels[0];
    let check_x_start = (harness.card_rect.right().ceil() as usize + 2).min(w);
    let check_y_start = (harness.card_rect.bottom().ceil() as usize + 2).min(h);
    let mut leaked_pixels = 0usize;
    for y in 0..h {
        for x in 0..w {
            if (x >= check_x_start || y >= check_y_start) && snap.pixels[y * w + x] != bg {
                leaked_pixels += 1;
            }
        }
    }
    assert_eq!(
        leaked_pixels, 0,
        "file bubble painted {leaked_pixels} pixels outside card {:?} (name={:?})",
        harness.card_rect, harness.name_rect
    );
    harness.app.client.shutdown();
}

#[test]
fn file_card_bubble_stays_compact_for_short_filename() {
    let mut harness = FileBubbleHarness {
        app: test_app(),
        file_name: "notes.txt".into(),
        size_label: "1.2 KB".into(),
        card_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
        name_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
    };
    let mut target = Offscreen::new(900.0, 260.0, 1.0).unwrap();
    let mut ctx = Context::new(dsh_theme(true, DshAccent::Mist));
    for _ in 0..3 {
        ctx.frame(&mut target, &mut harness);
    }
    assert!(
        harness.card_rect.w >= 279.5 && harness.card_rect.w <= 290.0,
        "expected compact min_w(280) card, got {:?}",
        harness.card_rect
    );
    assert!(
        harness.card_rect.h >= 60.0,
        "short file card height collapsed: {:?}",
        harness.card_rect
    );
    harness.app.client.shutdown();
}

#[test]
fn text_bubble_does_not_overflow_long_unbroken_token() {
    let app = test_app();
    let mut harness = TextBubbleHarness {
        self_id: app.client.self_device_id(),
        text: "https://example.com/Screenshot_2026-12-22-19-03-52-399_com.android.chrome.jpg?token=0123456789abcdef0123456789abcdef".into(),
        bubble_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
        text_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
    };
    let mut target = Offscreen::new(900.0, 260.0, 1.0).unwrap();
    let mut ctx = Context::new(dsh_theme(true, DshAccent::Mist));
    for _ in 0..3 {
        ctx.frame(&mut target, &mut harness);
    }

    assert!(
        harness.bubble_rect.w <= 460.5,
        "text bubble exceeded max_w(460): {:?}",
        harness.bubble_rect
    );
    assert!(
        harness.text_rect.right() <= harness.bubble_rect.right() - 10.0,
        "unbroken text overflowed bubble: text={:?}, bubble={:?}",
        harness.text_rect,
        harness.bubble_rect
    );
    app.client.shutdown();
}

#[test]
fn text_bubble_stays_compact_for_short_multiline_message() {
    let app = test_app();
    let mut harness = TextBubbleHarness {
        self_id: app.client.self_device_id(),
        text: "Hi\nthere".into(),
        bubble_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
        text_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
    };
    let mut target = Offscreen::new(900.0, 260.0, 1.0).unwrap();
    let mut ctx = Context::new(dsh_theme(true, DshAccent::Mist));
    for _ in 0..3 {
        ctx.frame(&mut target, &mut harness);
    }

    assert!(
        harness.bubble_rect.w < 160.0,
        "short multiline bubble unexpectedly stretched: {:?}",
        harness.bubble_rect
    );
    app.client.shutdown();
}

struct ClipboardBubbleHarness {
    app: BlinkApp,
    text: String,
    card_rect: Rect,
    text_rect: Rect,
}

impl cpui::App for ClipboardBubbleHarness {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let pal = DshPalette::for_mode(false, DshAccent::Mist);
        let self_id = self.app.client.self_device_id();
        let ctx = make_ctx(pal, self_id, &self.text);
        let mut menu_targets: Vec<Response> = Vec::new();
        let mut act = UiActions::default();

        ui.column()
            .fill()
            .p(20)
            .bg(Color::hex(0xEBF1F8))
            .items_start()
            .children(|ui| {
                self.app.render_clipboard_text_bubble(
                    ui,
                    &ctx,
                    &self.text,
                    &self.text,
                    false,
                    &None,
                    &mut menu_targets,
                    &mut act,
                );
            });

        self.card_rect = menu_targets[0].rect();
        self.text_rect = menu_targets[1].rect();
    }
}

#[test]
fn clipboard_card_bubble_matches_file_card_bounds_and_never_overflows() {
    let mut harness = ClipboardBubbleHarness {
        app: test_app(),
        text: "RZGPWUQCRE7E_VERY_LONG_UNBROKEN_TOKEN_0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ".into(),
        card_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
        text_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
    };
    let mut target = Offscreen::new(900.0, 300.0, 1.0).unwrap();
    let mut ctx = Context::new(dsh_theme(false, DshAccent::Mist));
    for _ in 0..3 {
        ctx.frame(&mut target, &mut harness);
    }
    let snap = target.snapshot();

    assert!(
        harness.card_rect.w >= 279.5 && harness.card_rect.w <= 420.5,
        "clipboard card outside unified [280, 420] bounds: {:?}",
        harness.card_rect
    );
    assert!(
        harness.text_rect.right() <= harness.card_rect.right() - 10.0,
        "clipboard text overflowed card: text={:?}, card={:?}",
        harness.text_rect,
        harness.card_rect
    );

    let w = snap.width as usize;
    let h = snap.height as usize;
    let bg = snap.pixels[0];
    let check_x_start = (harness.card_rect.right().ceil() as usize + 2).min(w);
    let check_y_start = (harness.card_rect.bottom().ceil() as usize + 2).min(h);
    let mut leaked_pixels = 0usize;
    for y in 0..h {
        for x in 0..w {
            if (x >= check_x_start || y >= check_y_start) && snap.pixels[y * w + x] != bg {
                leaked_pixels += 1;
            }
        }
    }
    assert_eq!(
        leaked_pixels, 0,
        "clipboard bubble painted {leaked_pixels} pixels outside card {:?}",
        harness.card_rect
    );
    harness.app.client.shutdown();
}

#[test]
fn markdown_text_bubble_renders_all_blocks_within_bounds() {
    let app = test_app();
    let md = concat!(
        "# Release v0.2.5\n",
        "Check **bold**, *italic*, ~~old~~, `cargo test`, and [docs](https://blinkim.local/docs).\n",
        "> Quoted note with **emphasis**\n",
        "- First bullet item\n",
        "2. Ordered item with very_long_unbroken_identifier_0123456789abcdef0123456789abcdef\n",
        "```rust\n",
        "fn main() { println!(\"hello\"); }\n",
        "```"
    );
    let mut harness = TextBubbleHarness {
        self_id: app.client.self_device_id(),
        text: md.into(),
        bubble_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
        text_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
    };
    let mut target = Offscreen::new(900.0, 520.0, 1.0).unwrap();
    let mut ctx = Context::new(dsh_theme(true, DshAccent::Mist));
    for _ in 0..3 {
        ctx.frame(&mut target, &mut harness);
    }

    assert!(
        harness.bubble_rect.w <= 460.5,
        "markdown bubble exceeded max_w(460): {:?}",
        harness.bubble_rect
    );
    assert!(
        harness.bubble_rect.h >= 120.0,
        "markdown bubble height collapsed: {:?}",
        harness.bubble_rect
    );
    assert!(
        harness.text_rect.right() <= harness.bubble_rect.right() - 10.0,
        "markdown content overflowed bubble: text={:?}, bubble={:?}",
        harness.text_rect,
        harness.bubble_rect
    );
    app.client.shutdown();
}

#[test]
fn clipboard_markdown_bubble_renders_within_bounds() {
    let mut harness = ClipboardBubbleHarness {
        app: test_app(),
        text: "## Clip Note\n- **item** `code`\n```sh\necho hi\n```".into(),
        card_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
        text_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
    };
    let mut target = Offscreen::new(900.0, 420.0, 1.0).unwrap();
    let mut ctx = Context::new(dsh_theme(false, DshAccent::Mist));
    for _ in 0..3 {
        ctx.frame(&mut target, &mut harness);
    }

    assert!(
        harness.card_rect.w >= 279.5 && harness.card_rect.w <= 420.5,
        "clipboard markdown card outside [280, 420] bounds: {:?}",
        harness.card_rect
    );
    assert!(
        harness.text_rect.right() <= harness.card_rect.right() - 10.0,
        "clipboard markdown overflowed card: text={:?}, card={:?}",
        harness.text_rect,
        harness.card_rect
    );
    harness.app.client.shutdown();
}
