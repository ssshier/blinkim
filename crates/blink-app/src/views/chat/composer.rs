//! ZONE 3 Composer: Pending clipboard confirm, reply bar, staged attachments, and message input.

use super::helpers::clipboard_send_button;
use crate::icons::{self, BlinkIcon};
use crate::state::{
    file_type_icon_kind, format_bytes, BlinkApp, ComposerPasteAction, PendingAttachment, UiActions,
};
use crate::theme::DshPalette;
use blink_core::ConversationId;
use cpui::{FileDialog, Key, Rect, Shortcut, Ui};

const STAGED_NAME_MAX_W: f32 = 200.0;

struct StagedChipMetrics {
    #[allow(dead_code)]
    chip: Rect,
    #[allow(dead_code)]
    name: Rect,
    #[allow(dead_code)]
    size: Rect,
    #[allow(dead_code)]
    close: Rect,
    remove_clicked: bool,
}

fn render_staged_attachment_chip(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    att: &PendingAttachment,
    remove_tip: &str,
) -> StagedChipMetrics {
    let icon = if att.is_image {
        BlinkIcon::Image
    } else {
        match file_type_icon_kind(&att.name) {
            "archive" => BlinkIcon::FileArchive,
            "code" => BlinkIcon::FileCode,
            "text" => BlinkIcon::FileText,
            _ => BlinkIcon::File,
        }
    };
    let mut name_rect = Rect::default();
    let mut size_rect = Rect::default();
    let mut close_rect = Rect::default();
    let mut remove_clicked = false;

    let (_, chip_resp) = ui
        .row()
        .pl(10)
        .pr(6)
        .py(4)
        .gap(6)
        .items_center()
        .rounded_full()
        .bg(pal.surface_high)
        .border(1, pal.outline_variant)
        .children_with_response(|ui| {
            icons::draw(ui, icon, 14.0, pal.primary);
            ui.column().max_w(STAGED_NAME_MAX_W).min_w(0).children(|ui| {
                name_rect = ui
                    .text(&att.name)
                    .truncate()
                    .tooltip(&att.name)
                    .text_size(12)
                    .font_medium()
                    .text_color(pal.on_surface)
                    .response()
                    .rect();
            });
            let (_, size_resp) = ui.row().children_with_response(|ui| {
                ui.text(format_bytes(att.size_bytes))
                    .mono()
                    .text_size(10.5)
                    .text_color(pal.on_surface_variant);
            });
            size_rect = size_resp.rect();
            let close_resp = ui
                .button("")
                .icon(&icons::bmp(BlinkIcon::X, pal.on_surface_variant))
                .icon_only()
                .small()
                .ghost()
                .tooltip(remove_tip)
                .response();
            close_rect = close_resp.rect();
            remove_clicked = close_resp.clicked();
        });

    StagedChipMetrics {
        chip: chip_resp.rect(),
        name: name_rect,
        size: size_rect,
        close: close_rect,
        remove_clicked,
    }
}

impl BlinkApp {
    pub(super) fn render_chat_composer(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        header_title: &str,
        attachment_dialog: (&'static str, Option<ConversationId>),
        act: &mut UiActions,
    ) {
        let action_cancel = self.i18n.t("action-cancel");
        let reply_prefix = self.i18n.t("reply-prefix");
        let attach_tip = self.i18n.t("attach-tip");
        let remove_attachment_tip = self.i18n.t("action-remove-attachment");
        let clip_push_tip = self.i18n.t("clip-push-tip");
        let composer_placeholder = self.i18n.t("composer-placeholder");
        let send_tip = self.i18n.t("send-tip");

        if let Some(cid) = self.pending_clip.filter(|id| Some(*id) == self.active_conv) {
            ui.row().w_fill().gap(8).items_center().children(|ui| {
                ui.text(format!(
                    "{} {header_title}",
                    self.i18n.t("clip-confirm-target")
                ))
                .truncate()
                .text_size(13)
                .text_color(pal.on_surface);
                ui.spacer();
                if ui.button(&action_cancel).small().ghost().clicked() {
                    self.pending_clip = None;
                }
                if ui
                    .button(self.i18n.t("action-push-clip"))
                    .small()
                    .primary()
                    .clicked()
                {
                    act.send_clip = Some(cid);
                }
            });
        }
        if let Some((_, snippet)) = self.reply_to.clone() {
            ui.row()
                .w_fill()
                .overflow_hidden()
                .px(14)
                .py(6)
                .gap(8)
                .items_center()
                .rounded(12)
                .bg(pal.surface_low)
                .border(1, pal.glass_border)
                .children(|ui| {
                    ui.text(format!("{reply_prefix} {snippet}"))
                        .truncate()
                        .text_size(12)
                        .text_color(pal.on_surface);
                    ui.spacer();
                    if ui.button(&action_cancel).small().ghost().clicked() {
                        self.reply_to = None;
                    }
                });
        }

        if let Some((cid, attachments)) = self
            .active_conv
            .and_then(|cid| self.pending_attachments.get_key_value(&cid))
        {
            ui.scroll()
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
                .children(|ui| {
                    for (idx, att) in attachments.iter().enumerate() {
                        let m = render_staged_attachment_chip(ui, pal, att, &remove_attachment_tip);
                        if m.remove_clicked {
                            act.remove_attachment = Some((*cid, idx));
                        }
                    }
                });
        }

        ui.row()
            .w_fill()
            .p(8)
            .gap(8)
            .items_center()
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                if ui
                    .button("")
                    .icon(&icons::bmp(BlinkIcon::Paperclip, pal.on_surface))
                    .icon_only()
                    .ghost()
                    .disabled(self.active_conv.is_none())
                    .tooltip(&attach_tip)
                    .clicked()
                {
                    ui.show_file_dialog(
                        attachment_dialog,
                        FileDialog::open_files().title(&attach_tip),
                    );
                }

                if clipboard_send_button(ui, pal, &clip_push_tip, self.active_conv.is_some()) {
                    act.send_clip = self.active_conv;
                }

                let prev_composer = self.composer_text.clone();
                let input_resp = ui
                    .text_input(&mut self.composer_text)
                    .placeholder(&composer_placeholder)
                    .w_fill()
                    .response();
                let composer_changed = self.composer_text != prev_composer;
                if input_resp.pasted() {
                    let clip_image_png = ui.clipboard_image().map(|img| img.png().to_vec());
                    let clip_plain = ui.clipboard_text();
                    let shift_held = ui.shortcut_pressed(Shortcut::command('v').shift());
                    act.handle_composer_paste = Some(ComposerPasteAction {
                        prev_composer,
                        clip_image_png,
                        clip_plain,
                        shift_held,
                    });
                }
                if composer_changed {
                    self.sync_active_draft();
                    self.notify_typing_activity();
                }
                if ui.key_pressed_on(&input_resp, Key::Enter) {
                    act.trigger_send = true;
                }

                if ui
                    .button("")
                    .icon(&icons::bmp(BlinkIcon::ArrowUp, pal.on_primary))
                    .icon_only()
                    .primary()
                    .tooltip(&send_tip)
                    .clicked()
                {
                    act.trigger_send = true;
                }
            });
    }
}

#[cfg(test)]
mod tests {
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
}
