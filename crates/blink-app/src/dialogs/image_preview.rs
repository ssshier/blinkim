//! Dialog: Image Preview Lightbox Modal.

//! Modal dialogs: Global Command Palette (`Ctrl/Cmd+K`) and New Group / Manual QUIC Connect.

use crate::icons::{self, BlinkIcon};
use crate::state::{fit_image_size, BlinkApp, UiActions};
use crate::theme::{
    primary_pill_button, tonal_pill_button, tonal_pill_button_tip, DshPalette,
};
use cpui::{Rect, Shortcut, Ui};

fn render_preview_header(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    title: &str,
    dims: Option<(u32, u32)>,
) -> (Rect, Rect) {
    let mut title_rect = Rect::default();
    let mut dim_rect = Rect::default();
    ui.row().w_fill().min_w(0).items_center().gap(8).children(|ui| {
        icons::show(ui, BlinkIcon::Image, pal.primary);
        ui.column().fill().min_w(0).children(|ui| {
            title_rect = ui
                .text(title)
                .w_fill()
                .truncate()
                .tooltip(title)
                .font_semibold()
                .text_size(13)
                .response()
                .rect();
        });
        if let Some((sw, sh)) = dims {
            let (_, resp) = ui.row().children_with_response(|ui| {
                ui.text(format!("{sw}\u{00A0}×\u{00A0}{sh}"))
                    .mono()
                    .text_size(11)
                    .text_color(pal.on_surface_variant);
            });
            dim_rect = resp.rect();
        }
    });
    (title_rect, dim_rect)
}


impl BlinkApp {
    pub(super) fn render_image_preview_dialog(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        act: &mut UiActions,
    ) {
        // ================================================================
        // DIALOG 4: Image Preview Modal
        // ================================================================
        if let Some(preview) = act.open_image_preview.take() {
            self.preview_image = Some(preview);
            self.preview_zoom = 1.0;
            ui.open_dialog("image_preview_dialog");
        }
        let dialog_image_preview_title = self.i18n.t("dialog-image-preview-title");
        let action_copy_image = self.i18n.t("action-copy-image");
        let action_open_file = self.i18n.t("action-open-file");
        let action_close = self.i18n.t("action-close");
        let image_unavailable = self.i18n.t("image-unavailable");
        let image_zoom_in = self.i18n.t("image-zoom-in");
        let image_zoom_out = self.i18n.t("image-zoom-out");
        let image_zoom_reset = self.i18n.t("image-zoom-reset");

        ui.dialog("image_preview_dialog")
            .title(&dialog_image_preview_title)
            .children(|ui| {
                if let Some(preview) = self.preview_image.clone() {
                    if ui.shortcut_pressed(Shortcut::command('='))
                        || ui.shortcut_pressed(Shortcut::command('+'))
                    {
                        self.preview_zoom = step_zoom(self.preview_zoom, true);
                    } else if ui.shortcut_pressed(Shortcut::command('-')) {
                        self.preview_zoom = step_zoom(self.preview_zoom, false);
                    } else if ui.shortcut_pressed(Shortcut::command('0')) {
                        self.preview_zoom = 1.0;
                    }
                    let zoom = self.preview_zoom.clamp(0.5, 4.0);
                    let bmp = self.get_or_load_preview_bitmap(&preview.blake3_hash);
                    // cpui 0.3 caps a dialog at 512 logical pixels, including padding.
                    let (win_w, win_h) = ui.window_size();
                    let max_w = ((win_w - 32.0).min(512.0) - 5.0 * ui.theme().spacing - 20.0)
                        .max(120.0);
                    let max_h = (win_h - 212.0).clamp(48.0, 520.0);
                    ui.column().w_fill().gap(12).children(|ui| {
                        render_preview_header(
                            ui,
                            pal,
                            &preview.title,
                            bmp.as_ref().map(|b| b.size()),
                        );

                        let mut toggle_double_zoom = false;
                        ui.column()
                            .w_fill()
                            .p(8)
                            .items_center()
                            .justify_center()
                            .rounded(12)
                            .bg(pal.surface_container)
                            .border(1, pal.outline_variant)
                            .children(|ui| {
                                if let Some(ref b) = bmp {
                                    let (sw, sh) = b.size();
                                    let (base_w, base_h) = fit_image_size(sw, sh, max_w, max_h);
                                    let w = (base_w * zoom).round().max(1.0);
                                    let h = (base_h * zoom).round().max(1.0);
                                    if w > max_w + 1.0 || h > max_h + 1.0 {
                                        let view_w = max_w.min(w);
                                        let view_h = max_h.min(h);
                                        ui.scroll().w(view_w).h(view_h).children(|ui| {
                                            ui.scroll()
                                                .flex_row()
                                                .w(view_w)
                                                .h(h.max(view_h))
                                                .children(|ui| {
                                                    if ui
                                                        .image(b)
                                                        .size(w, h)
                                                        .alt(&preview.title)
                                                        .double_clicked()
                                                    {
                                                        toggle_double_zoom = true;
                                                    }
                                                });
                                        });
                                    } else if ui
                                        .image(b)
                                        .size(w, h)
                                        .alt(&preview.title)
                                        .double_clicked()
                                    {
                                        toggle_double_zoom = true;
                                    }
                                } else {
                                    ui.column().py(40).items_center().gap(6).children(|ui| {
                                        icons::show(ui, BlinkIcon::Image, pal.on_surface_variant);
                                        ui.text(&image_unavailable)
                                            .text_size(12)
                                            .text_color(pal.on_surface_variant);
                                    });
                                }
                            });
                        if toggle_double_zoom {
                            self.preview_zoom = if (zoom - 1.0).abs() < 0.05 { 2.0 } else { 1.0 };
                        }

                        ui.row().w_fill().gap(6).items_center().children(|ui| {
                            if bmp.is_some() {
                                if tonal_pill_button_tip(
                                    ui,
                                    "−",
                                    None,
                                    pal,
                                    if zoom <= 0.5 {
                                        Some(pal.on_surface_variant.alpha(0.4))
                                    } else {
                                        None
                                    },
                                    false,
                                    Some(&image_zoom_out),
                                ) && zoom > 0.5
                                {
                                    self.preview_zoom = step_zoom(zoom, false);
                                }
                                if ui
                                    .button(format!("{}%", (zoom * 100.0).round() as i32))
                                    .small()
                                    .ghost()
                                    .tooltip(&image_zoom_reset)
                                    .clicked()
                                {
                                    self.preview_zoom = 1.0;
                                }
                                if tonal_pill_button_tip(
                                    ui,
                                    "+",
                                    None,
                                    pal,
                                    if zoom >= 4.0 {
                                        Some(pal.on_surface_variant.alpha(0.4))
                                    } else {
                                        None
                                    },
                                    false,
                                    Some(&image_zoom_in),
                                ) && zoom < 4.0
                                {
                                    self.preview_zoom = step_zoom(zoom, true);
                                }
                                if primary_pill_button(
                                    ui,
                                    &action_copy_image,
                                    Some(BlinkIcon::Copy),
                                    pal,
                                    true,
                                    false,
                                ) {
                                    act.copy_image_blob = Some(preview.blake3_hash);
                                }
                            }
                            if let Some(lp) = preview.local_path.clone() {
                                if tonal_pill_button(
                                    ui,
                                    &action_open_file,
                                    Some(BlinkIcon::Folder),
                                    pal,
                                    None,
                                    false,
                                ) {
                                    act.open_path = Some(lp);
                                }
                            }
                            ui.spacer();
                            if tonal_pill_button(ui, &action_close, None, pal, None, false) {
                                self.clear_image_preview();
                                ui.close_dialog("image_preview_dialog");
                            }
                        });
                    });
                }
            });
        if ui.dialog_dismissed("image_preview_dialog") {
            self.clear_image_preview();
        }

    }
}

fn step_zoom(current: f32, zoom_in: bool) -> f32 {
    let step = if zoom_in {
        if current >= 2.0 { 0.5 } else { 0.25 }
    } else if current > 2.0 {
        0.5
    } else {
        0.25
    };
    let next = if zoom_in {
        current + step
    } else {
        current - step
    };
    ((next * 4.0).round() / 4.0).clamp(0.5, 4.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{dsh_theme_scaled, DshAccent, FontScale};
    use cpui::{Color, Context, Offscreen};

    struct HeaderHarness {
        title: String,
        dims: (u32, u32),
        title_rect: Rect,
        dim_rect: Rect,
    }

    impl cpui::App for HeaderHarness {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let pal = DshPalette::for_mode(false, DshAccent::Mist);
            ui.column()
                .w(460)
                .p(16)
                .bg(Color::hex(0xFFFFFF))
                .children(|ui| {
                    let (tr, dr) = render_preview_header(ui, pal, &self.title, Some(self.dims));
                    self.title_rect = tr;
                    self.dim_rect = dr;
                });
        }
    }

    #[test]
    fn preview_header_keeps_dimensions_on_single_line_with_long_filename() {
        let mut harness = HeaderHarness {
            title: "Screenshot_2026-12-25-12-28-25-543_dev.blinkim.android.png".into(),
            dims: (920, 2048),
            title_rect: Rect::default(),
            dim_rect: Rect::default(),
        };
        let mut ctx = Context::new(dsh_theme_scaled(false, DshAccent::Mist, FontScale::Standard));
        let mut target = Offscreen::new(500.0, 80.0, 1.0).unwrap();
        for _ in 0..3 {
            ctx.frame(&mut target, &mut harness);
        }
        assert!(
            harness.dim_rect.h > 8.0 && harness.dim_rect.h <= 20.0,
            "dimensions wrapped onto multiple lines: {:?}",
            harness.dim_rect
        );
        assert!(
            harness.dim_rect.w >= 55.0,
            "dimensions compressed unexpectedly: {:?}",
            harness.dim_rect
        );
        assert!(
            harness.title_rect.x + harness.title_rect.w <= harness.dim_rect.x + 0.5,
            "title {:?} overlapped dimensions {:?}",
            harness.title_rect,
            harness.dim_rect
        );
    }
}
