//! Modal dialogs: Global Command Palette (`Ctrl/Cmd+K`) and New Group / Manual QUIC Connect.

use crate::icons::{self, BlinkIcon};
use crate::state::{fit_image_size, BlinkApp, UiActions};
use crate::theme::DshPalette;
use blink_core::{ConversationType, DeviceId};
use cpui::{Shortcut, Ui};

impl BlinkApp {
    pub(crate) fn render_dialogs(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        act: &mut UiActions,
    ) {
        self.render_palette(ui, pal, act);

        // ================================================================
        // DIALOG 2: New Encrypted Group / Manual IP:Port Peer
        // ================================================================
        if act.open_new_dialog {
            ui.open_dialog("new_chat_dialog");
        }
        let dialog_new_title = self.i18n.t("dialog-new-title");
        let dialog_group_label = self.i18n.t("dialog-group-label");
        let dialog_group_placeholder = self.i18n.t("dialog-group-placeholder");
        let dialog_select_members = self.i18n.t("dialog-select-members");
        let dialog_no_invite_devices = self.i18n.t("dialog-no-invite-devices");
        let action_create_group = self.i18n.t("action-create-group");
        let dialog_manual_label = self.i18n.t("dialog-manual-label");
        let action_quic_connect = self.i18n.t("action-quic-connect");
        let toast_group_created = self.i18n.t("toast-group-created");

        ui.dialog("new_chat_dialog")
            .title(&dialog_new_title)
            .children(|ui| {
                ui.column().w(440).gap(14).children(|ui| {
                    ui.column()
                        .w_fill()
                        .p(12)
                        .gap(8)
                        .rounded(12)
                        .bg(pal.surface_container)
                        .children(|ui| {
                            ui.text(&dialog_group_label).font_semibold();
                            ui.text_input(&mut self.new_group_title)
                                .placeholder(&dialog_group_placeholder)
                                .w_fill();
                            ui.text(&dialog_select_members)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                            if self.discovered_devices.is_empty() {
                                ui.text(&dialog_no_invite_devices)
                                    .text_size(11)
                                    .text_color(pal.on_surface_variant);
                            } else {
                                ui.column().w_fill().gap(4).children(|ui| {
                                    for dev in &self.discovered_devices {
                                        let picked =
                                            self.new_group_selected.contains(&dev.device_id);
                                        let row_bg = if picked {
                                            pal.primary_container
                                        } else {
                                            pal.surface
                                        };
                                        let border_col = if picked {
                                            pal.primary
                                        } else {
                                            pal.outline_variant
                                        };
                                        let (_, resp) = ui
                                            .row()
                                            .w_fill()
                                            .px(10)
                                            .py(7)
                                            .gap(8)
                                            .items_center()
                                            .rounded(10)
                                            .bg(row_bg)
                                            .border(1, border_col)
                                            .children_with_response(|ui| {
                                                icons::show(
                                                    ui,
                                                    if picked {
                                                        BlinkIcon::SquareCheck
                                                    } else {
                                                        BlinkIcon::User
                                                    },
                                                    if picked {
                                                        pal.primary
                                                    } else {
                                                        pal.on_surface_variant
                                                    },
                                                );
                                                ui.text(&dev.nickname)
                                                    .truncate()
                                                    .text_size(12)
                                                    .font_semibold();
                                                ui.spacer();
                                                ui.text(dev.device_id.short_fingerprint())
                                                    .mono()
                                                    .text_size(11)
                                                    .text_color(pal.on_surface_variant);
                                            });
                                        if resp.hovered() {
                                            ui.set_cursor(cpui::CursorIcon::Pointer);
                                        }
                                        if resp.clicked() {
                                            if picked {
                                                self.new_group_selected.remove(&dev.device_id);
                                            } else {
                                                self.new_group_selected.insert(dev.device_id);
                                            }
                                        }
                                    }
                                });
                            }
                            if ui.button(&action_create_group).primary().clicked() {
                                let title = self.new_group_title.trim().to_string();
                                if !title.is_empty() {
                                    let peer_ids: Vec<DeviceId> =
                                        self.new_group_selected.iter().copied().collect();
                                    if let Ok(g) = self.client.create_group(title, peer_ids) {
                                        act.select_conv = Some(g.conv_id);
                                        self.new_group_title.clear();
                                        self.new_group_selected.clear();
                                        self.toast_msg = Some(toast_group_created.clone());
                                        ui.close_dialog("new_chat_dialog");
                                    }
                                }
                            }
                        });

                    ui.column()
                        .w_fill()
                        .p(12)
                        .gap(8)
                        .rounded(12)
                        .bg(pal.surface_container)
                        .children(|ui| {
                            ui.text(&dialog_manual_label).font_semibold();
                            ui.text_input(&mut self.manual_peer_addr)
                                .placeholder("192.168.1.24:4433")
                                .w_fill();
                            if ui.button(&action_quic_connect).outline().clicked() {
                                act.connect_manual = true;
                                ui.close_dialog("new_chat_dialog");
                            }
                        });
                });
            });

        // ================================================================
        // DIALOG 3: Invite Devices to Active Group
        // ================================================================
        if act.open_invite_dialog {
            self.invite_group_selected.clear();
            ui.open_dialog("invite_group_dialog");
        }
        let dialog_invite_title = self.i18n.t("dialog-invite-title");
        let action_confirm_invite = self.i18n.t("action-confirm-invite");

        ui.dialog("invite_group_dialog")
            .title(&dialog_invite_title)
            .children(|ui| {
                ui.column().w(420).gap(12).children(|ui| {
                    ui.text(&dialog_select_members)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);

                    let candidates: Vec<_> = self
                        .discovered_devices
                        .iter()
                        .filter(|d| !self.active_members.contains(&d.device_id))
                        .cloned()
                        .collect();

                    if candidates.is_empty() {
                        ui.text(&dialog_no_invite_devices)
                            .text_size(12)
                            .text_color(pal.on_surface_variant);
                    } else {
                        ui.column().w_fill().gap(6).children(|ui| {
                            for dev in &candidates {
                                let picked = self.invite_group_selected.contains(&dev.device_id);
                                let row_bg = if picked {
                                    pal.primary_container
                                } else {
                                    pal.surface_container
                                };
                                let border_col = if picked {
                                    pal.primary
                                } else {
                                    pal.outline_variant
                                };
                                let (_, resp) = ui
                                    .row()
                                    .w_fill()
                                    .px(12)
                                    .py(8)
                                    .gap(8)
                                    .items_center()
                                    .rounded(10)
                                    .bg(row_bg)
                                    .border(1, border_col)
                                    .children_with_response(|ui| {
                                        icons::show(
                                            ui,
                                            if picked {
                                                BlinkIcon::SquareCheck
                                            } else {
                                                BlinkIcon::User
                                            },
                                            if picked {
                                                pal.primary
                                            } else {
                                                pal.on_surface_variant
                                            },
                                        );
                                        ui.text(&dev.nickname)
                                            .truncate()
                                            .text_size(13)
                                            .font_semibold();
                                        ui.spacer();
                                        ui.text(dev.device_id.short_fingerprint())
                                            .mono()
                                            .text_size(11)
                                            .text_color(pal.on_surface_variant);
                                    });
                                if resp.hovered() {
                                    ui.set_cursor(cpui::CursorIcon::Pointer);
                                }
                                if resp.clicked() {
                                    if picked {
                                        self.invite_group_selected.remove(&dev.device_id);
                                    } else {
                                        self.invite_group_selected.insert(dev.device_id);
                                    }
                                }
                            }
                        });

                        if ui.button(&action_confirm_invite).primary().clicked() {
                            if let Some(cid) = self.active_conv {
                                let ids: Vec<DeviceId> =
                                    self.invite_group_selected.iter().copied().collect();
                                if !ids.is_empty() {
                                    act.invite_group_members = Some((cid, ids));
                                    ui.close_dialog("invite_group_dialog");
                                }
                            }
                        }
                    }
                });
            });

        // ================================================================
        // DIALOG 4: Image Preview Modal
        // ================================================================
        if let Some(preview) = act.open_image_preview.take() {
            self.preview_image = Some(preview);
            self.preview_zoom = 1.0;
            ui.open_dialog("image_preview_dialog");
        }
        let dialog_image_preview_title = self.i18n.t("dialog-image-preview-title");
        let action_copy_image = self.i18n.t("action-copy-image");
        let action_open_file = self.i18n.t("action-open-file");
        let action_close = self.i18n.t("action-close");
        let image_unavailable = self.i18n.t("image-unavailable");
        let image_zoom_in = self.i18n.t("image-zoom-in");
        let image_zoom_out = self.i18n.t("image-zoom-out");
        let image_zoom_reset = self.i18n.t("image-zoom-reset");

        ui.dialog("image_preview_dialog")
            .title(&dialog_image_preview_title)
            .children(|ui| {
                if let Some(preview) = self.preview_image.clone() {
                    if ui.shortcut_pressed(Shortcut::command('='))
                        || ui.shortcut_pressed(Shortcut::command('+'))
                    {
                        self.preview_zoom = step_zoom(self.preview_zoom, true);
                    } else if ui.shortcut_pressed(Shortcut::command('-')) {
                        self.preview_zoom = step_zoom(self.preview_zoom, false);
                    } else if ui.shortcut_pressed(Shortcut::command('0')) {
                        self.preview_zoom = 1.0;
                    }
                    let zoom = self.preview_zoom.clamp(0.5, 4.0);
                    let bmp = self.get_or_load_bitmap(&preview.blake3_hash);
                    // cpui 0.3 caps a dialog at 512 logical pixels, including padding.
                    let (win_w, win_h) = ui.window_size();
                    let max_w = ((win_w - 32.0).min(512.0) - 5.0 * ui.theme().spacing - 20.0)
                        .max(120.0);
                    let max_h = (win_h - 212.0).clamp(48.0, 520.0);
                    ui.column().w_fill().gap(12).children(|ui| {
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            icons::show(ui, BlinkIcon::Image, pal.accent_blue);
                            ui.text(&preview.title)
                                .truncate()
                                .font_semibold()
                                .text_size(13);
                            ui.spacer();
                            if let Some(ref b) = bmp {
                                let (sw, sh) = b.size();
                                ui.text(format!("{sw} × {sh}"))
                                    .mono()
                                    .text_size(11)
                                    .text_color(pal.on_surface_variant);
                            }
                        });

                        let mut toggle_double_zoom = false;
                        ui.column()
                            .w_fill()
                            .p(8)
                            .items_center()
                            .justify_center()
                            .rounded(12)
                            .bg(pal.surface_container)
                            .border(1, pal.outline_variant)
                            .children(|ui| {
                                if let Some(ref b) = bmp {
                                    let (sw, sh) = b.size();
                                    let (base_w, base_h) = fit_image_size(sw, sh, max_w, max_h);
                                    let w = (base_w * zoom).round().max(1.0);
                                    let h = (base_h * zoom).round().max(1.0);
                                    if w > max_w + 1.0 || h > max_h + 1.0 {
                                        let view_w = max_w.min(w);
                                        let view_h = max_h.min(h);
                                        ui.scroll().w(view_w).h(view_h).children(|ui| {
                                            ui.scroll()
                                                .flex_row()
                                                .w(view_w)
                                                .h(h.max(view_h))
                                                .children(|ui| {
                                                    if ui
                                                        .image(b)
                                                        .size(w, h)
                                                        .alt(&preview.title)
                                                        .double_clicked()
                                                    {
                                                        toggle_double_zoom = true;
                                                    }
                                                });
                                        });
                                    } else if ui
                                        .image(b)
                                        .size(w, h)
                                        .alt(&preview.title)
                                        .double_clicked()
                                    {
                                        toggle_double_zoom = true;
                                    }
                                } else {
                                    ui.column().py(40).items_center().gap(6).children(|ui| {
                                        icons::show(ui, BlinkIcon::Image, pal.on_surface_variant);
                                        ui.text(&image_unavailable)
                                            .text_size(12)
                                            .text_color(pal.on_surface_variant);
                                    });
                                }
                            });
                        if toggle_double_zoom {
                            self.preview_zoom = if (zoom - 1.0).abs() < 0.05 { 2.0 } else { 1.0 };
                        }

                        ui.row().w_fill().gap(6).items_center().children(|ui| {
                            if bmp.is_some() {
                                if ui
                                    .button("")
                                    .icon(&icons::bmp(BlinkIcon::Minus, pal.on_surface))
                                    .icon_only()
                                    .small()
                                    .outline()
                                    .tooltip(&image_zoom_out)
                                    .disabled(zoom <= 0.5)
                                    .clicked()
                                {
                                    self.preview_zoom = step_zoom(zoom, false);
                                }
                                if ui
                                    .button(format!("{}%", (zoom * 100.0).round() as i32))
                                    .small()
                                    .ghost()
                                    .tooltip(&image_zoom_reset)
                                    .clicked()
                                {
                                    self.preview_zoom = 1.0;
                                }
                                if ui
                                    .button("")
                                    .icon(&icons::bmp(BlinkIcon::Plus, pal.on_surface))
                                    .icon_only()
                                    .small()
                                    .outline()
                                    .tooltip(&image_zoom_in)
                                    .disabled(zoom >= 4.0)
                                    .clicked()
                                {
                                    self.preview_zoom = step_zoom(zoom, true);
                                }
                                if ui
                                    .button(&action_copy_image)
                                    .icon(&icons::bmp(BlinkIcon::Copy, pal.on_primary))
                                    .small()
                                    .primary()
                                    .clicked()
                                {
                                    act.copy_image_blob = Some(preview.blake3_hash);
                                }
                            }
                            if let Some(lp) = preview.local_path.clone() {
                                if ui
                                    .button(&action_open_file)
                                    .icon(&icons::bmp(BlinkIcon::Folder, pal.on_surface))
                                    .small()
                                    .outline()
                                    .clicked()
                                {
                                    act.open_path = Some(lp);
                                }
                            }
                            ui.spacer();
                            if ui.button(&action_close).small().ghost().clicked() {
                                self.preview_image = None;
                                self.preview_zoom = 1.0;
                                ui.close_dialog("image_preview_dialog");
                            }
                        });
                    });
                }
            });

        // ================================================================
        // DIALOG 5: Forward Message Target Picker
        // ================================================================
        if let Some(mid) = act.open_forward_msg.take() {
            self.forward_msg_id = Some(mid);
            ui.open_dialog("forward_msg_dialog");
        }
        let dialog_forward_title = self.i18n.t("dialog-forward-title");
        let dialog_forward_desc = self.i18n.t("dialog-forward-desc");

        ui.dialog("forward_msg_dialog")
            .title(&dialog_forward_title)
            .children(|ui| {
                ui.column().w(400).gap(10).children(|ui| {
                    ui.text(&dialog_forward_desc)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                    let convs = self.conversations.clone();
                    let list_h = ((convs.len().max(1) as f32) * 44.0).min(320.0);
                    ui.scroll().w_fill().h(list_h).gap(4).children(|ui| {
                        for c in &convs {
                            let icon = match c.conv_type {
                                ConversationType::SelfCluster => BlinkIcon::Bookmark,
                                ConversationType::Group => BlinkIcon::Users,
                                ConversationType::Chat => BlinkIcon::User,
                            };
                            let (_, resp) = ui
                                .row()
                                .w_fill()
                                .px(10)
                                .py(8)
                                .gap(8)
                                .items_center()
                                .rounded(10)
                                .bg(pal.surface)
                                .border(1, pal.outline_variant)
                                .children_with_response(|ui| {
                                    icons::show(ui, icon, pal.on_surface_variant);
                                    ui.text(&c.title).truncate().text_size(13).font_semibold();
                                    ui.spacer();
                                    if c.pinned {
                                        icons::show(ui, BlinkIcon::Pin, pal.on_surface_variant);
                                    }
                                });
                            if resp.hovered() {
                                ui.set_cursor(cpui::CursorIcon::Pointer);
                            }
                            if resp.clicked() {
                                if let Some(mid) = self.forward_msg_id.take() {
                                    act.forward_msg_to = Some((mid, c.conv_id));
                                }
                                ui.close_dialog("forward_msg_dialog");
                            }
                        }
                    });
                    ui.row().w_fill().children(|ui| {
                        ui.spacer();
                        if ui.button(&action_close).ghost().clicked() {
                            self.forward_msg_id = None;
                            ui.close_dialog("forward_msg_dialog");
                        }
                    });
                });
            });

        // ================================================================
        // DIALOG 6: Add / Edit TOTP Entry
        // ================================================================
        if act.open_totp_add {
            self.totp_edit_id = None;
            self.totp_form_issuer.clear();
            self.totp_form_account.clear();
            self.totp_form_secret.clear();
            self.totp_form_note.clear();
            self.totp_form_algorithm = 0;
            self.totp_form_digits = 6;
            self.totp_form_period = 30;
            ui.open_dialog("totp_form_dialog");
        }
        if let Some(edit_id) = act.open_totp_edit.take() {
            if let Some(entry) = self.totp_codes.iter().find(|c| c.id == edit_id).cloned() {
                self.totp_edit_id = Some(edit_id);
                self.totp_form_issuer = entry.issuer;
                self.totp_form_account = entry.account;
                self.totp_form_secret.clear();
                self.totp_form_note = entry.note;
                self.totp_form_algorithm = entry.algorithm as u8;
                self.totp_form_digits = entry.digits;
                self.totp_form_period = entry.period;
                ui.open_dialog("totp_form_dialog");
            }
        }
        let is_edit_totp = self.totp_edit_id.is_some();
        let totp_dlg_title = self.i18n.t(if is_edit_totp {
            "totp-edit-title"
        } else {
            "totp-add-manual"
        });
        let action_cancel = self.i18n.t("action-cancel");
        let lbl_issuer = self.i18n.t("totp-field-issuer");
        let ph_issuer = self.i18n.t("totp-field-issuer-ph");
        let lbl_account = self.i18n.t("totp-field-account");
        let ph_account = self.i18n.t("totp-field-account-ph");
        let lbl_secret = self.i18n.t("totp-field-secret");
        let ph_secret = self.i18n.t("totp-field-secret-ph");
        let lbl_note = self.i18n.t("totp-field-note");
        let ph_note = self.i18n.t("totp-field-note-ph");
        let lbl_alg = self.i18n.t("totp-field-algorithm");
        let lbl_digits = self.i18n.t("totp-field-digits");
        let lbl_period = self.i18n.t("totp-field-period");
        let lbl_save = self.i18n.t("totp-save");
        let lbl_delete = self.i18n.t("totp-delete");

        ui.dialog("totp_form_dialog")
            .title(&totp_dlg_title)
            .children(|ui| {
                ui.column().w(440).gap(14).children(|ui| {
                    ui.column()
                        .w_fill()
                        .p(12)
                        .gap(8)
                        .rounded(12)
                        .bg(pal.surface_container)
                        .children(|ui| {
                    ui.text(&lbl_issuer)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                    ui.text_input(&mut self.totp_form_issuer)
                        .placeholder(&ph_issuer)
                        .w_fill();

                    ui.text(&lbl_account)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                    ui.text_input(&mut self.totp_form_account)
                        .placeholder(&ph_account)
                        .w_fill();

                    if !is_edit_totp {
                        ui.text(&lbl_secret)
                            .text_size(12)
                            .text_color(pal.on_surface_variant);
                        ui.text_input(&mut self.totp_form_secret)
                            .placeholder(&ph_secret)
                            .w_fill();

                        ui.row().w_fill().items_center().gap(6).children(|ui| {
                            ui.text(&lbl_alg)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                            for (val, name) in [(0u8, "SHA-1"), (1u8, "SHA-256"), (2u8, "SHA-512")] {
                                let b = if self.totp_form_algorithm == val {
                                    ui.button(name).small().primary()
                                } else {
                                    ui.button(name).small().outline()
                                };
                                if b.clicked() {
                                    self.totp_form_algorithm = val;
                                }
                            }
                        });

                        ui.row().w_fill().items_center().gap(6).children(|ui| {
                            ui.text(&lbl_digits)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                            for d in [6u8, 8u8] {
                                let label = format!("{d}");
                                let b = if self.totp_form_digits == d {
                                    ui.button(&label).small().primary()
                                } else {
                                    ui.button(&label).small().outline()
                                };
                                if b.clicked() {
                                    self.totp_form_digits = d;
                                }
                            }
                            ui.spacer();
                            ui.text(&lbl_period)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                            for p in [30u32, 60u32] {
                                let label = format!("{p}s");
                                let b = if self.totp_form_period == p {
                                    ui.button(&label).small().primary()
                                } else {
                                    ui.button(&label).small().outline()
                                };
                                if b.clicked() {
                                    self.totp_form_period = p;
                                }
                            }
                        });
                    }

                    ui.text(&lbl_note)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                    ui.text_input(&mut self.totp_form_note)
                        .placeholder(&ph_note)
                        .w_fill();
                        });

                    ui.row().w_fill().gap(8).children(|ui| {
                        ui.spacer();
                        if ui.button(&action_cancel).ghost().clicked() {
                            self.totp_form_secret.clear();
                            self.totp_edit_id = None;
                            ui.close_dialog("totp_form_dialog");
                        }
                        if ui.button(&lbl_save).primary().clicked() {
                            let res = if let Some(edit_id) = self.totp_edit_id {
                                let pinned = self
                                    .totp_codes
                                    .iter()
                                    .find(|c| c.id == edit_id)
                                    .map(|c| c.pinned)
                                    .unwrap_or(false);
                                self.client
                                    .update_totp_entry(
                                        edit_id,
                                        self.totp_form_issuer.clone(),
                                        self.totp_form_account.clone(),
                                        self.totp_form_note.clone(),
                                        pinned,
                                    )
                                    .map(|_| "totp-toast-updated")
                            } else {
                                let raw_secret = self.totp_form_secret.trim().to_string();
                                if raw_secret.to_ascii_lowercase().starts_with("otpauth://") {
                                    let iss_ov = (!self.totp_form_issuer.trim().is_empty())
                                        .then(|| self.totp_form_issuer.clone());
                                    let acc_ov = (!self.totp_form_account.trim().is_empty())
                                        .then(|| self.totp_form_account.clone());
                                    self.client
                                        .add_totp_from_uri(
                                            &raw_secret,
                                            iss_ov,
                                            acc_ov,
                                            self.totp_form_note.clone(),
                                        )
                                        .map(|_| "totp-toast-added")
                                } else {
                                    self.client
                                        .add_totp_manual(
                                            self.totp_form_issuer.clone(),
                                            self.totp_form_account.clone(),
                                            raw_secret,
                                            blink_core::TotpAlgorithm::from_u8(
                                                self.totp_form_algorithm,
                                            ),
                                            self.totp_form_digits,
                                            self.totp_form_period,
                                            self.totp_form_note.clone(),
                                        )
                                        .map(|_| "totp-toast-added")
                                }
                            };
                            match res {
                                Ok(toast_key) => {
                                    self.totp_form_secret.clear();
                                    self.totp_edit_id = None;
                                    self.refresh_totp();
                                    self.toast_msg = Some(self.i18n.t(toast_key));
                                    ui.close_dialog("totp_form_dialog");
                                }
                                Err(e) => {
                                    self.toast_msg = Some(e.to_string());
                                }
                            }
                        }
                    });
                });
            });

        // ================================================================
        // DIALOG 7: Confirm Delete TOTP Entry
        // ================================================================
        if let Some(target) = act.open_totp_delete.take() {
            self.totp_delete_target = Some(target);
            ui.open_dialog("totp_delete_dialog");
        }
        let totp_del_title = self.i18n.t("totp-delete-title");
        let totp_del_desc = self.i18n.t("totp-delete-desc");
        ui.dialog("totp_delete_dialog")
            .title(&totp_del_title)
            .children(|ui| {
                ui.column().w(380).gap(12).children(|ui| {
                    if let Some((_, ref name)) = self.totp_delete_target {
                        ui.text(name).font_semibold().text_size(14);
                    }
                    ui.text(&totp_del_desc)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                    ui.row().w_fill().gap(8).children(|ui| {
                        ui.spacer();
                        if ui.button(&action_cancel).ghost().clicked() {
                            self.totp_delete_target = None;
                            ui.close_dialog("totp_delete_dialog");
                        }
                        if ui.button(&lbl_delete).danger().clicked() {
                            if let Some((id, _)) = self.totp_delete_target.take() {
                                match self.client.delete_totp_entry(id) {
                                    Ok(_) => {
                                        self.refresh_totp();
                                        self.toast_msg = Some(self.i18n.t("totp-toast-deleted"));
                                    }
                                    Err(e) => self.toast_msg = Some(e.to_string()),
                                }
                            }
                            ui.close_dialog("totp_delete_dialog");
                        }
                    });
                });
            });
    }
}

fn step_zoom(current: f32, zoom_in: bool) -> f32 {
    let step = if zoom_in {
        if current >= 2.0 { 0.5 } else { 0.25 }
    } else if current > 2.0 {
        0.5
    } else {
        0.25
    };
    let next = if zoom_in {
        current + step
    } else {
        current - step
    };
    ((next * 4.0).round() / 4.0).clamp(0.5, 4.0)
}
