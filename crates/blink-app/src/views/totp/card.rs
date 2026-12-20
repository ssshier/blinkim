//! TOTP entry card rendering for desktop vault.

use crate::icons::{self, BlinkIcon};
use crate::state::{format_totp_code, BlinkApp, UiActions};
use crate::theme::DshPalette;
use blink_core::TotpCodeView;
use cpui::{CursorIcon, Ui};

pub(super) struct TotpCardLabels<'a> {
    pub copied_label: &'a str,
    pub next_prefix: &'a str,
    pub pin_tip: &'a str,
    pub unpin_tip: &'a str,
    pub edit_tip: &'a str,
    pub delete_tip: &'a str,
}

impl BlinkApp {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_totp_card(
        &self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        entry: &TotpCodeView,
        masked: bool,
        copied_id: Option<[u8; 16]>,
        labels: &TotpCardLabels<'_>,
        act: &mut UiActions,
    ) {
        let copied_label = labels.copied_label;
        let next_prefix = labels.next_prefix;
        let pin_tip = labels.pin_tip;
        let unpin_tip = labels.unpin_tip;
        let edit_tip = labels.edit_tip;
        let delete_tip = labels.delete_tip;
        let is_copied = copied_id == Some(entry.id);
        let display_title = if entry.issuer.is_empty() {
            entry.account.clone()
        } else {
            entry.issuer.clone()
        };
        let display_sub = if entry.issuer.is_empty() {
            entry.note.clone()
        } else if entry.note.is_empty() {
            entry.account.clone()
        } else if entry.account.is_empty() {
            entry.note.clone()
        } else {
            format!("{} · {}", entry.account, entry.note)
        };
        let monogram: String = display_title
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "T".to_string());
        let code_display = if masked {
            if entry.digits == 8 {
                "•••• ••••".to_string()
            } else {
                "••• •••".to_string()
            }
        } else {
            format_totp_code(&entry.code)
        };
        let next_display = if masked {
            if entry.digits == 8 {
                "•••• ••••".to_string()
            } else {
                "••• •••".to_string()
            }
        } else {
            format_totp_code(&entry.next_code)
        };
        let timer_color = if entry.remaining_secs <= 3 {
            pal.error
        } else if entry.remaining_secs <= 5 {
            pal.warning
        } else {
            pal.primary
        };
        let bar_w: f32 = 64.0;
        let fill_w = (bar_w
            * (entry.remaining_secs as f32 / entry.period.max(1) as f32))
            .clamp(2.0, bar_w);

        let mut next_clicked = false;
        let mut action_clicked = false;

        ui.row()
            .w_fill()
            .px(16)
            .py(14)
            .gap(14)
            .items_center()
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(
                1,
                if entry.pinned {
                    pal.primary.alpha(0.35)
                } else {
                    pal.glass_border
                },
            )
            .shadow(16, 4, pal.glass_shadow)
            .children(|ui| {
                // Left + center clickable copy region
                let (_, copy_resp) = ui
                    .row()
                    .fill()
                    .gap(14)
                    .items_center()
                    .children_with_response(|ui| {
                        ui.column()
                            .w(40)
                            .h(40)
                            .rounded(12)
                            .bg(pal.tint_soft(pal.is_dark()))
                            .items_center()
                            .justify_center()
                            .children(|ui| {
                                ui.text(&monogram)
                                    .text_size(16)
                                    .font_semibold()
                                    .text_color(pal.primary);
                            });

                        ui.column().fill().gap(2).children(|ui| {
                            ui.row().items_center().gap(6).children(|ui| {
                                ui.text(&display_title)
                                    .truncate()
                                    .text_size(14)
                                    .font_semibold();
                                if entry.pinned {
                                    icons::show(ui, BlinkIcon::Pin, pal.primary);
                                }
                            });
                            if !display_sub.is_empty() {
                                ui.text(&display_sub)
                                    .truncate()
                                    .text_size(12)
                                    .text_color(pal.on_surface_variant);
                            }
                        });

                        ui.column().items_end().gap(3).children(|ui| {
                            ui.row().items_center().gap(8).children(|ui| {
                                ui.text(&code_display)
                                    .mono()
                                    .tabular_nums(true)
                                    .text_size(24)
                                    .font_semibold()
                                    .text_color(if is_copied {
                                        pal.success
                                    } else if entry.remaining_secs <= 5 {
                                        timer_color
                                    } else {
                                        pal.on_surface
                                    });
                                if is_copied {
                                    ui.text(copied_label)
                                        .text_size(11)
                                        .font_semibold()
                                        .text_color(pal.success);
                                }
                            });
                            ui.row().items_center().gap(8).children(|ui| {
                                ui.row()
                                    .w(bar_w)
                                    .h(4)
                                    .rounded(2)
                                    .bg(pal.surface_container)
                                    .children(|ui| {
                                        ui.column()
                                            .w(fill_w)
                                            .h(4)
                                            .rounded(2)
                                            .bg(timer_color)
                                            .children(|_| {});
                                    });
                                ui.text(format!("{}s", entry.remaining_secs))
                                    .mono()
                                    .tabular_nums(true)
                                    .text_size(11)
                                    .text_color(timer_color);
                            });
                        });
                    });
                if copy_resp.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }

                if entry.remaining_secs <= 5 {
                    let (_, next_resp) = ui
                        .row()
                        .px(8)
                        .py(4)
                        .gap(4)
                        .rounded(10)
                        .bg(pal.surface_container)
                        .border(1, pal.outline_variant)
                        .items_center()
                        .children_with_response(|ui| {
                            ui.text(next_prefix)
                                .text_size(10)
                                .text_color(pal.on_surface_variant);
                            ui.text(&next_display)
                                .mono()
                                .tabular_nums(true)
                                .text_size(12)
                                .text_color(pal.on_surface);
                        });
                    if next_resp.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if next_resp.clicked() {
                        next_clicked = true;
                        act.copy_totp_code = Some((entry.id, entry.next_code.clone()));
                    }
                }

                ui.row().items_center().gap(4).children(|ui| {
                    let pin_color = if entry.pinned {
                        pal.primary
                    } else {
                        pal.on_surface_variant
                    };
                    if ui
                        .button("")
                        .icon(&icons::bmp(BlinkIcon::Pin, pin_color))
                        .icon_only()
                        .small()
                        .ghost()
                        .tooltip(if entry.pinned {
                            unpin_tip
                        } else {
                            pin_tip
                        })
                        .clicked()
                    {
                        action_clicked = true;
                        act.toggle_pin_totp = Some((entry.id, !entry.pinned));
                    }
                    if ui
                        .button("")
                        .icon(&icons::bmp(
                            BlinkIcon::SquarePen,
                            pal.on_surface_variant,
                        ))
                        .icon_only()
                        .small()
                        .ghost()
                        .tooltip(edit_tip)
                        .clicked()
                    {
                        action_clicked = true;
                        act.open_totp_edit = Some(entry.id);
                    }
                    if ui
                        .button("")
                        .icon(&icons::bmp(BlinkIcon::Trash2, pal.on_surface_variant))
                        .icon_only()
                        .small()
                        .ghost()
                        .tooltip(delete_tip)
                        .clicked()
                    {
                        action_clicked = true;
                        act.open_totp_delete = Some((entry.id, display_title.clone()));
                    }
                });

                if copy_resp.clicked() && !next_clicked && !action_clicked {
                    act.copy_totp_code = Some((entry.id, entry.code.clone()));
                }
            });
    }
}
