//! Settings tabs: Transport/Storage & Identity/About.

use crate::icons::BlinkIcon;
use crate::state::{format_bytes, BlinkApp, UiActions};
use crate::theme::{primary_pill_button, toggle_switch, tonal_pill_button, DshPalette};
use cpui::Ui;

impl BlinkApp {
    pub(super) fn render_settings_transport_tab(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        cat_transport: &str,
        local_addr: std::net::SocketAddr,
        act: &mut UiActions,
    ) {
        let transport_title = self.i18n.t("settings-transport-title");
        let auto_sync_title = self.i18n.t("settings-auto-sync");
        let auto_sync_desc = self.i18n.t("settings-auto-sync-desc");
        let desktop_title = self.i18n.t("settings-desktop-title");
        let notif_title = self.i18n.t("settings-notifications");
        let notif_desc = self.i18n.t("settings-notifications-desc");
        let close_bg_title = self.i18n.t("settings-close-bg");
        let close_bg_desc = if cfg!(target_os = "macos") {
            self.i18n.t("settings-close-bg-desc")
        } else {
            self.i18n.t("settings-close-bg-desc-tray")
        };
        let launch_title = self.i18n.t("settings-launch-login");
        let launch_desc = self.i18n.t("settings-launch-login-desc");
        let share_menu_title = self.i18n.t("settings-os-share-menu");
        let share_menu_desc = self.i18n.t(if cfg!(target_os = "macos") {
            "settings-os-share-menu-desc-macos"
        } else {
            "settings-os-share-menu-desc"
        });
        let auto_dl = self.i18n.t("settings-auto-dl");
        let quic_port = self.i18n.t("settings-quic-port");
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
            ui.text(cat_transport).text_size(20).font_semibold();
            ui.text(&transport_title)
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
                ui.text(&desktop_title).text_size(14).font_semibold();

                ui.row()
                    .w_fill()
                    .px(14)
                    .py(12)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.column().gap(2).children(|ui| {
                            ui.text(&notif_title).text_size(13).font_semibold();
                            ui.text(&notif_desc)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                        });
                        ui.spacer();
                        if toggle_switch(ui, self.notifications_enabled, pal) {
                            act.set_notifications = Some(!self.notifications_enabled);
                        }
                    });

                ui.row()
                    .w_fill()
                    .px(14)
                    .py(12)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.column().gap(2).children(|ui| {
                            ui.text(&close_bg_title).text_size(13).font_semibold();
                            ui.text(&close_bg_desc)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                        });
                        ui.spacer();
                        if toggle_switch(ui, self.close_to_background, pal) {
                            act.set_close_to_bg = Some(!self.close_to_background);
                        }
                    });

                ui.row()
                    .w_fill()
                    .px(14)
                    .py(12)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.column().gap(2).children(|ui| {
                            ui.text(&launch_title).text_size(13).font_semibold();
                            ui.text(&launch_desc)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                        });
                        ui.spacer();
                        if toggle_switch(ui, self.launch_at_login, pal) {
                            act.set_launch_at_login = Some(!self.launch_at_login);
                        }
                    });

                ui.row()
                    .w_fill()
                    .px(14)
                    .py(12)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.column().fill().min_w(0).gap(2).children(|ui| {
                            ui.text(&share_menu_title).truncate().text_size(13).font_semibold();
                            ui.text(&share_menu_desc)
                                .truncate()
                                .tooltip(&share_menu_desc)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                        });
                        if toggle_switch(ui, self.os_share_menu_installed, pal) {
                            act.set_os_share_menu = Some(!self.os_share_menu_installed);
                        }
                    });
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
                ui.row()
                    .w_fill()
                    .px(14)
                    .py(12)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.column().gap(2).children(|ui| {
                            ui.text(&auto_sync_title).text_size(13).font_semibold();
                            ui.text(&auto_sync_desc)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                        });
                        ui.spacer();
                        if toggle_switch(ui, self.auto_sync_clip, pal) {
                            act.set_auto_sync_clip = Some(!self.auto_sync_clip);
                        }
                    });

                ui.row()
                    .w_fill()
                    .px(14)
                    .py(12)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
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
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.text(&quic_port).text_size(13);
                        ui.spacer();
                        ui.text(format!(":{}", local_addr.port()))
                            .mono()
                            .text_size(12)
                            .tabular_nums(true)
                            .text_color(pal.primary);
                    });

                ui.row()
                    .w_fill()
                    .px(14)
                    .py(12)
                    .items_center()
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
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
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.column().fill().min_w(0).gap(3).children(|ui| {
                            ui.text(&storage_cache_title).truncate().text_size(13).font_semibold();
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
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.column().fill().min_w(0).gap(2).children(|ui| {
                            ui.text(&data_dir_label).truncate().text_size(13).font_semibold();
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
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.column().fill().min_w(0).gap(2).children(|ui| {
                            ui.text(&backup_card_title).truncate().text_size(13).font_semibold();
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

    pub(super) fn render_settings_identity_tab(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        cat_identity: &str,
        self_fp: &str,
        act: &mut UiActions,
    ) {
        let identity_title = self.i18n.t("settings-identity-title");
        let action_copy_fp = self.i18n.t("action-copy-fp");
        let e2ee_desc = self.i18n.t("e2ee-channel-desc");
        let protocol_version = self.i18n.t("protocol-version");

        ui.column().gap(4).children(|ui| {
            ui.text(cat_identity).text_size(20).font_semibold();
            ui.text(&e2ee_desc)
                .text_size(13)
                .text_color(pal.on_surface_variant);
        });

        ui.column()
            .w_fill()
            .p(18)
            .gap(12)
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.text(&identity_title).text_size(14).font_semibold();

                ui.text(self.i18n.t("settings-device-name")).text_size(13);
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.column().fill().children(|ui| {
                        ui.text_input(&mut self.device_name_input).w_fill();
                    });
                    let save_lbl = self.i18n.t("action-save");
                    let reset_lbl = self.i18n.t("action-reset-name");
                    let save = primary_pill_button(ui, &save_lbl, None, pal, true, false);
                    let reset = tonal_pill_button(ui, &reset_lbl, None, pal, None, false);
                    if save || reset {
                        let name = save.then(|| self.device_name_input.clone());
                        self.toast_msg = Some(match self.client.set_device_name(name) {
                            Ok(saved) => {
                                self.device_name_input = saved;
                                self.i18n.t("toast-name-saved")
                            }
                            Err(blink_core::BlinkError::InvalidArgument(_)) => {
                                self.i18n.t("invalid-device-name")
                            }
                            Err(error) => error.to_string(),
                        });
                    }
                });

                ui.column()
                    .w_fill()
                    .px(14)
                    .py(12)
                    .gap(10)
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(0.5, pal.outline_variant)
                    .children(|ui| {
                        ui.description_list().children(|list| {
                            list.item(&identity_title)
                                .text(format!("Ed25519 · {self_fp}"));
                            list.item(&protocol_version)
                                .text("_blinkim._udp v0.2 · Noise_IK + SPAKE2");
                        });
                        ui.row().w_fill().justify_end().children(|ui| {
                            if tonal_pill_button(
                                ui,
                                &action_copy_fp,
                                Some(BlinkIcon::Copy),
                                pal,
                                Some(pal.primary),
                                false,
                            ) {
                                act.copy_text = Some(self_fp.to_string());
                            }
                        });
                    });
            });
    }
}
