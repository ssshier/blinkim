//! Dialogs: New Encrypted Group / Manual Peer, Invite Devices, Forward Message.

//! Modal dialogs: Global Command Palette (`Ctrl/Cmd+K`) and New Group / Manual QUIC Connect.

use crate::icons::{self, BlinkIcon};
use crate::state::{BlinkApp, UiActions};
use crate::theme::{
    check_circle, primary_pill_button, tonal_pill_button, DshPalette,
};
use blink_core::{ConversationType, DeviceId};
use cpui::Ui;


impl BlinkApp {
    pub(super) fn render_group_and_chat_dialogs(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        act: &mut UiActions,
    ) {
        let action_close = self.i18n.t("action-close");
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
                                        match self.client.create_group(title, peer_ids) {
                                            Ok(g) => {
                                                act.select_conv = Some(g.conv_id);
                                                self.new_group_title.clear();
                                                self.new_group_selected.clear();
                                                self.toast_msg = Some(toast_group_created.clone());
                                                ui.close_dialog("new_chat_dialog");
                                            }
                                            Err(err) => {
                                                let err_str = err.to_string();
                                                self.toast_msg = Some(self.i18n.t_vars(
                                                    "toast-create-group-failed",
                                                    &[("err", &err_str)],
                                                ));
                                            }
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
        // DIALOG 5: Forward Message Target Picker
        // ================================================================
        if let Some(mid) = act.open_forward_msg.take() {
            self.forward_msg_id = Some(mid);
            ui.open_dialog("forward_msg_dialog");
        }
        let dialog_forward_title = self.i18n.t("dialog-forward-title");
        let dialog_forward_desc = self.i18n.t("dialog-forward-desc");
        let badge_self_cluster = self.i18n.t("badge-self-cluster");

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
                            let display_title = if c.conv_type == ConversationType::SelfCluster {
                                badge_self_cluster.as_str()
                            } else {
                                c.title.as_str()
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
                                    ui.text(display_title).truncate().text_size(13).font_semibold();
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
        if ui.dialog_dismissed("forward_msg_dialog") {
            self.forward_msg_id = None;
        }

    }
}
