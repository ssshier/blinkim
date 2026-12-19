//! VIEW 4: 动态口令 (TOTP, RFC 6238) — 2-Pane Floating Mist Glass

use crate::icons::{self, BlinkIcon};
use crate::state::{format_totp_code, BlinkApp, UiActions};
use crate::theme::DshPalette;
use blink_core::{TotpCodeView, TrustLevel};
use cpui::{CursorIcon, Ui};
use std::time::Instant;

impl BlinkApp {
    pub(crate) fn render_totp_view(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        act: &mut UiActions,
    ) {
        let now_inst = Instant::now();
        if self
            .totp_copied_id
            .is_some_and(|(_, until)| until <= now_inst)
        {
            self.totp_copied_id = None;
        }
        let copied_id = self.totp_copied_id.map(|(id, _)| id);

        let title = self.i18n.t("totp-title");
        let subtitle = self.i18n.t("totp-subtitle");
        let sync_title = self.i18n.t("totp-sync-title");
        let sync_desc = self.i18n.t("totp-sync-desc");
        let sync_now = self.i18n.t("totp-sync-now");
        let sync_none = self.i18n.t("totp-sync-none");
        let sync_count_label = self.i18n.t("totp-sync-count");
        let online_label = self.i18n.t("totp-online");
        let offline_label = self.i18n.t("totp-offline");
        let mask_label = if self.totp_masked {
            self.i18n.t("totp-mask-show")
        } else {
            self.i18n.t("totp-mask-hide")
        };
        let backup_label = self.i18n.t("totp-backup-btn");
        let search_ph = self.i18n.t("totp-search-placeholder");
        let add_manual = self.i18n.t("totp-add-manual");
        let empty_title = self.i18n.t("totp-empty-title");
        let empty_desc = self.i18n.t("totp-empty-desc");
        let no_match = self.i18n.t("totp-no-match");
        let copied_label = self.i18n.t("totp-copied");
        let next_prefix = self.i18n.t("totp-next-prefix");
        let count_label = self.i18n.t("totp-count-label");
        let pin_tip = self.i18n.t("totp-pin");
        let unpin_tip = self.i18n.t("totp-unpin");
        let edit_tip = self.i18n.t("totp-edit-title");
        let delete_tip = self.i18n.t("totp-delete-title");
        let list_title = self.i18n.t("totp-list-title");
        let list_subtitle = self.i18n.t("totp-list-subtitle");

        let self_peers: Vec<(String, bool)> = self
            .discovered_devices
            .iter()
            .filter(|d| !d.is_self && d.trust_level == TrustLevel::SelfCluster)
            .map(|d| (d.nickname.clone(), d.online))
            .collect();
        let online_peers = self_peers.iter().filter(|(_, on)| *on).count();
        let total_count = self.totp_codes.len();
        let pinned_count = self.totp_codes.iter().filter(|c| c.pinned).count();

        // Left info pane (matches Clipboard Hub width & glass styling)
        ui.column()
            .w(284)
            .h_fill()
            .overflow_hidden()
            .p(16)
            .gap(14)
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.text(&title).text_size(18).font_semibold();
                ui.text(&subtitle)
                    .text_size(12)
                    .text_color(pal.on_surface_variant);

                ui.column()
                    .w_fill()
                    .p(12)
                    .gap(8)
                    .rounded(16)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.row().w_fill().items_center().gap(6).children(|ui| {
                            icons::show(ui, BlinkIcon::ShieldCheck, pal.primary);
                            ui.text(&sync_title).font_semibold().text_size(13);
                            ui.spacer();
                            ui.text(format!("{online_peers}/{}", self_peers.len()))
                                .mono()
                                .tabular_nums(true)
                                .text_size(11)
                                .text_color(pal.primary);
                        });
                        ui.text(&sync_desc)
                            .text_size(11)
                            .text_color(pal.on_surface_variant);

                        if self_peers.is_empty() {
                            ui.text(&sync_none)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                        } else {
                            ui.column().w_fill().gap(4).children(|ui| {
                                for (name, online) in self_peers.iter().take(6) {
                                    let dot_col = if *online {
                                        pal.success
                                    } else {
                                        pal.on_surface_variant
                                    };
                                    ui.row().w_fill().items_center().gap(6).children(|ui| {
                                        ui.column()
                                            .w(6)
                                            .h(6)
                                            .rounded(3)
                                            .bg(dot_col)
                                            .children(|_| {});
                                        ui.text(name).truncate().text_size(12);
                                        ui.spacer();
                                        ui.text(if *online {
                                            &online_label
                                        } else {
                                            &offline_label
                                        })
                                        .text_size(11)
                                        .text_color(dot_col);
                                    });
                                }
                            });
                        }

                        if ui
                            .button(&sync_now)
                            .icon(&icons::bmp(BlinkIcon::RefreshCw, pal.on_surface))
                            .small()
                            .outline()
                            .w_fill()
                            .clicked()
                        {
                            act.sync_totp_now = true;
                        }
                    });

                let mask_icon = if self.totp_masked {
                    BlinkIcon::Eye
                } else {
                    BlinkIcon::EyeOff
                };
                if ui
                    .button(&mask_label)
                    .icon(&icons::bmp(mask_icon, pal.on_surface))
                    .outline()
                    .w_fill()
                    .clicked()
                {
                    self.totp_masked = !self.totp_masked;
                }

                if ui
                    .button(&backup_label)
                    .icon(&icons::bmp(BlinkIcon::Download, pal.on_surface))
                    .outline()
                    .w_fill()
                    .clicked()
                {
                    act.open_totp_backup = true;
                }

                ui.spacer();
                ui.row()
                    .w_fill()
                    .p(10)
                    .rounded(12)
                    .bg(pal.surface_container)
                    .items_center()
                    .children(|ui| {
                        ui.text(&count_label)
                            .text_size(11)
                            .text_color(pal.on_surface_variant);
                        ui.spacer();
                        ui.text(format!("{total_count} / {pinned_count}"))
                            .mono()
                            .text_size(11)
                            .tabular_nums(true);
                    });
                ui.row()
                    .w_fill()
                    .p(10)
                    .rounded(12)
                    .bg(pal.surface_container)
                    .items_center()
                    .children(|ui| {
                        ui.text(&sync_count_label)
                            .text_size(11)
                            .text_color(pal.on_surface_variant);
                        ui.spacer();
                        ui.text(format!("{}", self_peers.len()))
                            .mono()
                            .text_size(11)
                            .tabular_nums(true);
                    });
            });

        // Right main pane
        ui.scroll().fill().p(16).gap(14).children(|ui| {
            ui.row().w_fill().items_center().gap(12).children(|ui| {
                ui.column().gap(2).children(|ui| {
                    ui.text(&list_title).text_size(20).font_semibold();
                    ui.text(&list_subtitle)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                });
                ui.spacer();
                if ui
                    .button(&add_manual)
                    .icon(&icons::bmp(BlinkIcon::Plus, pal.on_primary))
                    .primary()
                    .clicked()
                {
                    act.open_totp_add = true;
                }
            });

            if total_count > 0 {
                ui.text_input(&mut self.totp_search_query)
                    .icon(&icons::bmp(BlinkIcon::Search, pal.on_surface_variant))
                    .placeholder(&search_ph)
                    .w_fill()
                    .clearable();
            }

            let q = self.totp_search_query.trim().to_lowercase();
            let filtered: Vec<TotpCodeView> = self
                .totp_codes
                .iter()
                .filter(|c| {
                    q.is_empty()
                        || c.issuer.to_lowercase().contains(&q)
                        || c.account.to_lowercase().contains(&q)
                        || c.note.to_lowercase().contains(&q)
                })
                .cloned()
                .collect();

            if filtered.is_empty() {
                ui.column()
                    .w_fill()
                    .p(36)
                    .gap(10)
                    .items_center()
                    .rounded(18)
                    .bg_gradient(pal.glass_gradient())
                    .border(1, pal.glass_border)
                    .shadow(16, 4, pal.glass_shadow)
                    .children(|ui| {
                        icons::show(ui, BlinkIcon::KeyRound, pal.on_surface_variant);
                        ui.text(if total_count == 0 {
                            &empty_title
                        } else {
                            &no_match
                        })
                        .font_semibold();
                        if total_count == 0 {
                            ui.text(&empty_desc)
                                .text_size(12)
                                .text_color(pal.on_surface_variant);
                            if ui
                                .button(&add_manual)
                                .icon(&icons::bmp(BlinkIcon::Plus, pal.on_primary))
                                .primary()
                                .clicked()
                            {
                                act.open_totp_add = true;
                            }
                        }
                    });
            } else {
                let masked = self.totp_masked;
                for entry in filtered {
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
                                        .bg(pal.primary_container)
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
                                                ui.text(&copied_label)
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
                                        ui.text(&next_prefix)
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
                                        unpin_tip.clone()
                                    } else {
                                        pin_tip.clone()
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
                                    .tooltip(edit_tip.clone())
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
                                    .tooltip(delete_tip.clone())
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
        });
    }
}
