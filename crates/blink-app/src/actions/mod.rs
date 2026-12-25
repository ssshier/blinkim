//! Desktop UI action dispatcher (navigation, pairing, groups, devices).

mod composer_and_tools;

use crate::state::{self, BlinkApp, NavView, UiActions};
use cpui::Ui;

impl BlinkApp {
    pub(crate) fn apply_actions(&mut self, ui: &mut Ui<'_>, mut act: UiActions) {
        if let Some(cid) = act.select_conv.take() {
            self.select_conversation(cid);
            self.refresh();
        }
        if act.open_devices_nav {
            self.nav = NavView::Devices;
        }
        if let Some((cid, pinned)) = act.toggle_pin_conv.take() {
            match self.client.set_conversation_pinned(cid, pinned) {
                Ok(_) => {
                    self.toast_msg = Some(self.i18n.t(if pinned {
                        "toast-conv-pinned"
                    } else {
                        "toast-conv-unpinned"
                    }));
                    self.refresh();
                }
                Err(e) => {
                    let err = e.to_string();
                    self.toast_msg = Some(self.i18n.t_vars("toast-pin-failed", &[("err", &err)]));
                }
            }
        }
        if let Some(cid) = act.delete_conv.take() {
            let is_group = self
                .conversations
                .iter()
                .find(|c| c.conv_id == cid)
                .map(|c| c.conv_type == blink_core::ConversationType::Group)
                .unwrap_or(false);
            match self.client.delete_conversation(cid) {
                Ok(_) => {
                    self.conv_scroll.remove(&cid);
                    self.pending_attachments.remove(&cid);
                    self.typing_peers.remove(&cid);
                    if self.drafts.remove(&cid).is_some() {
                        self.save_prefs();
                    }
                    if self.scroll_to_bottom_conv == Some(cid) {
                        self.scroll_to_bottom_conv = None;
                    }
                    if self.active_conv == Some(cid) {
                        self.active_conv = None;
                        self.composer_text.clear();
                    }
                    self.toast_msg = Some(if is_group {
                        self.i18n.t("toast-group-deleted")
                    } else {
                        self.i18n.t("toast-conv-deleted")
                    });
                    self.refresh();
                }
                Err(e) => {
                    let err = e.to_string();
                    self.toast_msg =
                        Some(self.i18n.t_vars("toast-delete-failed", &[("err", &err)]));
                }
            }
        }
        if let Some(cid) = act.leave_group.take() {
            match self.client.leave_group(cid) {
                Ok(_) => {
                    self.conv_scroll.remove(&cid);
                    self.pending_attachments.remove(&cid);
                    self.typing_peers.remove(&cid);
                    if self.drafts.remove(&cid).is_some() {
                        self.save_prefs();
                    }
                    if self.active_conv == Some(cid) {
                        self.active_conv = None;
                        self.composer_text.clear();
                    }
                    self.toast_msg = Some(self.i18n.t("toast-group-left"));
                    self.refresh();
                }
                Err(e) => {
                    let err = e.to_string();
                    self.toast_msg =
                        Some(self.i18n.t_vars("toast-leave-group-failed", &[("err", &err)]));
                }
            }
        }
        if let Some(cid) = act.rotate_group_key.take() {
            match self.client.rotate_group_key(cid) {
                Ok(_) => {
                    self.toast_msg = Some(self.i18n.t("toast-key-rotated"));
                    self.refresh();
                }
                Err(e) => {
                    let err = e.to_string();
                    self.toast_msg =
                        Some(self.i18n.t_vars("toast-rotate-key-failed", &[("err", &err)]));
                }
            }
        }
        if let Some((cid, target_id)) = act.remove_group_member.take() {
            match self.client.remove_group_member(cid, target_id) {
                Ok(_) => {
                    self.toast_msg = Some(self.i18n.t("toast-member-removed"));
                    self.refresh();
                }
                Err(e) => {
                    let err = e.to_string();
                    self.toast_msg = Some(
                        self.i18n
                            .t_vars("toast-remove-member-failed", &[("err", &err)]),
                    );
                }
            }
        }
        if let Some((mid, target_conv)) = act.forward_msg_to.take() {
            match self.client.forward_message(mid, target_conv) {
                Ok(_) => {
                    self.select_conversation(target_conv);
                    self.request_scroll_to_bottom(target_conv);
                    self.nav = NavView::Chat;
                    self.toast_msg = Some(self.i18n.t("toast-forwarded"));
                    self.refresh();
                }
                Err(e) => {
                    let err = e.to_string();
                    self.toast_msg =
                        Some(self.i18n.t_vars("toast-forward-failed", &[("err", &err)]));
                }
            }
        }
        if let Some(pid) = act.open_peer_chat.take() {
            if let Ok(c) = self.client.open_direct_chat(pid) {
                self.select_conversation(c.conv_id);
                self.nav = NavView::Chat;
                self.refresh();
            }
        }
        if let Some(pid) = act.remove_device.take() {
            match self.client.remove_device(pid) {
                Ok(_) => {
                    if self.pairing_target == Some(pid) {
                        self.pairing_target = None;
                        self.pairing_pin_display.clear();
                        self.pairing_pin_input.clear();
                    }
                    if self.incoming_self_upgrade == Some(pid) {
                        self.incoming_self_upgrade = None;
                    }
                    if self.outgoing_self_upgrade == Some(pid) {
                        self.outgoing_self_upgrade = None;
                    }
                    self.new_group_selected.remove(&pid);
                    self.invite_group_selected.remove(&pid);
                    self.toast_msg = Some(self.i18n.t("toast-device-deleted"));
                    self.refresh();
                }
                Err(e) => {
                    let err = e.to_string();
                    self.toast_msg = Some(
                        self.i18n
                            .t_vars("toast-remove-device-failed", &[("err", &err)]),
                    );
                }
            }
        }
        if let Some(pid) = act.start_pair_peer.take() {
            if let Some(prev) = self.pairing_target.take() {
                self.client.cancel_pairing(prev);
            }
            self.pairing_pin_display.clear();
            self.pairing_pin_input.clear();
            match self.client.start_pairing(pid) {
                Ok(pin) => {
                    self.pairing_target = Some(pid);
                    self.pairing_pin_display = pin;
                    self.toast_msg = Some(self.i18n.t("toast-pin-generated"));
                }
                Err(_) => self.toast_msg = Some(self.i18n.t("toast-pair-failed")),
            }
        }
        if act.cancel_pair {
            if let Some(pid) = self.pairing_target.take() {
                self.client.cancel_pairing(pid);
            }
            self.pairing_target = None;
            self.pairing_pin_display.clear();
            self.pairing_pin_input.clear();
        }
        if let Some(pid) = act.request_self_upgrade.take() {
            if let Some(prev) = self.outgoing_self_upgrade.take() {
                if prev != pid {
                    self.client.cancel_self_upgrade(prev);
                }
            }
            match self.client.request_self_upgrade(pid) {
                Ok(_) => {
                    if self.incoming_self_upgrade == Some(pid) {
                        self.incoming_self_upgrade = None;
                    } else {
                        self.outgoing_self_upgrade = Some(pid);
                    }
                    self.toast_msg = Some(self.i18n.t("toast-self-upgrade-sent"));
                }
                Err(e) => {
                    self.toast_msg = Some(e.to_string());
                }
            }
        }
        if let Some((pid, accept)) = act.respond_self_upgrade.take() {
            match self.client.respond_self_upgrade(pid, accept) {
                Ok(_) => {
                    if self.incoming_self_upgrade == Some(pid) {
                        self.incoming_self_upgrade = None;
                    }
                    if !accept {
                        self.toast_msg = Some(self.i18n.t("toast-self-upgrade-declined"));
                    }
                }
                Err(e) => {
                    self.toast_msg = Some(e.to_string());
                }
            }
        }
        if let Some(pid) = act.cancel_self_upgrade.take() {
            self.client.cancel_self_upgrade(pid);
            if self.outgoing_self_upgrade == Some(pid) {
                self.outgoing_self_upgrade = None;
            }
            if self.incoming_self_upgrade == Some(pid) {
                self.incoming_self_upgrade = None;
            }
        }
        if let Some((conv_id, member_ids)) = act.invite_group_members.take() {
            if !member_ids.is_empty() {
                match self.client.invite_to_group(conv_id, member_ids) {
                    Ok(_) => {
                        self.invite_group_selected.clear();
                        self.toast_msg = Some(self.i18n.t("toast-group-invited"));
                        self.refresh();
                    }
                    Err(e) => {
                        let err = e.to_string();
                        self.toast_msg =
                            Some(self.i18n.t_vars("toast-invite-failed", &[("err", &err)]));
                    }
                }
            }
        }
        if let Some((target, is_self_cluster)) = act.confirm_pair.take() {
            let pin = if self.pairing_pin_input.trim().is_empty() {
                self.pairing_pin_display.clone()
            } else {
                self.pairing_pin_input.trim().to_string()
            };
            match self.client.confirm_pairing(target, &pin, is_self_cluster) {
                Ok(_) => {
                    self.pairing_pin_input.clear();
                    self.toast_msg = Some(self.i18n.t("spake-waiting"));
                }
                Err(e) => {
                    let err = e.to_string();
                    self.toast_msg =
                        Some(self.i18n.t_vars("toast-pair-error", &[("err", &err)]));
                }
            }
        }
        if act.connect_manual {
            let trimmed = self.manual_peer_addr.trim().to_string();
            if state::is_pairing_qr_uri(&trimmed) {
                match self.client.connect_and_pair_via_uri(&trimmed, true) {
                    Ok(_) => {
                        self.toast_msg = Some(self.i18n.t("pair-qr-connected"));
                        self.manual_peer_addr.clear();
                    }
                    Err(e) => {
                        let err = e.to_string();
                        self.toast_msg =
                            Some(self.i18n.t_vars("toast-pair-link-error", &[("err", &err)]));
                    }
                }
            } else {
                match self.client.connect_manual_address(&trimmed) {
                    Ok(_) => {
                        self.toast_msg = Some(format!("QUIC → {trimmed}"));
                        self.manual_peer_addr.clear();
                    }
                    Err(e) => {
                        let err = e.to_string();
                        self.toast_msg =
                            Some(self.i18n.t_vars("toast-invalid-address", &[("err", &err)]));
                    }
                }
            }
        }
        self.apply_composer_and_tool_actions(ui, act);
    }
}
