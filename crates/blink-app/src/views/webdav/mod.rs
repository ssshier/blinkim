//! VIEW: PC 局域网 WebDAV 文件共享 (2-Pane Floating Mist Glass)

mod right_pane;

use crate::components::toggle_switch;
use crate::icons::{self, BlinkIcon};
use crate::state::{BlinkApp, UiActions};
use crate::theme::{tonal_pill_button, DshPalette};
use cpui::{FileDialog, FileDialogOutcome, Ui};
use right_pane::WebDavRightActions;

const WEBDAV_PICK_FOLDER_KEY: &str = "webdav_add_share_folder";

impl BlinkApp {
    pub(crate) fn render_webdav_view(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        act: &mut UiActions,
    ) {
        if let Some(outcome) = ui.file_dialog_outcome(WEBDAV_PICK_FOLDER_KEY) {
            match outcome {
                FileDialogOutcome::Chosen(paths) => {
                    for p in paths {
                        self.add_webdav_share(p.to_path_buf());
                    }
                }
                FileDialogOutcome::Unavailable => {
                    self.toast_msg = Some(self.i18n.t("toast-file-dialog-unavailable"));
                }
                _ => {}
            }
        }

        let title = self.i18n.t("webdav-title");
        let subtitle = self.i18n.t("webdav-subtitle");
        let service_label = self.i18n.t("webdav-service-toggle");
        let service_desc = self.i18n.t("webdav-service-desc");
        let status_running = self.i18n.t("webdav-status-running");
        let status_stopped = self.i18n.t("webdav-status-stopped");
        let mode_label = self.i18n.t("webdav-write-toggle");
        let mode_ro = self.i18n.t("webdav-mode-ro");
        let mode_rw = self.i18n.t("webdav-mode-rw");
        let mode_ro_desc = self.i18n.t("webdav-mode-ro-desc");
        let mode_rw_desc = self.i18n.t("webdav-mode-rw-desc");
        let port_label = self.i18n.t("webdav-port-label");
        let apply_label = self.i18n.t("action-save");
        let clients_hint = self.i18n.t("webdav-clients-hint");
        let add_folder_label = self.i18n.t("webdav-add-folder");

        let is_running = self.webdav.is_running();
        let allow_write = self.webdav.allow_write;
        let lan_url = self.webdav_lan_url();
        let last_err = self.webdav.last_error.clone();

        let mut toggle_service: Option<bool> = None;
        let mut toggle_write: Option<bool> = None;
        let mut trigger_save_port = false;

        // =====================================================================
        // LEFT PANE: Service Toggle + Read-Only / Read-Write Switch + Port
        // =====================================================================
        ui.column()
            .w(crate::theme::layout::PANEL_SIDEBAR_W)
            .h_fill()
            .p(16)
            .gap(12)
            .rounded(crate::theme::layout::PANEL_RADIUS)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.text(&title).truncate().text_size(18).font_semibold();
                    ui.spacer();
                    let status_color = if is_running {
                        pal.success
                    } else {
                        pal.on_surface_variant
                    };
                    ui.row()
                        .px(8)
                        .py(3)
                        .gap(5)
                        .items_center()
                        .rounded_full()
                        .bg(status_color.alpha(0.14))
                        .children(|ui| {
                            ui.text("●").text_size(8).text_color(status_color);
                            ui.text(if is_running {
                                &status_running
                            } else {
                                &status_stopped
                            })
                            .text_size(11)
                            .font_semibold()
                            .text_color(status_color);
                        });
                });
                ui.text(&subtitle)
                    .text_size(12)
                    .text_color(pal.on_surface_variant);

                ui.scroll().fill().gap(12).children(|ui| {

                // Service On/Off Card
                ui.column()
                    .w_fill()
                    .p(12)
                    .gap(6)
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.row().w_fill().items_center().children(|ui| {
                            ui.text(&service_label).text_size(13).font_semibold();
                            ui.spacer();
                            if toggle_switch(ui, is_running, pal) {
                                toggle_service = Some(!is_running);
                            }
                        });
                        ui.text(&service_desc)
                            .text_size(11)
                            .text_color(pal.on_surface_variant);
                    });

                // Read-Only / Read-Write Hot Toggle Card
                let mode_color = if allow_write {
                    pal.warning
                } else {
                    pal.primary
                };
                ui.column()
                    .w_fill()
                    .p(12)
                    .gap(6)
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(
                        1,
                        if allow_write {
                            pal.warning.alpha(0.45)
                        } else {
                            pal.outline_variant
                        },
                    )
                    .children(|ui| {
                        ui.row().w_fill().items_center().children(|ui| {
                            ui.row().gap(6).items_center().children(|ui| {
                                icons::draw(
                                    ui,
                                    if allow_write {
                                        BlinkIcon::SquarePen
                                    } else {
                                        BlinkIcon::ShieldCheck
                                    },
                                    15.0,
                                    mode_color,
                                );
                                ui.text(&mode_label).text_size(13).font_semibold();
                            });
                            ui.spacer();
                            if toggle_switch(ui, allow_write, pal) {
                                toggle_write = Some(!allow_write);
                            }
                        });
                        ui.row().gap(6).items_center().children(|ui| {
                            ui.row()
                                .px(7)
                                .py(2)
                                .rounded_full()
                                .bg(mode_color.alpha(0.14))
                                .children(|ui| {
                                    ui.text(if allow_write { &mode_rw } else { &mode_ro })
                                        .text_size(10.5)
                                        .font_semibold()
                                        .text_color(mode_color);
                                });
                        });
                        ui.text(if allow_write {
                            &mode_rw_desc
                        } else {
                            &mode_ro_desc
                        })
                        .text_size(11)
                        .text_color(pal.on_surface_variant);
                    });

                // Port Config Card
                ui.column()
                    .w_fill()
                    .p(12)
                    .gap(8)
                    .rounded(14)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.text(&port_label)
                            .text_size(11)
                            .font_semibold()
                            .text_color(pal.on_surface_variant);
                        ui.row().w_fill().gap(8).items_center().children(|ui| {
                            let resp = ui.text_input(&mut self.webdav.port_input).w_fill();
                            if resp.submitted() {
                                trigger_save_port = true;
                            }
                            if tonal_pill_button(
                                ui,
                                &apply_label,
                                None,
                                pal,
                                Some(pal.primary),
                                false,
                            ) {
                                trigger_save_port = true;
                            }
                        });
                    });

                if let Some(ref err) = last_err {
                    ui.row()
                        .w_fill()
                        .p(10)
                        .gap(6)
                        .rounded(12)
                        .bg(pal.error.alpha(0.10))
                        .border(1, pal.error.alpha(0.35))
                        .children(|ui| {
                            icons::draw(ui, BlinkIcon::CircleAlert, 14.0, pal.error);
                            ui.text(err).text_size(11).text_color(pal.error);
                        });
                }
                });

                ui.text(&clients_hint)
                    .text_size(11)
                    .text_color(pal.on_surface_variant);
            });

        // =====================================================================
        // RIGHT PANE: URL + Auth + Shared Folders
        // =====================================================================
        let right: WebDavRightActions =
            self.render_webdav_right_pane(ui, pal, &lan_url, &apply_label, &add_folder_label, act);

        // Apply deferred actions
        if let Some(enable) = toggle_service {
            if enable {
                self.start_webdav();
            } else {
                self.stop_webdav();
            }
        }
        if let Some(rw) = toggle_write {
            self.set_webdav_allow_write(rw);
        }
        if trigger_save_port {
            self.apply_webdav_port();
        }
        if right.save_auth {
            self.apply_webdav_credentials();
        }
        if right.regen_pass {
            self.regenerate_webdav_password();
        }
        if right.toggle_show_pass {
            self.webdav.show_password = !self.webdav.show_password;
        }
        if right.send_self {
            self.send_webdav_to_self_cluster();
        }
        if right.pick_folder {
            ui.show_file_dialog(
                WEBDAV_PICK_FOLDER_KEY,
                FileDialog::open_folder().title(&add_folder_label),
            );
        }
        if let Some(idx) = right.remove_share_idx {
            self.remove_webdav_share(idx);
        }
    }
}
