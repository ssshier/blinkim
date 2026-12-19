//! VIEW 4: 系统设置 (2-Pane Floating Mist Glass)

use crate::icons::{self, BlinkIcon};
use crate::state::{format_bytes, BlinkApp, SettingsTab, UiActions};
use crate::theme::{tonal_pill_button, DshAccent, DshPalette};
use blink_i18n::Locale;
use cpui::{CursorIcon, Ui};

impl BlinkApp {
    pub(crate) fn render_settings_view(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        self_fp: &str,
        local_addr: std::net::SocketAddr,
        act: &mut UiActions,
    ) {
        let settings_title = self.i18n.t("settings-title");
        let settings_subtitle = self.i18n.t("settings-subtitle");
        let cat_appearance = self.i18n.t("settings-cat-appearance");
        let cat_language = self.i18n.t("settings-cat-language");
        let cat_transport = self.i18n.t("settings-cat-transport");
        let cat_identity = self.i18n.t("settings-cat-identity");
        let self_avatar = self.i18n.t("self-avatar");

        ui.column()
            .w(284)
            .h_fill()
            .p(16)
            .gap(14)
            .rounded(18)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.column().gap(4).children(|ui| {
                    ui.text(&settings_title).text_size(18).font_semibold();
                    ui.text(&settings_subtitle)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                });

                ui.row()
                    .w_fill()
                    .p(12)
                    .gap(10)
                    .items_center()
                    .rounded(16)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.column()
                            .w(36)
                            .h(36)
                            .rounded_full()
                            .bg(pal.primary)
                            .items_center()
                            .justify_center()
                            .children(|ui| {
                                ui.text(&self_avatar)
                                    .text_color(pal.on_primary)
                                    .font_semibold();
                            });
                        ui.column().fill().gap(2).children(|ui| {
                            ui.text(self.client.device_name())
                                .truncate()
                                .text_size(13)
                                .font_semibold();
                            ui.text(format!("Ed25519 · {self_fp}"))
                                .mono()
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                        });
                    });

                ui.column().w_fill().gap(6).children(|ui| {
                    let cats = [
                        (
                            SettingsTab::Appearance,
                            BlinkIcon::Sun,
                            cat_appearance.as_str(),
                        ),
                        (SettingsTab::Language, BlinkIcon::Globe, cat_language.as_str()),
                        (
                            SettingsTab::Transport,
                            BlinkIcon::Wifi,
                            cat_transport.as_str(),
                        ),
                        (
                            SettingsTab::Identity,
                            BlinkIcon::ShieldCheck,
                            cat_identity.as_str(),
                        ),
                    ];
                    for (tab, icon, label) in cats {
                        let active = self.settings_tab == tab;
                        let row_bg = if active {
                            pal.primary
                        } else {
                            pal.surface.alpha(0.0)
                        };
                        let fg = if active {
                            pal.on_primary
                        } else {
                            pal.on_surface
                        };
                        let (_, resp) = ui
                            .row()
                            .w_fill()
                            .px(14)
                            .py(10)
                            .gap(10)
                            .items_center()
                            .rounded(12)
                            .bg(row_bg)
                            .children_with_response(|ui| {
                                icons::show(ui, icon, fg);
                                ui.text(label)
                                    .text_size(14)
                                    .font_semibold()
                                    .text_color(fg);
                            });
                        if resp.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if resp.clicked() {
                            self.settings_tab = tab;
                        }
                    }
                });

                ui.spacer();

                let accent_name = self.i18n.t(self.accent.i18n_key());
                ui.row()
                    .w_fill()
                    .p(10)
                    .gap(8)
                    .rounded(12)
                    .bg(pal.surface_container)
                    .items_center()
                    .children(|ui| {
                        ui.column()
                            .w(10)
                            .h(10)
                            .rounded_full()
                            .bg(self.accent.swatch_color(self.dark_mode))
                            .children(|_| {});
                        ui.text(accent_name)
                            .text_size(11)
                            .text_color(pal.on_surface_variant);
                        ui.spacer();
                        ui.text(self.i18n.locale().native_name())
                            .text_size(11)
                            .font_semibold()
                            .text_color(pal.accent_blue);
                    });
            });

        ui.scroll().fill().px(20).py(16).gap(16).children(|ui| {
            ui.column().max_w(720).w_fill().gap(16).children(|ui| match self.settings_tab {
                SettingsTab::Appearance => {
                    let theme_title = self.i18n.t("settings-theme-title");
                    let theme_desc = self.i18n.t("settings-theme-desc");
                    let mode_light = self.i18n.t("mode-light");
                    let mode_dark = self.i18n.t("mode-dark");

                    ui.column().gap(4).children(|ui| {
                        ui.text(&cat_appearance).text_size(20).font_semibold();
                        ui.text(&theme_desc)
                            .text_size(13)
                            .text_color(pal.on_surface_variant);
                    });

                    ui.column()
                        .w_fill()
                        .p(18)
                        .gap(14)
                        .rounded(18)
                        .bg_gradient(pal.glass_gradient())
                        .border(1, pal.glass_border)
                        .shadow(18, 4, pal.glass_shadow)
                        .children(|ui| {
                            ui.text(&theme_title).text_size(14).font_semibold();
                            ui.row()
                                .p(4)
                                .gap(4)
                                .rounded(12)
                                .bg(pal.surface_container)
                                .border(1, pal.outline_variant)
                                .children(|ui| {
                                    let light_btn = if !self.dark_mode {
                                        ui.button(&mode_light)
                                            .icon(&icons::bmp(BlinkIcon::Sun, pal.on_primary))
                                            .small()
                                            .primary()
                                    } else {
                                        ui.button(&mode_light)
                                            .icon(&icons::bmp(BlinkIcon::Sun, pal.on_surface))
                                            .small()
                                            .ghost()
                                    };
                                    if light_btn.clicked() {
                                        act.set_dark_mode = Some(false);
                                    }

                                    let dark_btn = if self.dark_mode {
                                        ui.button(&mode_dark)
                                            .icon(&icons::bmp(BlinkIcon::Moon, pal.on_primary))
                                            .small()
                                            .primary()
                                    } else {
                                        ui.button(&mode_dark)
                                            .icon(&icons::bmp(BlinkIcon::Moon, pal.on_surface))
                                            .small()
                                            .ghost()
                                    };
                                    if dark_btn.clicked() {
                                        act.set_dark_mode = Some(true);
                                    }
                                });

                            ui.column().w_fill().gap(8).children(|ui| {
                                for row_accents in DshAccent::ALL.chunks(3) {
                                    ui.row().w_fill().gap(8).children(|ui| {
                                        for &acc in row_accents {
                                            let selected = self.accent == acc;
                                            let label = self.i18n.t(acc.i18n_key());
                                            let dark = pal.is_dark();
                                            let row_bg = if selected {
                                                pal.tint_soft(dark)
                                            } else {
                                                pal.surface_low
                                            };
                                            let border_col = if selected {
                                                pal.tint_border(dark)
                                            } else {
                                                pal.subtle_border(dark)
                                            };
                                            let (_, resp) = ui
                                                .row()
                                                .fill()
                                                .px(12)
                                                .py(10)
                                                .gap(8)
                                                .items_center()
                                                .rounded(12)
                                                .bg(row_bg)
                                                .border(1, border_col)
                                                .children_with_response(|ui| {
                                                    ui.column()
                                                        .w(12)
                                                        .h(12)
                                                        .rounded_full()
                                                        .bg(acc.swatch_color(self.dark_mode))
                                                        .children(|_| {});
                                                    ui.text(&label)
                                                        .text_size(12)
                                                        .font_semibold()
                                                        .text_color(pal.on_surface);
                                                    ui.spacer();
                                                    if selected {
                                                        icons::show(ui, BlinkIcon::Check, pal.primary);
                                                    }
                                                });
                                            if resp.hovered() {
                                                ui.set_cursor(CursorIcon::Pointer);
                                            }
                                            if resp.clicked() {
                                                act.set_accent = Some(acc);
                                            }
                                        }
                                    });
                                }
                            });
                        });
                }

                SettingsTab::Language => {
                    let lang_title = self.i18n.t("settings-lang-title");
                    let lang_desc = self.i18n.t("settings-lang-desc");

                    ui.column().gap(4).children(|ui| {
                        ui.text(&cat_language).text_size(20).font_semibold();
                        ui.text(&lang_desc)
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
                            ui.text(&lang_title).text_size(14).font_semibold();

                            for pair in Locale::ALL.chunks(2) {
                                ui.row().w_fill().gap(10).children(|ui| {
                                    for &loc in pair {
                                        let active = self.i18n.locale() == loc;
                                        let dark = pal.is_dark();
                                        let card_bg = if active {
                                            pal.tint_soft(dark)
                                        } else {
                                            pal.surface_low
                                        };
                                        let border_col = if active {
                                            pal.tint_border(dark)
                                        } else {
                                            pal.subtle_border(dark)
                                        };
                                        let (_, resp) = ui
                                            .row()
                                            .fill()
                                            .px(14)
                                            .py(12)
                                            .gap(10)
                                            .items_center()
                                            .rounded(14)
                                            .bg(card_bg)
                                            .border(1, border_col)
                                            .children_with_response(|ui| {
                                                ui.column()
                                                    .w(30)
                                                    .h(30)
                                                    .rounded(8)
                                                    .bg(if active {
                                                        pal.primary
                                                    } else {
                                                        pal.surface_container
                                                    })
                                                    .items_center()
                                                    .justify_center()
                                                    .children(|ui| {
                                                        ui.text(loc.short_code())
                                                            .text_size(12)
                                                            .font_semibold()
                                                            .text_color(if active {
                                                                pal.on_primary
                                                            } else {
                                                                pal.on_surface
                                                            });
                                                    });
                                                ui.column().fill().gap(2).children(|ui| {
                                                    ui.text(loc.native_name())
                                                        .text_size(14)
                                                        .font_semibold()
                                                        .text_color(pal.on_surface);
                                                    ui.text(loc.tag())
                                                        .mono()
                                                        .text_size(11)
                                                        .text_color(pal.on_surface_variant);
                                                });
                                                if active {
                                                    icons::show(ui, BlinkIcon::Check, pal.primary);
                                                }
                                            });
                                        if resp.hovered() {
                                            ui.set_cursor(CursorIcon::Pointer);
                                        }
                                        if resp.clicked() {
                                            act.set_locale = Some(loc);
                                        }
                                    }
                                });
                            }
                        });
                }

                SettingsTab::Transport => {
                    let transport_title = self.i18n.t("settings-transport-title");
                    let auto_sync_title = self.i18n.t("settings-auto-sync");
                    let auto_sync_desc = self.i18n.t("settings-auto-sync-desc");
                    let desktop_title = self.i18n.t("settings-desktop-title");
                    let notif_title = self.i18n.t("settings-notifications");
                    let notif_desc = self.i18n.t("settings-notifications-desc");
                    #[cfg(target_os = "macos")]
                    let close_bg_title = self.i18n.t("settings-close-bg");
                    #[cfg(target_os = "macos")]
                    let close_bg_desc = self.i18n.t("settings-close-bg-desc");
                    let launch_title = self.i18n.t("settings-launch-login");
                    let launch_desc = self.i18n.t("settings-launch-login-desc");
                    let state_on = self.i18n.t("state-on");
                    let state_off = self.i18n.t("state-off");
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
                        ui.text(&cat_transport).text_size(20).font_semibold();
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
                                    let btn = if self.notifications_enabled {
                                        ui.button(&state_on).small().primary()
                                    } else {
                                        ui.button(&state_off).small().outline()
                                    };
                                    if btn.clicked() {
                                        act.set_notifications = Some(!self.notifications_enabled);
                                    }
                                });

                            #[cfg(target_os = "macos")]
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
                                    let btn = if self.close_to_background {
                                        ui.button(&state_on).small().primary()
                                    } else {
                                        ui.button(&state_off).small().outline()
                                    };
                                    if btn.clicked() {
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
                                    let btn = if self.launch_at_login {
                                        ui.button(&state_on).small().primary()
                                    } else {
                                        ui.button(&state_off).small().outline()
                                    };
                                    if btn.clicked() {
                                        act.set_launch_at_login = Some(!self.launch_at_login);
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
                                    let toggle_btn = if self.auto_sync_clip {
                                        ui.button(&state_on).small().primary()
                                    } else {
                                        ui.button(&state_off).small().outline()
                                    };
                                    if toggle_btn.clicked() {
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
                                        .text_color(pal.accent_blue);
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
                                        .text_color(pal.accent_blue);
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
                                    ui.column().fill().gap(3).children(|ui| {
                                        ui.text(&storage_cache_title).text_size(13).font_semibold();
                                        ui.text(format!(
                                            "{storage_managed_label}: {} ({}) · {storage_orphans_label}: {} · {storage_external_label}: {}",
                                            format_bytes(stats.managed_bytes),
                                            stats.managed_blobs,
                                            format_bytes(stats.orphan_managed_bytes),
                                            format_bytes(stats.external_bytes),
                                        ))
                                        .text_size(11.5)
                                        .text_color(pal.on_surface_variant);
                                    });
                                    if ui
                                        .button(&clean_cache_label)
                                        .icon(&icons::bmp(BlinkIcon::Trash2, pal.on_surface))
                                        .small()
                                        .outline()
                                        .clicked()
                                    {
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
                                    ui.column().fill().gap(2).children(|ui| {
                                        ui.text(&data_dir_label).text_size(13).font_semibold();
                                        ui.text(&data_dir_display)
                                            .mono()
                                            .text_size(11)
                                            .text_color(pal.on_surface_variant);
                                    });
                                    if ui
                                        .button(&open_dir_label)
                                        .icon(&icons::bmp(BlinkIcon::Folder, pal.on_surface))
                                        .small()
                                        .outline()
                                        .clicked()
                                    {
                                        act.open_path = Some(data_dir_path.clone());
                                    }
                                });
                        });
                }

                SettingsTab::Identity => {
                    let identity_title = self.i18n.t("settings-identity-title");
                    let action_copy_fp = self.i18n.t("action-copy-fp");
                    let e2ee_desc = self.i18n.t("e2ee-channel-desc");
                    let protocol_version = self.i18n.t("protocol-version");

                    ui.column().gap(4).children(|ui| {
                        ui.text(&cat_identity).text_size(20).font_semibold();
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
                                let save = ui.button(self.i18n.t("action-save")).primary().clicked();
                                let reset = ui
                                    .button(self.i18n.t("action-reset-name"))
                                    .outline()
                                    .clicked();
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

                            ui.row()
                                .w_fill()
                                .px(14)
                                .py(12)
                                .items_center()
                                .rounded(14)
                                .bg(pal.surface_low)
                                .border(1, pal.outline_variant)
                                .children(|ui| {
                                    ui.column().fill().gap(2).children(|ui| {
                                        ui.text(&identity_title)
                                            .text_size(12)
                                            .text_color(pal.on_surface_variant);
                                        ui.text(format!("Ed25519 · {self_fp}"))
                                            .mono()
                                            .text_size(12)
                                            .font_semibold()
                                            .text_color(pal.on_surface);
                                    });
                                    ui.spacer();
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

                            ui.row()
                                .w_fill()
                                .px(14)
                                .py(12)
                                .items_center()
                                .rounded(14)
                                .bg(pal.surface_low)
                                .border(1, pal.outline_variant)
                                .children(|ui| {
                                    ui.text(&protocol_version).text_size(13);
                                    ui.spacer();
                                    ui.text("_blinkim._udp v0.2 · Noise_IK + SPAKE2")
                                        .mono()
                                        .text_size(12)
                                        .text_color(pal.primary);
                                });
                        });
                }
            });
        });
    }
}
