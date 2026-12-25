//! Right pane of the WebDAV Toolbox view: Connection URL, Basic Auth credentials, and shared folders.

use crate::icons::{self, BlinkIcon};
use crate::state::{BlinkApp, UiActions};
use crate::theme::{primary_pill_button, tonal_pill_button, DshPalette};
use cpui::Ui;

#[derive(Default)]
pub(super) struct WebDavRightActions {
    pub save_auth: bool,
    pub regen_pass: bool,
    pub toggle_show_pass: bool,
    pub send_self: bool,
    pub pick_folder: bool,
    pub remove_share_idx: Option<usize>,
}

impl BlinkApp {
    pub(super) fn render_webdav_right_pane(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        lan_url: &str,
        apply_label: &str,
        add_folder_label: &str,
        act: &mut UiActions,
    ) -> WebDavRightActions {
        let url_title = self.i18n.t("webdav-url-title");
        let copy_url_label = self.i18n.t("webdav-copy-url");
        let send_self_label = self.i18n.t("webdav-send-self");
        let auth_title = self.i18n.t("webdav-auth-title");
        let user_label = self.i18n.t("webdav-user-label");
        let pass_label = self.i18n.t("webdav-pass-label");
        let regen_pass_label = self.i18n.t("webdav-regen-pass");
        let copy_auth_label = self.i18n.t("webdav-copy-auth");
        let shares_title = self.i18n.t("webdav-shares-title");
        let shares_subtitle = self.i18n.t("webdav-shares-subtitle");
        let open_folder_label = self.i18n.t("action-open-dir");
        let pass_toggle_tip = if self.webdav.show_password {
            self.i18n.t("webdav-hide-pass")
        } else {
            self.i18n.t("webdav-show-pass")
        };
        let remove_label = self.i18n.t("webdav-remove-folder");
        let empty_title = self.i18n.t("webdav-empty-title");
        let empty_desc = self.i18n.t("webdav-empty-desc");
        let shares_snapshot = self.webdav.shares.clone();

        let mut out = WebDavRightActions::default();

        ui.scroll().fill().gap(12).children(|ui| {
            // Connection URL Card
            ui.column()
                .w_fill()
                .p(16)
                .gap(10)
                .rounded(crate::theme::layout::PANEL_RADIUS)
                .bg_gradient(pal.glass_gradient())
                .border(1, pal.glass_border)
                .shadow(18, 4, pal.glass_shadow)
                .children(|ui| {
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        icons::show(ui, BlinkIcon::Link, pal.primary);
                        ui.text(&url_title).text_size(14).font_semibold();
                        ui.spacer();
                        if tonal_pill_button(
                            ui,
                            &copy_url_label,
                            Some(BlinkIcon::Copy),
                            pal,
                            Some(pal.primary),
                            false,
                        ) {
                            act.copy_text = Some(lan_url.to_string());
                        }
                        if primary_pill_button(
                            ui,
                            &send_self_label,
                            Some(BlinkIcon::Forward),
                            pal,
                            true,
                            false,
                        ) {
                            out.send_self = true;
                        }
                    });
                    ui.row()
                        .w_fill()
                        .px(12)
                        .py(9)
                        .rounded(12)
                        .bg(pal.surface_container)
                        .border(0.5, pal.outline_variant)
                        .children(|ui| {
                            ui.text(lan_url)
                                .mono()
                                .selectable()
                                .text_size(13)
                                .font_medium()
                                .text_color(pal.on_surface);
                        });
                });

            // Credentials Card
            ui.column()
                .w_fill()
                .p(16)
                .gap(10)
                .rounded(crate::theme::layout::PANEL_RADIUS)
                .bg_gradient(pal.glass_gradient())
                .border(1, pal.glass_border)
                .shadow(18, 4, pal.glass_shadow)
                .children(|ui| {
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        icons::show(ui, BlinkIcon::Lock, pal.primary);
                        ui.text(&auth_title)
                            .truncate()
                            .text_size(14)
                            .font_semibold();
                    });

                    ui.row().w_fill().gap(12).items_center().children(|ui| {
                        ui.column().w_fill().gap(4).children(|ui| {
                            ui.text(&user_label)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                            let u_resp = ui.text_input(&mut self.webdav.username).w_fill();
                            if u_resp.submitted() {
                                out.save_auth = true;
                            }
                        });
                        ui.column().w_fill().gap(4).children(|ui| {
                            ui.text(&pass_label)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                            ui.row().w_fill().gap(6).items_center().children(|ui| {
                                let p_input = ui.text_input(&mut self.webdav.password).w_fill();
                                let p_resp = if self.webdav.show_password {
                                    p_input
                                } else {
                                    p_input.password()
                                };
                                if p_resp.submitted() {
                                    out.save_auth = true;
                                }
                                let eye_icon = if self.webdav.show_password {
                                    BlinkIcon::EyeOff
                                } else {
                                    BlinkIcon::Eye
                                };
                                if ui
                                    .button("")
                                    .icon(&icons::bmp(eye_icon, pal.on_surface_variant))
                                    .icon_only()
                                    .small()
                                    .ghost()
                                    .tooltip(&pass_toggle_tip)
                                    .clicked()
                                {
                                    out.toggle_show_pass = true;
                                }
                            });
                        });
                    });

                    ui.row().w_fill().justify_end().gap(8).children(|ui| {
                        if tonal_pill_button(
                            ui,
                            &copy_auth_label,
                            Some(BlinkIcon::Copy),
                            pal,
                            None,
                            false,
                        ) {
                            act.copy_text = Some(format!(
                                "URL: {lan_url}\nUser: {}\nPass: {}",
                                self.webdav.username, self.webdav.password
                            ));
                        }
                        if tonal_pill_button(
                            ui,
                            &regen_pass_label,
                            Some(BlinkIcon::RefreshCw),
                            pal,
                            None,
                            false,
                        ) {
                            out.regen_pass = true;
                        }
                        if tonal_pill_button(
                            ui,
                            apply_label,
                            Some(BlinkIcon::Check),
                            pal,
                            Some(pal.primary),
                            false,
                        ) {
                            out.save_auth = true;
                        }
                    });
                });

            // Shared Folders Card
            ui.column()
                .w_fill()
                .p(16)
                .gap(12)
                .rounded(crate::theme::layout::PANEL_RADIUS)
                .bg_gradient(pal.glass_gradient())
                .border(1, pal.glass_border)
                .shadow(18, 4, pal.glass_shadow)
                .children(|ui| {
                    ui.row().w_fill().items_center().gap(10).children(|ui| {
                        ui.column().w_fill().min_w(0).gap(2).children(|ui| {
                            ui.text(format!("{shares_title} ({})", shares_snapshot.len()))
                                .truncate()
                                .text_size(14)
                                .font_semibold();
                            ui.text(&shares_subtitle)
                                .truncate()
                                .text_size(11.5)
                                .text_color(pal.on_surface_variant);
                        });
                        if primary_pill_button(
                            ui,
                            add_folder_label,
                            Some(BlinkIcon::Plus),
                            pal,
                            true,
                            false,
                        ) {
                            out.pick_folder = true;
                        }
                    });

                    if shares_snapshot.is_empty() {
                        ui.column()
                            .w_fill()
                            .p(24)
                            .gap(6)
                            .items_center()
                            .rounded(14)
                            .bg(pal.surface_low)
                            .border(1, pal.outline_variant)
                            .children(|ui| {
                                icons::show(ui, BlinkIcon::FolderOpen, pal.on_surface_variant);
                                ui.text(&empty_title).text_size(13).font_semibold();
                                ui.text(&empty_desc)
                                    .text_size(11.5)
                                    .text_color(pal.on_surface_variant);
                            });
                    } else {
                        for (idx, share) in shares_snapshot.iter().enumerate() {
                            let path_str = share.root_path.to_string_lossy().into_owned();
                            ui.row()
                                .w_fill()
                                .p(12)
                                .gap(10)
                                .items_center()
                                .rounded(12)
                                .bg(pal.surface_low)
                                .border(1, pal.outline_variant)
                                .children(|ui| {
                                    ui.row()
                                        .w(34)
                                        .h(34)
                                        .rounded(10)
                                        .bg(pal.primary.alpha(0.12))
                                        .items_center()
                                        .justify_center()
                                        .children(|ui| {
                                            icons::show(ui, BlinkIcon::Folder, pal.primary);
                                        });
                                    ui.column().w_fill().min_w(0).gap(2).children(|ui| {
                                        ui.text(format!("/{}", share.alias))
                                            .truncate()
                                            .mono()
                                            .text_size(13)
                                            .font_semibold();
                                        ui.text(&path_str)
                                            .truncate()
                                            .tooltip(&path_str)
                                            .text_size(11)
                                            .text_color(pal.on_surface_variant);
                                    });
                                    if tonal_pill_button(
                                        ui,
                                        &open_folder_label,
                                        None,
                                        pal,
                                        None,
                                        false,
                                    ) {
                                        act.open_path = Some(share.root_path.clone());
                                    }
                                    if ui
                                        .button(&remove_label)
                                        .icon(&icons::bmp(BlinkIcon::Trash2, pal.error))
                                        .small()
                                        .ghost()
                                        .clicked()
                                    {
                                        out.remove_share_idx = Some(idx);
                                    }
                                });
                        }
                    }
                });
        });

        out
    }
}
