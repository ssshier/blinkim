//! Settings tab 4: Identity & About (Device Identity, Protocol Info, App Update).

use crate::icons::BlinkIcon;
use crate::state::{BlinkApp, UiActions};
use crate::theme::{primary_pill_button, tonal_pill_button, DshPalette};
use cpui::Ui;

impl BlinkApp {
    pub(super) fn render_settings_about_tab(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        cat_about: &str,
        self_fp: &str,
        act: &mut UiActions,
    ) {
        let identity_title = self.i18n.t("settings-identity-title");
        let action_copy_fp = self.i18n.t("action-copy-fp");
        let e2ee_desc = self.i18n.t("e2ee-channel-desc");
        let protocol_version = self.i18n.t("protocol-version");

        ui.column().gap(4).children(|ui| {
            ui.text(cat_about).text_size(20).font_semibold();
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

        self.render_settings_update_card(ui, pal);
    }
}
