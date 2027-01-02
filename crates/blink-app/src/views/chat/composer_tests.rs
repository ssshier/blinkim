use super::*;
use crate::theme::{dsh_theme, DshAccent};
use blink_sdk::BlinkConfig;
use cpui::{Color, Context, Offscreen};
use std::path::PathBuf;

struct ChipHarness {
    attachments: Vec<PendingAttachment>,
    metrics: Vec<StagedChipMetrics>,
    tray_rect: Rect,
}

impl cpui::App for ChipHarness {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let pal = DshPalette::for_mode(true, DshAccent::Mist);
        self.metrics.clear();
        ui.column()
            .fill()
            .p(16)
            .bg(Color::hex(0x181A22))
            .children(|ui| {
                let (_, tray_resp) = ui
                    .scroll()
                    .flex_row()
                    .w_fill()
                    .h(52)
                    .px(10)
                    .py(6)
                    .gap(8)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.glass_border)
                    .children_with_response(|ui| {
                        for att in &self.attachments {
                            self.metrics.push(render_staged_attachment_chip(
                                ui,
                                pal,
                                att,
                                "Remove attachment",
                            ));
                        }
                    });
                self.tray_rect = tray_resp.rect();
            });
    }
}

fn run_harness(attachments: Vec<PendingAttachment>) -> ChipHarness {
    let mut harness = ChipHarness {
        attachments,
        metrics: Vec::new(),
        tray_rect: Rect::default(),
    };
    let mut ctx = Context::new(dsh_theme(true, DshAccent::Mist));
    let mut target = Offscreen::new(900.0, 120.0, 1.0).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut harness);
    }
    harness
}

#[test]
fn staged_attachment_chip_keeps_size_and_remove_button_unclipped() {
    let harness = run_harness(vec![
        PendingAttachment {
            path: PathBuf::from("/tmp/BOSAGENT-Avatars-Small-Eyes.zip"),
            name: "BOSAGENT-Avatars-Small-Eyes.zip".into(),
            size_bytes: 14_889_779,
            is_image: false,
        },
        PendingAttachment {
            path: PathBuf::from("/tmp/long.tar.gz"),
            name: "extremely_long_unbroken_archive_name_for_overflow_regression_check_2026.tar.gz"
                .into(),
            size_bytes: 128_450_560,
            is_image: false,
        },
        PendingAttachment {
            path: PathBuf::from("/tmp/third.pdf"),
            name: "quarterly-architecture-review-deck-final-v3.pdf".into(),
            size_bytes: 6_291_456,
            is_image: false,
        },
        PendingAttachment {
            path: PathBuf::from("/tmp/fourth.png"),
            name: "screenshot-high-res.png".into(),
            size_bytes: 2_621_440,
            is_image: true,
        },
    ]);
    assert_eq!(harness.metrics.len(), 4);
    for (i, m) in harness.metrics.iter().enumerate() {
        assert!(
            m.name.w <= STAGED_NAME_MAX_W + 1.0,
            "chip {i}: name width {:.1} exceeded cap {:.1}",
            m.name.w,
            STAGED_NAME_MAX_W
        );
        assert!(
            m.size.w > 24.0 && m.size.x >= m.name.x + m.name.w,
            "chip {i}: size {:?} overlaps name {:?}",
            m.size,
            m.name
        );
        assert!(
            m.close.w >= 18.0 && m.close.h >= 18.0 && m.close.x >= m.size.x + m.size.w,
            "chip {i}: close button {:?} missing or overlaps size {:?}",
            m.close,
            m.size
        );
        assert!(
            m.close.x + m.close.w <= m.chip.x + m.chip.w + 0.5,
            "chip {i}: close button {:?} clipped past chip right edge {:?}",
            m.close,
            m.chip
        );
        assert!(
            m.chip.h <= harness.tray_rect.h,
            "chip {i}: chip height {:.1} exceeds tray height {:.1}",
            m.chip.h,
            harness.tray_rect.h
        );
    }
}

#[test]
fn remove_attachment_action_deletes_selected_file_and_clears_empty_tray() {
    let mut app = BlinkApp::initialize(BlinkConfig {
        data_dir: ":memory:".into(),
        enable_lan_discovery: false,
        ..Default::default()
    })
    .expect("init app");
    let cid = app.active_conv.expect("default SelfCluster conv");
    app.pending_attachments.insert(
        cid,
        vec![
            PendingAttachment {
                path: PathBuf::from("/tmp/a.zip"),
                name: "a.zip".into(),
                size_bytes: 1024,
                is_image: false,
            },
            PendingAttachment {
                path: PathBuf::from("/tmp/b.png"),
                name: "b.png".into(),
                size_bytes: 2048,
                is_image: true,
            },
        ],
    );

    let mut ctx = Context::new(dsh_theme(true, DshAccent::Mist));
    let mut target = Offscreen::new(320.0, 120.0, 1.0).unwrap();
    struct ApplyOnce {
        app: BlinkApp,
        remove: Option<(ConversationId, usize)>,
    }
    impl cpui::App for ApplyOnce {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            if let Some(pair) = self.remove.take() {
                let act = UiActions {
                    remove_attachment: Some(pair),
                    ..Default::default()
                };
                self.app.apply_actions(ui, act);
            }
        }
    }

    let mut h = ApplyOnce {
        app,
        remove: Some((cid, 0)),
    };
    ctx.frame(&mut target, &mut h);
    assert_eq!(h.app.pending_attachments[&cid].len(), 1);
    assert_eq!(h.app.pending_attachments[&cid][0].name, "b.png");

    h.remove = Some((cid, 0));
    ctx.frame(&mut target, &mut h);
    assert!(!h.app.pending_attachments.contains_key(&cid));
}

#[test]
fn multiline_composer_handles_shift_enter_plain_enter_and_shift_paste() {
    struct ComposerHarness {
        app: BlinkApp,
        sends: usize,
        pastes: Vec<bool>,
    }
    impl cpui::App for ComposerHarness {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let pal = DshPalette::for_mode(false, DshAccent::Mist);
            let mut act = UiActions::default();
            ui.column().fill().children(|ui| {
                self.app
                    .render_chat_composer(ui, pal, "Self", ("att", None), &mut act);
            });
            if act.trigger_send {
                self.sends += 1;
            }
            if let Some(p) = act.handle_composer_paste {
                self.pastes.push(p.shift_held);
            }
        }
    }
    let app = BlinkApp::initialize(BlinkConfig {
        data_dir: ":memory:".into(),
        enable_lan_discovery: false,
        ..Default::default()
    })
    .expect("init app");
    let mut h = ComposerHarness {
        app,
        sends: 0,
        pastes: Vec::new(),
    };
    let mut ctx = Context::new(dsh_theme(false, DshAccent::Mist));
    let mut target = Offscreen::new(640.0, 120.0, 1.0).unwrap();
    ctx.frame(&mut target, &mut h);
    // Click inside the composer text input to focus it.
    ctx.input.pointer = Some((320.0, 26.0));
    ctx.input.pressed = true;
    ctx.frame(&mut target, &mut h);
    ctx.input.pointer = Some((320.0, 26.0));
    ctx.input.released = true;
    ctx.frame(&mut target, &mut h);

    h.app.composer_text = "line1".into();
    ctx.input.push_shortcut(Shortcut::new(Key::Enter).shift());
    ctx.frame(&mut target, &mut h);
    assert_eq!(h.sends, 0, "Shift+Enter must not send");
    assert!(
        h.app.composer_text.contains('\n'),
        "Shift+Enter must insert newline"
    );

    let before_send = h.app.composer_text.clone();
    ctx.input.push_shortcut(Shortcut::new(Key::Enter));
    ctx.frame(&mut target, &mut h);
    assert_eq!(h.sends, 1, "plain Enter must send");
    assert_eq!(
        h.app.composer_text, before_send,
        "plain Enter must undo newline"
    );

    ctx.input.push_shortcut(Shortcut::command('v').shift());
    ctx.input.text.push_str("plain");
    ctx.frame(&mut target, &mut h);
    assert_eq!(h.pastes, vec![true]);

    ctx.input.push_shortcut(Shortcut::command('v'));
    ctx.input.text.push_str("rich");
    ctx.frame(&mut target, &mut h);
    assert_eq!(h.pastes, vec![true, false]);
}
