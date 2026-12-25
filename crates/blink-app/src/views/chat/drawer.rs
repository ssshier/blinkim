//! ZONE 4: Collapsible 300px Floating Glass Right Context Drawer.

use crate::icons::{self, BlinkIcon};
use crate::state::{format_bytes, BlinkApp, DrawerTab, NavView, UiActions};
use crate::theme::{primary_pill_button, segmented_option, tonal_pill_button, DshPalette};
use blink_core::{ClipboardContentType, ConversationType, DeviceId};
use cpui::Ui;

impl BlinkApp {
    pub(super) fn render_chat_drawer(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        self_id: DeviceId,
        self_fp: &str,
        drawer_w: f32,
        act: &mut UiActions,
    ) {
        let _trust_verified_txt = self.i18n.t("trust-verified");
        let _trust_unverified_txt = self.i18n.t("trust-unverified");
        let action_delete_conv = self.i18n.t("action-delete-conv");
        let action_delete_group = self.i18n.t("action-delete-group");
        let action_invite_members = self.i18n.t("action-invite-members");
        let _action_pin_conv = self.i18n.t("action-pin-conv");
        let _action_unpin_conv = self.i18n.t("action-unpin-conv");
        let action_open_file = self.i18n.t("action-open-file");
        let _action_download_file = self.i18n.t("action-download-file");
        // ================================================================
        // ZONE 4: Collapsible 300px Floating Glass Right Context Drawer
        // ================================================================
        if self.drawer_open {
            let tab_files = self.i18n.t("tab-files");
            let tab_clipboard = self.i18n.t("tab-clipboard");
            let tab_security = self.i18n.t("tab-security");
            let e2ee_channel_status = self.i18n.t("e2ee-channel-status");
            let e2ee_channel_desc = self.i18n.t("e2ee-channel-desc");
            let recent_files = self.i18n.t("recent-files");
            let items_suffix = self.i18n.t("items-suffix");
            let empty_files = self.i18n.t("empty-files");
            let chunks_suffix = self.i18n.t("chunks-suffix");
            let empty_clip_drawer = self.i18n.t("empty-clip-drawer");
            let action_write_clip_short = self.i18n.t("action-write-clip-short");
            let conv_members = self.i18n.t("conv-members");
            let badge_self_label = self.i18n.t("badge-self");
            let action_go_devices = self.i18n.t("action-go-devices");

            ui.column()
                .w(drawer_w)
                .h_fill()
                .p(14)
                .gap(12)
                .rounded(crate::theme::layout::PANEL_RADIUS)
                .bg_gradient(pal.glass_gradient())
                .border(1, pal.glass_border)
                .shadow(18, 4, pal.glass_shadow)
                .children(|ui| {
                    let dark = pal.is_dark();
                    ui.row()
                        .w_fill()
                        .p(3)
                        .gap(3)
                        .rounded(12)
                        .bg(pal.control_track(dark))
                        .border(0.5, pal.subtle_border(dark))
                        .children(|ui| {
                            let tabs = [
                                (DrawerTab::Files, tab_files.as_str()),
                                (DrawerTab::Clipboard, tab_clipboard.as_str()),
                                (DrawerTab::Security, tab_security.as_str()),
                            ];
                            for (tab, label) in tabs {
                                if segmented_option(ui, label, self.drawer_tab == tab, pal) {
                                    self.drawer_tab = tab;
                                }
                            }
                        });

                    ui.scroll()
                        .fill()
                        .gap(8)
                        .children(|ui| match self.drawer_tab {
                            DrawerTab::Files => {
                                ui.row().w_fill().items_center().children(|ui| {
                                    ui.text(&recent_files).text_size(13).font_semibold();
                                    ui.spacer();
                                    ui.text(format!("{} {items_suffix}", self.blobs.len()))
                                        .text_size(11)
                                        .tabular_nums(true)
                                        .text_color(pal.on_surface_variant);
                                });
                                if self.blobs.is_empty() {
                                    ui.text(&empty_files)
                                        .text_size(12)
                                        .text_color(pal.on_surface_variant);
                                } else {
                                    for b in &self.blobs {
                                        ui.row()
                                            .w_fill()
                                            .p(10)
                                            .gap(10)
                                            .items_center()
                                            .rounded(12)
                                            .bg(pal.surface)
                                            .border(1, pal.outline_variant)
                                            .children(|ui| {
                                                ui.column()
                                                    .w(34)
                                                    .h(34)
                                                    .rounded(10)
                                                    .bg(pal.surface_container)
                                                    .items_center()
                                                    .justify_center()
                                                    .children(|ui| {
                                                        icons::show(
                                                            ui,
                                                            BlinkIcon::FileText,
                                                            pal.on_surface,
                                                        );
                                                    });
                                                ui.column().w_fill().min_w(0).gap(2).children(
                                                    |ui| {
                                                        ui.text(&b.file_name)
                                                            .truncate()
                                                            .text_size(13)
                                                            .font_semibold();
                                                        ui.text(format!(
                                                            "{} · {}/{} {chunks_suffix}",
                                                            format_bytes(b.size_bytes),
                                                            b.received_chunks,
                                                            b.total_chunks
                                                        ))
                                                        .truncate()
                                                        .mono()
                                                        .text_size(11)
                                                        .tabular_nums(true)
                                                        .text_color(pal.on_surface_variant);
                                                    },
                                                );
                                                if let Some(lp) = &b.local_path {
                                                    if ui
                                                        .button("")
                                                        .icon(&icons::bmp(
                                                            BlinkIcon::Folder,
                                                            pal.on_surface,
                                                        ))
                                                        .icon_only()
                                                        .small()
                                                        .ghost()
                                                        .tooltip(&action_open_file)
                                                        .clicked()
                                                    {
                                                        act.open_path =
                                                            Some(std::path::PathBuf::from(lp));
                                                    }
                                                }
                                            });
                                    }
                                }
                            }
                            DrawerTab::Clipboard => {
                                if self.clipboard_items.is_empty() {
                                    ui.text(&empty_clip_drawer)
                                        .text_size(12)
                                        .text_color(pal.on_surface_variant);
                                } else {
                                    for c in &self.clipboard_items {
                                        ui.column()
                                            .w_fill()
                                            .min_w(0)
                                            .p(10)
                                            .gap(6)
                                            .rounded(12)
                                            .bg(pal.surface)
                                            .border(1, pal.outline_variant)
                                            .children(|ui| {
                                                ui.text(&c.preview_text)
                                                    .w_fill()
                                                    .line_clamp(3)
                                                    .mono()
                                                    .selectable()
                                                    .text_size(12);
                                                ui.row().w_fill().items_center().children(|ui| {
                                                    ui.text(c.source_device.short_fingerprint())
                                                        .mono()
                                                        .text_size(11)
                                                        .text_color(pal.on_surface_variant);
                                                    ui.spacer();
                                                    if ui
                                                        .button(&action_write_clip_short)
                                                        .small()
                                                        .ghost()
                                                        .clicked()
                                                    {
                                                        if c.content_type
                                                            == ClipboardContentType::Image
                                                        {
                                                            act.copy_image_blob = Some(
                                                                c.blob_hash
                                                                    .unwrap_or(c.blake3_hash),
                                                            );
                                                        } else if let Some(h) = c.blob_hash {
                                                            act.copy_clip_blob =
                                                                Some((h, c.preview_text.clone()));
                                                        } else {
                                                            act.copy_text =
                                                                Some(c.preview_text.clone());
                                                        }
                                                    }
                                                });
                                            });
                                    }
                                }
                            }
                            DrawerTab::Security => {
                                ui.column()
                                    .w_fill()
                                    .p(12)
                                    .gap(4)
                                    .rounded(14)
                                    .bg(pal.surface_low)
                                    .border(1, pal.outline_variant)
                                    .children(|ui| {
                                        ui.row().w_fill().items_center().children(|ui| {
                                            ui.text(&e2ee_channel_status)
                                                .text_size(13)
                                                .font_semibold()
                                                .text_color(pal.on_surface);
                                            ui.spacer();
                                            icons::show(ui, BlinkIcon::ShieldCheck, pal.success);
                                        });
                                        ui.text(format!("Ed25519 · {self_fp}"))
                                            .mono()
                                            .text_size(11)
                                            .text_color(pal.on_surface_variant);
                                        ui.text(&e2ee_channel_desc)
                                            .text_size(12)
                                            .text_color(pal.on_surface_variant);
                                    });
                                let action_remove_member = self.i18n.t("action-remove-member");
                                let action_rotate_key = self.i18n.t("action-rotate-key");
                                let action_leave_group = self.i18n.t("action-leave-group");
                                let active_conv_info = self
                                    .conversations
                                    .iter()
                                    .find(|c| Some(c.conv_id) == self.active_conv)
                                    .cloned();
                                let is_group_conv = active_conv_info
                                    .as_ref()
                                    .is_some_and(|c| c.conv_type == ConversationType::Group);
                                ui.text(format!(
                                    "{conv_members} ({})",
                                    self.active_members.len().max(1)
                                ))
                                .text_size(13)
                                .font_semibold();
                                for m in &self.active_members {
                                    let member_id = *m;
                                    let member_name = if member_id == self_id {
                                        self.client.device_name()
                                    } else {
                                        self.discovered_devices
                                            .iter()
                                            .find(|d| d.device_id == member_id)
                                            .map(|d| d.nickname.clone())
                                            .unwrap_or_else(|| member_id.short_fingerprint())
                                    };
                                    ui.row()
                                        .w_fill()
                                        .p(8)
                                        .gap(8)
                                        .items_center()
                                        .rounded(12)
                                        .bg(pal.surface_low)
                                        .border(1, pal.outline_variant)
                                        .children(|ui| {
                                            icons::show(ui, BlinkIcon::User, pal.on_surface);
                                            ui.column().fill().min_w(0).gap(1).children(|ui| {
                                                ui.text(&member_name)
                                                    .truncate()
                                                    .text_size(12)
                                                    .font_semibold();
                                                ui.text(member_id.short_fingerprint())
                                                    .mono()
                                                    .text_size(10)
                                                    .text_color(pal.on_surface_variant);
                                            });
                                            if member_id == self_id {
                                                ui.badge(&badge_self_label);
                                            } else if is_group_conv {
                                                if let Some(ref conv) = active_conv_info {
                                                    if ui
                                                        .button("")
                                                        .icon(&icons::bmp(BlinkIcon::X, pal.error))
                                                        .icon_only()
                                                        .small()
                                                        .ghost()
                                                        .tooltip(&action_remove_member)
                                                        .clicked()
                                                    {
                                                        act.remove_group_member =
                                                            Some((conv.conv_id, member_id));
                                                    }
                                                }
                                            }
                                        });
                                }
                                if let Some(ref conv) = active_conv_info {
                                    if conv.conv_type == ConversationType::Group {
                                        if primary_pill_button(
                                            ui,
                                            &action_invite_members,
                                            Some(BlinkIcon::UserPlus),
                                            pal,
                                            true,
                                            true,
                                        ) {
                                            act.open_invite_dialog = true;
                                        }
                                        if tonal_pill_button(
                                            ui,
                                            &action_rotate_key,
                                            Some(BlinkIcon::RefreshCw),
                                            pal,
                                            Some(pal.primary),
                                            true,
                                        ) {
                                            act.rotate_group_key = Some(conv.conv_id);
                                        }
                                        if tonal_pill_button(
                                            ui,
                                            &action_leave_group,
                                            Some(BlinkIcon::ArrowLeft),
                                            pal,
                                            Some(pal.error),
                                            true,
                                        ) {
                                            act.leave_group = Some(conv.conv_id);
                                        }
                                    }
                                }
                                if tonal_pill_button(
                                    ui,
                                    &action_go_devices,
                                    Some(BlinkIcon::Shield),
                                    pal,
                                    None,
                                    true,
                                ) {
                                    self.nav = NavView::Devices;
                                }
                                if let Some(conv) = active_conv_info {
                                    if conv.conv_type != ConversationType::SelfCluster {
                                        let del_label = if conv.conv_type == ConversationType::Group
                                        {
                                            &action_delete_group
                                        } else {
                                            &action_delete_conv
                                        };
                                        let danger_fg = ui.theme().danger_foreground;
                                        if ui
                                            .button(del_label)
                                            .icon(&icons::bmp(BlinkIcon::Trash2, danger_fg))
                                            .w_fill()
                                            .danger()
                                            .clicked()
                                        {
                                            act.delete_conv = Some(conv.conv_id);
                                        }
                                    }
                                }
                            }
                        });
                });
        }
    }
}
