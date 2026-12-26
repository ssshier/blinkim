//! Settings tabs 2 & 3: Transfer & Sync, Storage & Backup.

use super::general::render_settings_toggle_row;
use crate::icons::BlinkIcon;
use crate::state::{format_bytes, BlinkApp, UiActions};
use crate::theme::{tonal_pill_button, DshPalette};
use cpui::Ui;

impl BlinkApp {
    pub(super) fn render_settings_transfer_tab(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        cat_transfer: &str,
        local_addr: std::net::SocketAddr,
        act: &mut UiActions,
    ) {
        let transfer_desc = self.i18n.t("settings-transport-desc");
        let transport_title = self.i18n.t("settings-transport-title");
        let auto_sync_title = self.i18n.t("settings-auto-sync");
        let auto_sync_desc = self.i18n.t("settings-auto-sync-desc");
        let auto_dl = self.i18n.t("settings-auto-dl");
        let quic_port = self.i18n.t("settings-quic-port");

        ui.column().gap(4).children(|ui| {
            ui.text(cat_transfer).text_size(20).font_semibold();
            ui.text(&transfer_desc)
                .text_size(13)
                .text_color(pal.on_surface_variant);
        });

        ui.column()
            .w_fill()
            .p(18)
            .gap(10)
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.text(&transport_title).text_size(14).font_semibold();

                if render_settings_toggle_row(
                    ui,
                    pal,
                    &auto_sync_title,
                    &auto_sync_desc,
                    self.auto_sync_clip,
                ) {
                    act.set_auto_sync_clip = Some(!self.auto_sync_clip);
                }

                ui.row()
                    .w_fill()
                    .px(14)
                    .py(12)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(0.5, pal.outline_variant)
                    .children(|ui| {
                        ui.text(&auto_dl).text_size(13);
                        ui.spacer();
                        ui.text("< 5 MB")
                            .mono()
                            .text_size(12)
                            .text_color(pal.primary);
                    });

                ui.row()
                    .w_fill()
                    .px(14)
                    .py(12)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(0.5, pal.outline_variant)
                    .children(|ui| {
                        ui.text(&quic_port).text_size(13);
                        ui.spacer();
                        ui.text(format!(":{}", local_addr.port()))
                            .mono()
                            .text_size(12)
                            .tabular_nums(true)
                            .text_color(pal.primary);
                    });
            });
    }

    pub(super) fn render_settings_storage_tab(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        cat_storage: &str,
        act: &mut UiActions,
    ) {
        let storage_desc = self.i18n.t("settings-storage-desc");
        let storage_card_title = self.i18n.t("settings-storage-title");
        let storage_label = self.i18n.t("settings-storage");
        let encrypted_ok = self.i18n.t("state-encrypted-ok");
        let storage_cache_title = self.i18n.t("settings-storage-cache");
        let storage_managed_label = self.i18n.t("settings-storage-managed");
        let storage_orphans_label = self.i18n.t("settings-storage-orphans");
        let storage_external_label = self.i18n.t("settings-storage-external");
        let clean_cache_label = self.i18n.t("action-clean-cache");
        let data_dir_label = self.i18n.t("settings-data-dir");
        let open_dir_label = self.i18n.t("action-open-dir");
        let data_dir_path = self.client.data_dir();
        let data_dir_display = data_dir_path.to_string_lossy().to_string();

        let stale_stats = self
            .storage_stats_refreshed_at
            .map(|t| t.elapsed() >= std::time::Duration::from_secs(3))
            .unwrap_or(true);
        if stale_stats {
            self.storage_stats = self.client.blob_storage_stats().ok();
            self.storage_stats_refreshed_at = Some(std::time::Instant::now());
        }
        let stats = self.storage_stats.clone().unwrap_or_default();

        ui.column().gap(4).children(|ui| {
            ui.text(cat_storage).text_size(20).font_semibold();
            ui.text(&storage_desc)
                .text_size(13)
                .text_color(pal.on_surface_variant);
        });

        ui.column()
            .w_fill()
            .p(18)
            .gap(10)
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.text(&storage_card_title).text_size(14).font_semibold();

                ui.row()
                    .w_fill()
                    .px(14)
                    .py(12)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(0.5, pal.outline_variant)
                    .children(|ui| {
                        ui.text(&storage_label).text_size(13);
                        ui.spacer();
                        ui.text(format!("● {encrypted_ok}"))
                            .text_size(12)
                            .text_color(pal.success);
                    });

                ui.row()
                    .w_fill()
                    .px(14)
                    .py(12)
                    .gap(10)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(0.5, pal.outline_variant)
                    .children(|ui| {
                        ui.column().fill().min_w(0).gap(3).children(|ui| {
                            ui.text(&storage_cache_title)
                                .truncate()
                                .text_size(13)
                                .font_semibold();
                            ui.text(format!(
                                "{storage_managed_label}: {} ({}) · {storage_orphans_label}: {} · {storage_external_label}: {}",
                                format_bytes(stats.managed_bytes),
                                stats.managed_blobs,
                                format_bytes(stats.orphan_managed_bytes),
                                format_bytes(stats.external_bytes),
                            ))
                            .truncate()
                            .text_size(12)
                            .text_color(pal.on_surface_variant);
                        });
                        if tonal_pill_button(
                            ui,
                            &clean_cache_label,
                            Some(BlinkIcon::Trash2),
                            pal,
                            None,
                            false,
                        ) {
                            act.run_blob_gc = true;
                        }
                    });

                ui.row()
                    .w_fill()
                    .px(14)
                    .py(12)
                    .gap(10)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(0.5, pal.outline_variant)
                    .children(|ui| {
                        ui.column().fill().min_w(0).gap(2).children(|ui| {
                            ui.text(&data_dir_label)
                                .truncate()
                                .text_size(13)
                                .font_semibold();
                            ui.text(&data_dir_display)
                                .truncate()
                                .tooltip(&data_dir_display)
                                .mono()
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                        });
                        if tonal_pill_button(
                            ui,
                            &open_dir_label,
                            Some(BlinkIcon::Folder),
                            pal,
                            None,
                            false,
                        ) {
                            act.open_path = Some(data_dir_path.clone());
                        }
                    });
            });

        let backup_card_title = self.i18n.t("app-backup-card-title");
        let backup_card_desc = self.i18n.t("app-backup-card-desc");
        let backup_open_btn = self.i18n.t("app-backup-open-btn");
        ui.column()
            .w_fill()
            .p(18)
            .gap(10)
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.row()
                    .w_fill()
                    .px(14)
                    .py(12)
                    .gap(10)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(0.5, pal.outline_variant)
                    .children(|ui| {
                        ui.column().fill().min_w(0).gap(2).children(|ui| {
                            ui.text(&backup_card_title)
                                .truncate()
                                .text_size(13)
                                .font_semibold();
                            ui.text(&backup_card_desc)
                                .truncate()
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                        });
                        if tonal_pill_button(
                            ui,
                            &backup_open_btn,
                            Some(BlinkIcon::Download),
                            pal,
                            Some(pal.primary),
                            false,
                        ) {
                            act.open_app_backup = true;
                        }
                    });
            });
    }
}
