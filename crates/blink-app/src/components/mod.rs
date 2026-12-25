//! Reusable Mist Glass UI controls for BlinkIM Desktop.

use crate::theme::{typo, DshPalette};
use cpui::{Color, CursorIcon, Ui};

/// Circular selection indicator matching iOS `BlinkCheckCircle` and Android `SelectionCheckIndicator`.
pub(crate) fn check_circle(ui: &mut Ui<'_>, checked: bool, pal: DshPalette) {
    let dark = pal.is_dark();
    if checked {
        ui.row()
            .w(20)
            .h(20)
            .rounded_full()
            .bg(pal.primary)
            .items_center()
            .justify_center()
            .children(|ui| {
                crate::icons::draw(ui, crate::icons::BlinkIcon::Check, 12.0, pal.on_primary);
            });
    } else {
        ui.row()
            .w(20)
            .h(20)
            .rounded_full()
            .bg(pal.surface.alpha(0.0))
            .border(1.5, pal.outline(dark))
            .children(|_| {});
    }
}

/// Soft neutral capsule pill button (`control_track` + subtle hairline) matching iOS `BlinkTonalButtonStyle`.
pub(crate) fn tonal_pill_button(
    ui: &mut Ui<'_>,
    label: &str,
    icon: Option<crate::icons::BlinkIcon>,
    pal: DshPalette,
    tint: Option<Color>,
    full_width: bool,
) -> bool {
    tonal_pill_button_tip(ui, label, icon, pal, tint, full_width, None)
}

/// Tonal capsule pill button with an optional hover tooltip (used for symbol-only controls like `−`/`+`).
pub(crate) fn tonal_pill_button_tip(
    ui: &mut Ui<'_>,
    label: &str,
    icon: Option<crate::icons::BlinkIcon>,
    pal: DshPalette,
    tint: Option<Color>,
    full_width: bool,
    tooltip: Option<&str>,
) -> bool {
    let dark = pal.is_dark();
    let fg = tint.unwrap_or(pal.on_surface);
    let bg = pal.control_track(dark);
    let hover_bg = if dark {
        pal.surface_high.alpha(0.85)
    } else {
        Color::hex(0x1E232E).alpha(0.095)
    };
    let mut row = ui.row();
    if full_width {
        row = row.w_fill();
    }
    let (_, resp) = row
        .h(34)
        .px(14)
        .gap(6)
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(bg)
        .border(0.75, pal.subtle_border(dark))
        .hover(|s| s.bg(hover_bg))
        .children_with_response(|ui| {
            if let Some(ic) = icon {
                crate::icons::draw(ui, ic, 14.0, fg);
            }
            ui.text(label)
                .truncate()
                .text_size(typo::META)
                .font_medium()
                .text_color(fg);
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
        if let Some(tip) = tooltip {
            ui.tooltip(&resp, tip);
        }
    }
    resp.clicked()
}

/// Primary filled capsule pill button matching iOS `BlinkPrimaryButtonStyle`.
pub(crate) fn primary_pill_button(
    ui: &mut Ui<'_>,
    label: &str,
    icon: Option<crate::icons::BlinkIcon>,
    pal: DshPalette,
    enabled: bool,
    full_width: bool,
) -> bool {
    let dark = pal.is_dark();
    let fg = if enabled {
        pal.on_primary
    } else {
        pal.on_surface_variant.alpha(0.5)
    };
    let bg = if enabled {
        pal.primary
    } else {
        pal.control_track(dark)
    };
    let hover_bg = if enabled { pal.primary.alpha(0.88) } else { bg };
    let mut row = ui.row();
    if full_width {
        row = row.w_fill();
    }
    let (_, resp) = row
        .h(34)
        .px(16)
        .gap(6)
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(bg)
        .hover(|s| s.bg(hover_bg))
        .children_with_response(|ui| {
            if let Some(ic) = icon {
                crate::icons::draw(ui, ic, 14.0, fg);
            }
            ui.text(label)
                .truncate()
                .text_size(typo::META)
                .font_medium()
                .text_color(fg);
        });
    if enabled && resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    enabled && resp.clicked()
}

/// Destructive filled capsule pill button matching iOS `BlinkDestructiveButtonStyle`.
pub(crate) fn destructive_pill_button(
    ui: &mut Ui<'_>,
    label: &str,
    icon: Option<crate::icons::BlinkIcon>,
    pal: DshPalette,
    full_width: bool,
) -> bool {
    let dark = pal.is_dark();
    let fg = pal.on_error(dark);
    let mut row = ui.row();
    if full_width {
        row = row.w_fill();
    }
    let (_, resp) = row
        .h(34)
        .px(16)
        .gap(6)
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(pal.error)
        .hover(|s| s.bg(pal.error.alpha(0.88)))
        .children_with_response(|ui| {
            if let Some(ic) = icon {
                crate::icons::draw(ui, ic, 14.0, fg);
            }
            ui.text(label)
                .truncate()
                .text_size(typo::META)
                .font_medium()
                .text_color(fg);
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

/// Single option pill inside a `control_track` segmented control bar.
pub(crate) fn segmented_option(
    ui: &mut Ui<'_>,
    label: &str,
    active: bool,
    pal: DshPalette,
) -> bool {
    let dark = pal.is_dark();
    let bg = if active {
        if dark {
            pal.surface_high
        } else {
            Color::hex(0xFFFFFF)
        }
    } else {
        pal.surface.alpha(0.0)
    };
    let fg = if active {
        pal.primary
    } else {
        pal.on_surface_variant
    };
    let border = if active {
        pal.subtle_border(dark)
    } else {
        pal.surface.alpha(0.0)
    };
    let (_, resp) = ui
        .row()
        .fill()
        .min_w(0)
        .h(30)
        .px(6)
        .items_center()
        .justify_center()
        .rounded(9)
        .bg(bg)
        .border(0.5, border)
        .hover(|s| {
            s.bg(if active {
                bg
            } else {
                pal.surface_high.alpha(0.45)
            })
        })
        .children_with_response(|ui| {
            ui.text(label)
                .truncate()
                .text_size(typo::META)
                .font_medium()
                .text_color(fg);
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

/// Borderless semantic capsule status badge matching iOS `BlinkStatusPill`.
pub(crate) fn status_badge(ui: &mut Ui<'_>, label: &str, fg: Color, bg: Color) {
    ui.row()
        .px(9)
        .py(3)
        .rounded_full()
        .bg(bg)
        .items_center()
        .children(|ui| {
            ui.text(label)
                .text_size(typo::BADGE)
                .font_medium()
                .text_color(fg);
        });
}

/// Thumb fill color for `toggle_switch`, preserving WCAG contrast in both light and dark modes.
pub(crate) fn toggle_switch_thumb_color(checked: bool, pal: DshPalette) -> Color {
    if checked {
        pal.on_primary
    } else if pal.is_dark() {
        pal.on_surface
    } else {
        Color::hex(0xFFFFFF)
    }
}

/// Capsule toggle switch matching iOS/Android `Switch`.
pub(crate) fn toggle_switch(ui: &mut Ui<'_>, checked: bool, pal: DshPalette) -> bool {
    let dark = pal.is_dark();
    let track_bg = if checked {
        pal.primary
    } else {
        pal.control_track(dark)
    };
    let track_border = if checked {
        pal.primary
    } else {
        pal.subtle_border(dark)
    };
    let thumb_bg = toggle_switch_thumb_color(checked, pal);
    let (_, resp) = ui
        .row()
        .w(42)
        .h(24)
        .p(2)
        .rounded_full()
        .bg(track_bg)
        .border(0.75, track_border)
        .items_center()
        .children_with_response(|ui| {
            if checked {
                ui.spacer();
            }
            ui.column()
                .w(18)
                .h(18)
                .rounded_full()
                .bg(thumb_bg)
                .shadow(4, 1, Color::hex(0x0B152D).alpha(if dark { 0.35 } else { 0.14 }))
                .children(|_| {});
            if !checked {
                ui.spacer();
            }
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

/// Root-level floating toast overlay rendered above all views and modal dialogs.
pub(crate) fn render_global_toast(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    msg: &str,
    close_tip: &str,
    top_y: f32,
) -> bool {
    let (win_w, _) = ui.window_size();
    let toast_w = (win_w - 48.0).clamp(240.0, 520.0);
    let x = ((win_w - toast_w) * 0.5).max(16.0);
    let mut dismissed = false;
    ui.overlay(cpui::Place::At(x, top_y))
        .w(toast_w)
        .px(14)
        .py(8)
        .rounded(14)
        .bg(pal.surface_high)
        .border(1, pal.glass_border)
        .shadow(18, 6, pal.glass_shadow)
        .children(|ui| {
            ui.row().w_fill().gap(8).items_center().children(|ui| {
                ui.column().fill().min_w(0).children(|ui| {
                    ui.text(msg)
                        .truncate()
                        .tooltip(msg)
                        .text_size(12.5)
                        .font_medium()
                        .text_color(pal.on_surface);
                });
                if ui
                    .button("×")
                    .small()
                    .ghost()
                    .tooltip(close_tip)
                    .clicked()
                {
                    dismissed = true;
                }
            });
        });
    dismissed
}
