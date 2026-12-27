//! Floating Mist Glass global toast capsule overlay for Desktop.
//! Mirrors Android `BlinkFloatingToast` and iOS `BlinkToastView` (bottom-centered,
//! compact auto-fitted width, semantic tone icon badge, click-to-dismiss).

use crate::icons::{self, BlinkIcon};
use crate::theme::DshPalette;
use cpui::{Color, CursorIcon, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToastTone {
    Info,
    Success,
    Warning,
    Error,
}

const ERROR_KEYWORDS: &[&str] = &[
    "失败", "错误", "无效", "无法", "fail", "error", "invalid", "unable", "expired", "失敗",
    "エラー", "無効", "실패", "오류", "유효하지",
];

const WARNING_KEYWORDS: &[&str] = &[
    "为空", "没有", "无可", "取消", "拒绝", "请先", "empty", "nothing", "cancel", "declined",
    "unavailable", "select ", "空です", "ありません", "キャンセル", "拒否", "비어", "없습니다",
    "취소", "거절",
];

const SUCCESS_KEYWORDS: &[&str] = &[
    "已", "成功", "完成", "保存", "copied", "sent", "saved", "verified", "synced", "created",
    "deleted", "removed", "cleaned", "pinned", "unpinned", "forwarded", "pushed", "left",
    "rotated", "submitted", "added", "updated", "started", "enabled", "disabled", "up to date",
    "完了", "コピー", "送信", "保存", "作成", "削除", "しました", "했습니다", "완료", "복사",
    "전송",
];

pub(crate) fn classify_toast_tone(msg: &str) -> ToastTone {
    let lower = msg.to_lowercase();
    if ERROR_KEYWORDS.iter().any(|k| lower.contains(k)) {
        ToastTone::Error
    } else if WARNING_KEYWORDS.iter().any(|k| lower.contains(k)) {
        ToastTone::Warning
    } else if SUCCESS_KEYWORDS.iter().any(|k| lower.contains(k)) {
        ToastTone::Success
    } else {
        ToastTone::Info
    }
}

/// Estimates a compact capsule width (in logical px) from display text width so short toasts
/// stay sleek and never stretch into an empty wide bar.
pub(crate) fn estimate_toast_pill_width(msg: &str, win_w: f32) -> f32 {
    let text_w: f32 = msg
        .chars()
        .map(|ch| {
            if ch.is_ascii() {
                if ch.is_ascii_uppercase() || ch == 'W' || ch == 'M' {
                    8.2
                } else {
                    7.2
                }
            } else {
                13.2
            }
        })
        .sum();
    // 20px tone badge + 8px gap + text + 8px gap + 20px close icon + 24px horizontal padding + 2px slack
    let natural = text_w + 82.0;
    let max_w = (win_w - 48.0).clamp(160.0, 420.0);
    natural.clamp(160.0, max_w)
}

/// Computes the `(x, y, width)` placement of the bottom-centered Mist Glass toast pill.
pub(crate) fn toast_pill_rect(
    msg: &str,
    win_w: f32,
    win_h: f32,
    min_top_y: f32,
    bottom_margin: f32,
) -> (f32, f32, f32) {
    const PILL_ESTIMATED_H: f32 = 40.0;
    let pill_w = estimate_toast_pill_width(msg, win_w);
    let x = ((win_w - pill_w) * 0.5).max(16.0);
    let y = (win_h - bottom_margin - PILL_ESTIMATED_H).max(min_top_y);
    (x, y, pill_w)
}

/// Root-level Floating Mist Glass capsule toast rendered above all views and modal dialogs.
pub(crate) fn render_global_toast(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    msg: &str,
    close_tip: &str,
    min_top_y: f32,
    bottom_margin: f32,
) -> bool {
    let (win_w, win_h) = ui.window_size();
    let (x, y, pill_w) = toast_pill_rect(msg, win_w, win_h, min_top_y, bottom_margin);
    let dark = pal.is_dark();
    let tone = classify_toast_tone(msg);
    let accent: Color = match tone {
        ToastTone::Error => pal.error,
        ToastTone::Warning => pal.warning,
        ToastTone::Success => pal.success,
        ToastTone::Info => pal.primary,
    };
    let border_col = if dark {
        pal.glass_border
    } else {
        pal.outline_variant
    };

    let mut dismissed = false;
    ui.overlay(cpui::Place::At(x, y))
        .w(pill_w)
        .px(12)
        .py(8)
        .rounded_full()
        .bg_gradient(pal.glass_gradient())
        .border(0.75, border_col)
        .shadow(16, 6, pal.glass_shadow)
        .children(|ui| {
            let (_, row_resp) = ui
                .row()
                .w_fill()
                .gap(8)
                .items_center()
                .children_with_response(|ui| {
                    ui.column()
                        .w(20)
                        .h(20)
                        .rounded_full()
                        .bg(pal.badge_bg(accent, dark))
                        .items_center()
                        .justify_center()
                        .children(|ui| match tone {
                            ToastTone::Success => icons::draw(ui, BlinkIcon::Check, 12.0, accent),
                            ToastTone::Warning | ToastTone::Error => {
                                icons::draw(ui, BlinkIcon::CircleAlert, 12.0, accent)
                            }
                            ToastTone::Info => {
                                ui.column()
                                    .w(7)
                                    .h(7)
                                    .rounded_full()
                                    .bg(accent)
                                    .children(|_| {});
                            }
                        });

                    ui.column().w_fill().min_w(0).justify_center().children(|ui| {
                        ui.text(msg)
                            .w_fill()
                            .truncate()
                            .tooltip(msg)
                            .text_size(12.5)
                            .line_height(16.0)
                            .font_medium()
                            .text_color(pal.on_surface);
                    });

                    let (_, close_resp) = ui
                        .column()
                        .w(20)
                        .h(20)
                        .rounded_full()
                        .bg(pal.control_track(dark))
                        .items_center()
                        .justify_center()
                        .children_with_response(|ui| {
                            icons::draw(ui, BlinkIcon::X, 11.0, pal.on_surface_variant);
                        });
                    if close_resp.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                        ui.tooltip(&close_resp, close_tip);
                    }
                    if close_resp.clicked() {
                        dismissed = true;
                    }
                });
            if row_resp.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if row_resp.clicked() {
                dismissed = true;
            }
        });
    dismissed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_toast_tone_handles_all_locales() {
        assert_eq!(classify_toast_tone("已发送剪贴板内容"), ToastTone::Success);
        assert_eq!(classify_toast_tone("Clipboard sent"), ToastTone::Success);
        assert_eq!(classify_toast_tone("当前系统剪贴板为空"), ToastTone::Warning);
        assert_eq!(classify_toast_tone("更新失败：网络不可用"), ToastTone::Error);
        assert_eq!(classify_toast_tone("BlinkIM v0.2.2"), ToastTone::Info);
    }

    #[test]
    fn toast_pill_is_compact_and_bottom_centered() {
        let (x, y, w) = toast_pill_rect("已发送剪贴板内容", 1240.0, 780.0, 48.0, 88.0);
        assert!(
            (160.0..=240.0).contains(&w),
            "short CJK toast should stay compact, got {w}"
        );
        assert!((x - (1240.0 - w) * 0.5).abs() < 0.5);
        assert!((y - (780.0 - 88.0 - 40.0)).abs() < 0.5);
        // Never overlaps the top chat header (~40..108) or bottom composer (~714..780)
        assert!(y > 120.0 && y + 40.0 < 710.0);
    }
}
