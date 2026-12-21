//! VIEW 4: 动态口令 (TOTP, RFC 6238) — 2-Pane Floating Mist Glass

use crate::icons::{self, BlinkIcon};
use crate::state::{BlinkApp, UiActions};
use crate::theme::{primary_pill_button, tonal_pill_button, DshPalette};
use blink_core::{TotpCodeView, TrustLevel};
use cpui::Ui;
mod card;

use card::TotpCardLabels;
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
            .w(crate::theme::layout::PANEL_SIDEBAR_W)
            .h_fill()
            .p(16)
            .gap(14)
            .rounded(crate::theme::layout::PANEL_RADIUS)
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
                                .font_medium()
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

                        if tonal_pill_button(
                            ui,
                            &sync_now,
                            Some(BlinkIcon::RefreshCw),
                            pal,
                            Some(pal.primary),
                            true,
                        ) {
                            act.sync_totp_now = true;
                        }
                    });

                let mask_icon = if self.totp_masked {
                    BlinkIcon::Eye
                } else {
                    BlinkIcon::EyeOff
                };
                if tonal_pill_button(ui, &mask_label, Some(mask_icon), pal, None, true) {
                    self.totp_masked = !self.totp_masked;
                }

                if tonal_pill_button(
                    ui,
                    &backup_label,
                    Some(BlinkIcon::Download),
                    pal,
                    None,
                    true,
                ) {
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
                            .font_medium()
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
                            .font_medium()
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
                if primary_pill_button(
                    ui,
                    &add_manual,
                    Some(BlinkIcon::Plus),
                    pal,
                    true,
                    false,
                ) {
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
                            if primary_pill_button(
                                ui,
                                &add_manual,
                                Some(BlinkIcon::Plus),
                                pal,
                                true,
                                false,
                            ) {
                                act.open_totp_add = true;
                            }
                        }
                    });
            } else {
                let masked = self.totp_masked;
                for entry in filtered {
                    let labels = TotpCardLabels {
                        copied_label: &copied_label,
                        next_prefix: &next_prefix,
                        pin_tip: &pin_tip,
                        unpin_tip: &unpin_tip,
                        edit_tip: &edit_tip,
                        delete_tip: &delete_tip,
                    };
                    self.render_totp_card(ui, pal, &entry, masked, copied_id, &labels, act);
                }
            }
        });
    }
}
