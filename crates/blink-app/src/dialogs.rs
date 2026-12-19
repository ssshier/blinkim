//! Modal dialogs: Global Command Palette (`Ctrl/Cmd+K`) and New Group / Manual QUIC Connect.

use crate::icons::{self, BlinkIcon};
use crate::state::{fit_image_size, parse_totp_batch_uris, BlinkApp, UiActions};
use crate::theme::{
    check_circle, destructive_pill_button, primary_pill_button, segmented_option,
    tonal_pill_button, DshPalette,
};
use blink_core::{ConversationType, DeviceId};
use cpui::{FileDialog, FileDialogOutcome, Shortcut, Ui};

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
                ui.column().w(420).gap(16).children(|ui| {
                    ui.column()
                        .w_fill()
                        .gap(8)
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
                                let dark = pal.is_dark();
                                ui.column().w_fill().gap(6).children(|ui| {
                                    for dev in &self.discovered_devices {
                                        let picked =
                                            self.new_group_selected.contains(&dev.device_id);
                                        let row_bg = if picked {
                                            pal.tint_soft(dark)
                                        } else {
                                            pal.surface_high
                                        };
                                        let border_col = if picked {
                                            pal.tint_border(dark)
                                        } else {
                                            pal.subtle_border(dark)
                                        };
                                        let (_, resp) = ui
                                            .row()
                                            .w_fill()
                                            .px(12)
                                            .py(8)
                                            .gap(10)
                                            .items_center()
                                            .rounded(12)
                                            .bg(row_bg)
                                            .border(if picked { 1.0 } else { 0.5 }, border_col)
                                            .children_with_response(|ui| {
                                                check_circle(ui, picked, pal);
                                                ui.text(&dev.nickname)
                                                    .truncate()
                                                    .text_size(12.5)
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
                            ui.row().w_fill().children(|ui| {
                                ui.spacer();
                                let can_create = !self.new_group_title.trim().is_empty();
                                if primary_pill_button(
                                    ui,
                                    &action_create_group,
                                    None,
                                    pal,
                                    can_create,
                                    false,
                                ) {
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
                        });

                    ui.column()
                        .w_fill()
                        .h(1)
                        .bg(pal.outline_variant)
                        .children(|_| {});

                    ui.column()
                        .w_fill()
                        .gap(8)
                        .children(|ui| {
                            ui.text(&dialog_manual_label).font_semibold();
                            ui.row().w_fill().gap(8).items_center().children(|ui| {
                                ui.column().fill().children(|ui| {
                                    ui.text_input(&mut self.manual_peer_addr)
                                        .placeholder("192.168.1.24:4433")
                                        .w_fill();
                                });
                                if tonal_pill_button(
                                    ui,
                                    &action_quic_connect,
                                    None,
                                    pal,
                                    Some(pal.primary),
                                    false,
                                ) {
                                    act.connect_manual = true;
                                    ui.close_dialog("new_chat_dialog");
                                }
                            });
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
                        let dark = pal.is_dark();
                        ui.column().w_fill().gap(6).children(|ui| {
                            for dev in &candidates {
                                let picked = self.invite_group_selected.contains(&dev.device_id);
                                let row_bg = if picked {
                                    pal.tint_soft(dark)
                                } else {
                                    pal.surface_high
                                };
                                let border_col = if picked {
                                    pal.tint_border(dark)
                                } else {
                                    pal.subtle_border(dark)
                                };
                                let (_, resp) = ui
                                    .row()
                                    .w_fill()
                                    .px(12)
                                    .py(8)
                                    .gap(10)
                                    .items_center()
                                    .rounded(12)
                                    .bg(row_bg)
                                    .border(if picked { 1.0 } else { 0.5 }, border_col)
                                    .children_with_response(|ui| {
                                        check_circle(ui, picked, pal);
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

                        if primary_pill_button(
                            ui,
                            &action_confirm_invite,
                            None,
                            pal,
                            !self.invite_group_selected.is_empty(),
                            false,
                        ) {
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
                    let bmp = self.get_or_load_preview_bitmap(&preview.blake3_hash);
                    // cpui 0.3 caps a dialog at 512 logical pixels, including padding.
                    let (win_w, win_h) = ui.window_size();
                    let max_w = ((win_w - 32.0).min(512.0) - 5.0 * ui.theme().spacing - 20.0)
                        .max(120.0);
                    let max_h = (win_h - 212.0).clamp(48.0, 520.0);
                    ui.column().w_fill().gap(12).children(|ui| {
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            icons::show(ui, BlinkIcon::Image, pal.primary);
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
                                if tonal_pill_button(
                                    ui,
                                    "−",
                                    None,
                                    pal,
                                    if zoom <= 0.5 {
                                        Some(pal.on_surface_variant.alpha(0.4))
                                    } else {
                                        None
                                    },
                                    false,
                                ) && zoom > 0.5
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
                                if tonal_pill_button(
                                    ui,
                                    "+",
                                    None,
                                    pal,
                                    if zoom >= 4.0 {
                                        Some(pal.on_surface_variant.alpha(0.4))
                                    } else {
                                        None
                                    },
                                    false,
                                ) && zoom < 4.0
                                {
                                    self.preview_zoom = step_zoom(zoom, true);
                                }
                                if primary_pill_button(
                                    ui,
                                    &action_copy_image,
                                    Some(BlinkIcon::Copy),
                                    pal,
                                    true,
                                    false,
                                ) {
                                    act.copy_image_blob = Some(preview.blake3_hash);
                                }
                            }
                            if let Some(lp) = preview.local_path.clone() {
                                if tonal_pill_button(
                                    ui,
                                    &action_open_file,
                                    Some(BlinkIcon::Folder),
                                    pal,
                                    None,
                                    false,
                                ) {
                                    act.open_path = Some(lp);
                                }
                            }
                            ui.spacer();
                            if tonal_pill_button(ui, &action_close, None, pal, None, false) {
                                self.clear_image_preview();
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

                        let dark = pal.is_dark();
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            ui.text(&lbl_alg)
                                .text_size(11)
                                .text_color(pal.on_surface_variant);
                            ui.row()
                                .fill()
                                .p(3)
                                .gap(3)
                                .rounded(11)
                                .bg(pal.control_track(dark))
                                .border(0.5, pal.subtle_border(dark))
                                .children(|ui| {
                                    for (val, name) in
                                        [(0u8, "SHA-1"), (1u8, "SHA-256"), (2u8, "SHA-512")]
                                    {
                                        if segmented_option(
                                            ui,
                                            name,
                                            self.totp_form_algorithm == val,
                                            pal,
                                        ) {
                                            self.totp_form_algorithm = val;
                                        }
                                    }
                                });
                        });

                        ui.row().w_fill().items_center().gap(10).children(|ui| {
                            ui.row().fill().items_center().gap(6).children(|ui| {
                                ui.text(&lbl_digits)
                                    .text_size(11)
                                    .text_color(pal.on_surface_variant);
                                ui.row()
                                    .fill()
                                    .p(3)
                                    .gap(3)
                                    .rounded(11)
                                    .bg(pal.control_track(dark))
                                    .border(0.5, pal.subtle_border(dark))
                                    .children(|ui| {
                                        for d in [6u8, 8u8] {
                                            let label = format!("{d}");
                                            if segmented_option(
                                                ui,
                                                &label,
                                                self.totp_form_digits == d,
                                                pal,
                                            ) {
                                                self.totp_form_digits = d;
                                            }
                                        }
                                    });
                            });
                            ui.row().fill().items_center().gap(6).children(|ui| {
                                ui.text(&lbl_period)
                                    .text_size(11)
                                    .text_color(pal.on_surface_variant);
                                ui.row()
                                    .fill()
                                    .p(3)
                                    .gap(3)
                                    .rounded(11)
                                    .bg(pal.control_track(dark))
                                    .border(0.5, pal.subtle_border(dark))
                                    .children(|ui| {
                                        for p in [30u32, 60u32] {
                                            let label = format!("{p}s");
                                            if segmented_option(
                                                ui,
                                                &label,
                                                self.totp_form_period == p,
                                                pal,
                                            ) {
                                                self.totp_form_period = p;
                                            }
                                        }
                                    });
                            });
                        });
                    }

                    ui.text(&lbl_note)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                    ui.text_input(&mut self.totp_form_note)
                        .placeholder(&ph_note)
                        .w_fill();
                        });

                    ui.row().w_fill().gap(10).children(|ui| {
                        ui.column().fill().children(|ui| {
                            if tonal_pill_button(ui, &action_cancel, None, pal, None, true) {
                                self.totp_form_secret.clear();
                                self.totp_edit_id = None;
                                ui.close_dialog("totp_form_dialog");
                            }
                        });
                        ui.column().fill().children(|ui| {
                        if primary_pill_button(ui, &lbl_save, None, pal, true, true) {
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
                    ui.row().w_fill().gap(10).children(|ui| {
                        ui.column().fill().children(|ui| {
                            if tonal_pill_button(ui, &action_cancel, None, pal, None, true) {
                                self.totp_delete_target = None;
                                ui.close_dialog("totp_delete_dialog");
                            }
                        });
                        ui.column().fill().children(|ui| {
                            if destructive_pill_button(ui, &lbl_delete, None, pal, true) {
                                if let Some((id, _)) = self.totp_delete_target.take() {
                                    match self.client.delete_totp_entry(id) {
                                        Ok(_) => {
                                            self.refresh_totp();
                                            self.toast_msg =
                                                Some(self.i18n.t("totp-toast-deleted"));
                                        }
                                        Err(e) => self.toast_msg = Some(e.to_string()),
                                    }
                                }
                                ui.close_dialog("totp_delete_dialog");
                            }
                        });
                    });
                });
            });

        // ================================================================
        // DIALOG 8: One-Tap QR Direct-Connect & Pairing
        // ================================================================
        if act.open_pairing_qr {
            self.regenerate_pairing_qr();
            if self.pairing_qr_uri.is_some() {
                ui.open_dialog("pairing_qr_dialog");
            }
        }
        if self.pairing_qr_uri.is_none() {
            ui.close_dialog("pairing_qr_dialog");
        }
        let pair_qr_title = self.i18n.t("pair-qr-title");
        let pair_qr_desc = self.i18n.t("pair-qr-desc");
        let pair_qr_allow_self = self.i18n.t("pair-qr-allow-self");
        let pair_qr_refresh = self.i18n.t("pair-qr-refresh");
        let pair_qr_copy_uri = self.i18n.t("pair-qr-copy-uri");
        let pair_qr_uri_copied = self.i18n.t("pair-qr-uri-copied");

        ui.dialog("pairing_qr_dialog")
            .title(&pair_qr_title)
            .children(|ui| {
                ui.column().w_fill().gap(12).children(|ui| {
                    ui.text(&pair_qr_desc)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);

                    if let Some(ref bmp) = self.pairing_qr_bitmap {
                        ui.column()
                            .w_fill()
                            .items_center()
                            .gap(8)
                            .children(|ui| {
                                ui.column()
                                    .p(12)
                                    .rounded(14)
                                    .bg(cpui::Color::hex(0xFFFFFF))
                                    .border(1, pal.outline_variant)
                                    .items_center()
                                    .justify_center()
                                    .children(|ui| {
                                        ui.image(bmp).size(220.0, 220.0).alt(&pair_qr_title);
                                    });
                                if let Some(ref addr) = self.pairing_qr_addr {
                                    ui.row()
                                        .px(10)
                                        .py(4)
                                        .rounded(999)
                                        .bg(pal.surface_container)
                                        .border(1, pal.outline_variant)
                                        .items_center()
                                        .gap(6)
                                        .children(|ui| {
                                            icons::show(
                                                ui,
                                                BlinkIcon::Wifi,
                                                pal.on_surface_variant,
                                            );
                                            ui.text(addr)
                                                .mono()
                                                .text_size(11)
                                                .text_color(pal.on_surface_variant);
                                        });
                                }
                            });
                    }

                    let dark = pal.is_dark();
                    let (_, self_resp) = ui
                        .row()
                        .w_fill()
                        .px(12)
                        .py(9)
                        .gap(10)
                        .items_center()
                        .rounded(12)
                        .bg(if self.pairing_qr_allow_self {
                            pal.tint_soft(dark)
                        } else {
                            pal.surface_high
                        })
                        .border(
                            if self.pairing_qr_allow_self { 1.0 } else { 0.5 },
                            if self.pairing_qr_allow_self {
                                pal.tint_border(dark)
                            } else {
                                pal.subtle_border(dark)
                            },
                        )
                        .children_with_response(|ui| {
                            check_circle(ui, self.pairing_qr_allow_self, pal);
                            ui.text(&pair_qr_allow_self).text_size(12.5).font_semibold();
                        });
                    if self_resp.hovered() {
                        ui.set_cursor(cpui::CursorIcon::Pointer);
                    }
                    if self_resp.clicked() {
                        self.pairing_qr_allow_self = !self.pairing_qr_allow_self;
                        self.regenerate_pairing_qr();
                    }

                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                        if tonal_pill_button(
                            ui,
                            &pair_qr_refresh,
                            Some(BlinkIcon::RefreshCw),
                            pal,
                            Some(pal.primary),
                            false,
                        ) {
                            self.regenerate_pairing_qr();
                        }
                        if primary_pill_button(
                            ui,
                            &pair_qr_copy_uri,
                            Some(BlinkIcon::Copy),
                            pal,
                            self.pairing_qr_uri.is_some(),
                            false,
                        ) {
                            if let Some(ref uri) = self.pairing_qr_uri {
                                let _ = self.client.write_clipboard_text(uri);
                                self.toast_msg = Some(pair_qr_uri_copied.clone());
                            }
                        }
                        ui.spacer();
                        if tonal_pill_button(ui, &action_close, None, pal, None, false) {
                            self.clear_pairing_qr();
                            ui.close_dialog("pairing_qr_dialog");
                        }
                    });
                });
            });

        // ================================================================
        // DIALOG 9: 2FA Encrypted Backup & Migration
        // ================================================================
        if let Some(FileDialogOutcome::Chosen(paths)) = ui.file_dialog_outcome("totp_backup_save") {
            if let Some(path) = paths.first() {
                match self.client.export_totp_backup(
                    &self.totp_backup_passphrase,
                    self.totp_backup_include_identity,
                ) {
                    Ok(bytes) => match std::fs::write(path, bytes) {
                        Ok(()) => {
                            self.totp_backup_passphrase.clear();
                            self.totp_backup_passphrase_confirm.clear();
                            self.toast_msg = Some(self.i18n.t("totp-backup-exported"));
                            ui.close_dialog("totp_backup_dialog");
                        }
                        Err(e) => self.toast_msg = Some(e.to_string()),
                    },
                    Err(e) => self.toast_msg = Some(e.to_string()),
                }
            }
        }
        if let Some(FileDialogOutcome::Chosen(paths)) = ui.file_dialog_outcome("totp_backup_open") {
            if let Some(path) = paths.first() {
                match std::fs::read(path) {
                    Ok(bytes) => match self
                        .client
                        .import_totp_backup(&bytes, &self.totp_backup_passphrase)
                    {
                        Ok(report) => {
                            self.totp_backup_passphrase.clear();
                            self.refresh_totp();
                            let imported = report.imported.to_string();
                            let dup = report.skipped_duplicates.to_string();
                            let invalid = report.skipped_invalid.to_string();
                            self.toast_msg = Some(self.i18n.t_vars(
                                "totp-backup-imported",
                                &[
                                    ("imported", &imported),
                                    ("dup", &dup),
                                    ("invalid", &invalid),
                                ],
                            ));
                            ui.close_dialog("totp_backup_dialog");
                        }
                        Err(e) => self.toast_msg = Some(e.to_string()),
                    },
                    Err(e) => self.toast_msg = Some(e.to_string()),
                }
            }
        }
        if act.open_totp_backup {
            self.totp_backup_passphrase.clear();
            self.totp_backup_passphrase_confirm.clear();
            self.totp_backup_uri_input.clear();
            ui.open_dialog("totp_backup_dialog");
        }
        let backup_title = self.i18n.t("totp-backup-title");
        let tab_export = self.i18n.t("totp-backup-tab-export");
        let tab_import = self.i18n.t("totp-backup-tab-import");
        let tab_migrate = self.i18n.t("totp-backup-tab-migrate");
        let export_desc = self.i18n.t("totp-backup-export-desc");
        let import_desc = self.i18n.t("totp-backup-import-desc");
        let migrate_desc = self.i18n.t("totp-backup-migrate-desc");
        let ph_pass = self.i18n.t("totp-backup-passphrase");
        let ph_pass_confirm = self.i18n.t("totp-backup-passphrase-confirm");
        let lbl_include_id = self.i18n.t("totp-backup-include-identity");
        let btn_export = self.i18n.t("totp-backup-export-btn");
        let btn_import = self.i18n.t("totp-backup-import-btn");
        let ph_uri_input = self.i18n.t("totp-backup-uri-ph");
        let btn_uri_import = self.i18n.t("totp-backup-uri-import-btn");
        let btn_uri_export = self.i18n.t("totp-backup-uri-export-btn");
        let err_mismatch = self.i18n.t("totp-backup-passphrase-mismatch");
        let err_short = self.i18n.t("totp-backup-passphrase-short");
        let err_empty_export = self.i18n.t("totp-backup-empty-export");

        ui.dialog("totp_backup_dialog")
            .title(&backup_title)
            .children(|ui| {
                ui.column().w_fill().gap(12).children(|ui| {
                    let dark = pal.is_dark();
                    ui.row()
                        .w_fill()
                        .p(3)
                        .gap(3)
                        .rounded(12)
                        .bg(pal.control_track(dark))
                        .border(0.5, pal.subtle_border(dark))
                        .children(|ui| {
                            for (idx, label) in [
                                (0u8, &tab_export),
                                (1u8, &tab_import),
                                (2u8, &tab_migrate),
                            ] {
                                if segmented_option(ui, label, self.totp_backup_tab == idx, pal) {
                                    self.totp_backup_tab = idx;
                                }
                            }
                        });

                    ui.column()
                        .w_fill()
                        .p(14)
                        .gap(10)
                        .rounded(16)
                        .bg(pal.surface_high)
                        .border(0.5, pal.subtle_border(dark))
                        .children(|ui| match self.totp_backup_tab {
                            0 => {
                                ui.text(&export_desc)
                                    .text_size(12)
                                    .text_color(pal.on_surface_variant);
                                ui.text_input(&mut self.totp_backup_passphrase)
                                    .placeholder(&ph_pass)
                                    .w_fill();
                                ui.text_input(&mut self.totp_backup_passphrase_confirm)
                                    .placeholder(&ph_pass_confirm)
                                    .w_fill();
                                let (_, id_resp) = ui
                                    .row()
                                    .w_fill()
                                    .px(10)
                                    .py(8)
                                    .gap(10)
                                    .items_center()
                                    .rounded(12)
                                    .bg(if self.totp_backup_include_identity {
                                        pal.tint_soft(dark)
                                    } else {
                                        pal.surface_low
                                    })
                                    .border(
                                        if self.totp_backup_include_identity {
                                            1.0
                                        } else {
                                            0.5
                                        },
                                        if self.totp_backup_include_identity {
                                            pal.tint_border(dark)
                                        } else {
                                            pal.subtle_border(dark)
                                        },
                                    )
                                    .children_with_response(|ui| {
                                        check_circle(ui, self.totp_backup_include_identity, pal);
                                        ui.text(&lbl_include_id).text_size(12);
                                    });
                                if id_resp.hovered() {
                                    ui.set_cursor(cpui::CursorIcon::Pointer);
                                }
                                if id_resp.clicked() {
                                    self.totp_backup_include_identity =
                                        !self.totp_backup_include_identity;
                                }
                                if primary_pill_button(
                                    ui,
                                    &btn_export,
                                    Some(BlinkIcon::Download),
                                    pal,
                                    true,
                                    true,
                                ) {
                                    if self.totp_backup_passphrase.chars().count() < 8 {
                                        self.toast_msg = Some(err_short.clone());
                                    } else if self.totp_backup_passphrase
                                        != self.totp_backup_passphrase_confirm
                                    {
                                        self.toast_msg = Some(err_mismatch.clone());
                                    } else {
                                        ui.show_file_dialog(
                                            "totp_backup_save",
                                            FileDialog::save_file()
                                                .title(&btn_export)
                                                .file_name("blinkim-2fa.blinkbackup")
                                                .filter("BlinkIM Backup", &["blinkbackup"]),
                                        );
                                    }
                                }
                            }
                            1 => {
                                ui.text(&import_desc)
                                    .text_size(12)
                                    .text_color(pal.on_surface_variant);
                                ui.text_input(&mut self.totp_backup_passphrase)
                                    .placeholder(&ph_pass)
                                    .w_fill();
                                if primary_pill_button(
                                    ui,
                                    &btn_import,
                                    Some(BlinkIcon::Folder),
                                    pal,
                                    true,
                                    true,
                                ) {
                                    if self.totp_backup_passphrase.is_empty() {
                                        self.toast_msg = Some(err_short.clone());
                                    } else {
                                        ui.show_file_dialog(
                                            "totp_backup_open",
                                            FileDialog::open_file()
                                                .title(&btn_import)
                                                .filter("BlinkIM Backup", &["blinkbackup"]),
                                        );
                                    }
                                }
                            }
                            _ => {
                                ui.text(&migrate_desc)
                                    .text_size(12)
                                    .text_color(pal.on_surface_variant);
                                ui.text_input(&mut self.totp_backup_uri_input)
                                    .placeholder(&ph_uri_input)
                                    .w_fill();
                                ui.row().w_fill().gap(8).children(|ui| {
                                    if primary_pill_button(
                                        ui,
                                        &btn_uri_import,
                                        None,
                                        pal,
                                        true,
                                        false,
                                    ) {
                                        let (migrations, uris) =
                                            parse_totp_batch_uris(&self.totp_backup_uri_input);
                                        let mut total_imported = 0u32;
                                        let mut total_dup = 0u32;
                                        let mut total_invalid = 0u32;
                                        let mut last_err: Option<String> = None;
                                        for m in migrations {
                                            match self
                                                .client
                                                .import_google_authenticator_migration(&m)
                                            {
                                                Ok(r) => {
                                                    total_imported += r.imported;
                                                    total_dup += r.skipped_duplicates;
                                                    total_invalid += r.skipped_invalid;
                                                }
                                                Err(e) => {
                                                    total_invalid += 1;
                                                    last_err = Some(e.to_string());
                                                }
                                            }
                                        }
                                        if !uris.is_empty() {
                                            match self.client.import_totp_uris(&uris) {
                                                Ok(r) => {
                                                    total_imported += r.imported;
                                                    total_dup += r.skipped_duplicates;
                                                    total_invalid += r.skipped_invalid;
                                                }
                                                Err(e) => last_err = Some(e.to_string()),
                                            }
                                        }
                                        if total_imported == 0
                                            && total_dup == 0
                                            && total_invalid == 0
                                        {
                                            if let Some(err) = last_err {
                                                self.toast_msg = Some(err);
                                            }
                                        } else {
                                            self.totp_backup_uri_input.clear();
                                            self.refresh_totp();
                                            let imported = total_imported.to_string();
                                            let dup = total_dup.to_string();
                                            let invalid = total_invalid.to_string();
                                            self.toast_msg = Some(self.i18n.t_vars(
                                                "totp-backup-imported",
                                                &[
                                                    ("imported", &imported),
                                                    ("dup", &dup),
                                                    ("invalid", &invalid),
                                                ],
                                            ));
                                        }
                                    }
                                    if tonal_pill_button(
                                        ui,
                                        &btn_uri_export,
                                        Some(BlinkIcon::Copy),
                                        pal,
                                        Some(pal.primary),
                                        false,
                                    ) {
                                        match self.client.export_totp_uris() {
                                            Ok(uris) if uris.is_empty() => {
                                                self.toast_msg = Some(err_empty_export.clone());
                                            }
                                            Ok(uris) => {
                                                let count = uris.len().to_string();
                                                let joined = uris.join("\n");
                                                let _ =
                                                    self.client.write_clipboard_text(&joined);
                                                self.toast_msg = Some(self.i18n.t_vars(
                                                    "totp-backup-uris-copied",
                                                    &[("count", &count)],
                                                ));
                                            }
                                            Err(e) => self.toast_msg = Some(e.to_string()),
                                        }
                                    }
                                });
                            }
                        });

                    ui.row().w_fill().children(|ui| {
                        ui.spacer();
                        if tonal_pill_button(ui, &action_close, None, pal, None, false) {
                            self.totp_backup_passphrase.clear();
                            self.totp_backup_passphrase_confirm.clear();
                            ui.close_dialog("totp_backup_dialog");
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
