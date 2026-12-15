//! Modal dialogs: Global Command Palette (`Ctrl/Cmd+K`) and New Group / Manual QUIC Connect.

use crate::state::{fit_image_size, BlinkApp, NavView, UiActions};
use crate::theme::DshPalette;
use blink_core::{ClipboardItemRecord, ConversationSummary, DeviceId};
use cpui::{IconName, Ui};

impl BlinkApp {
    pub(crate) fn render_dialogs(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        act: &mut UiActions,
    ) {
        // ================================================================
        // DIALOG 1: Global Command Palette (Ctrl/Cmd+K)
        // ================================================================
        if act.open_cmd_palette {
            ui.open_dialog("cmd_palette");
        }
        let palette_title = self.i18n.t("palette-title");
        let palette_placeholder = self.i18n.t("palette-placeholder");
        let palette_quick_jump = self.i18n.t("palette-quick-jump");
        let items_suffix = self.i18n.t("items-suffix");
        let e2ee_session = self.i18n.t("e2ee-session");
        let palette_fts_title = self.i18n.t("palette-fts-title");
        let palette_fts_hint = self.i18n.t("palette-fts-hint");
        let palette_fts_empty = self.i18n.t("palette-fts-empty");
        let palette_clip_title = self.i18n.t("palette-clip-title");
        let palette_footer = self.i18n.t("palette-footer");

        ui.dialog("cmd_palette")
            .title(&palette_title)
            .children(|ui| {
                ui.column().w(520).gap(12).children(|ui| {
                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                        ui.text_input(&mut self.palette_query)
                            .icon(IconName::Search)
                            .placeholder(&palette_placeholder)
                            .w_fill()
                            .clearable();
                        ui.badge("ESC");
                    });

                    let q = self.palette_query.trim().to_lowercase();

                    // Section 1: Quick Jump Conversations
                    let conv_hits: Vec<ConversationSummary> = self
                        .conversations
                        .iter()
                        .filter(|c| q.is_empty() || c.title.to_lowercase().contains(&q))
                        .take(3)
                        .cloned()
                        .collect();
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.text(&palette_quick_jump)
                            .text_size(12)
                            .text_color(pal.on_surface_variant);
                        ui.spacer();
                        ui.text(format!("{} {items_suffix}", conv_hits.len()))
                            .text_size(11)
                            .text_color(pal.on_surface_variant)
                            .tabular_nums(true);
                    });
                    for c in conv_hits {
                        if ui
                            .button(format!(
                                "{}  ·  {}",
                                c.title,
                                c.last_preview.as_deref().unwrap_or(&e2ee_session)
                            ))
                            .icon(IconName::MessageSquare)
                            .w_fill()
                            .ghost()
                            .clicked()
                        {
                            act.select_conv = Some(c.conv_id);
                            self.nav = NavView::Chat;
                            ui.close_dialog("cmd_palette");
                        }
                    }

                    // Section 2: SQLite FTS5 Full-Text Search
                    ui.column()
                        .w_fill()
                        .p(10)
                        .gap(6)
                        .rounded(12)
                        .bg(pal.surface_container)
                        .children(|ui| {
                            ui.row().w_fill().items_center().children(|ui| {
                                ui.text(&palette_fts_title)
                                    .text_size(12)
                                    .text_color(pal.on_surface_variant);
                                ui.spacer();
                                ui.text("FTS5 unicode61")
                                    .mono()
                                    .text_size(11)
                                    .text_color(pal.purple);
                            });
                            if self.palette_query.trim().is_empty() {
                                ui.text(&palette_fts_hint)
                                    .text_size(12)
                                    .text_color(pal.on_surface_variant);
                            } else {
                                let hits = self
                                    .client
                                    .search_messages(&self.palette_query, 6)
                                    .unwrap_or_default();
                                if hits.is_empty() {
                                    ui.text(&palette_fts_empty)
                                        .text_size(12)
                                        .text_color(pal.on_surface_variant);
                                } else {
                                    for h in hits {
                                        if ui.button(&h.snippet).w_fill().ghost().clicked() {
                                            act.select_conv = Some(h.conv_id);
                                            self.nav = NavView::Chat;
                                            ui.close_dialog("cmd_palette");
                                        }
                                    }
                                }
                            }
                        });

                    // Section 3: Clipboard History Matches
                    let clip_hits: Vec<ClipboardItemRecord> = self
                        .clipboard_items
                        .iter()
                        .filter(|c| q.is_empty() || c.preview_text.to_lowercase().contains(&q))
                        .take(3)
                        .cloned()
                        .collect();
                    if !clip_hits.is_empty() {
                        ui.row().w_fill().items_center().children(|ui| {
                            ui.text(&palette_clip_title)
                                .text_size(12)
                                .text_color(pal.on_surface_variant);
                            ui.spacer();
                            ui.text(format!("{} {items_suffix}", clip_hits.len()))
                                .text_size(11)
                                .text_color(pal.on_surface_variant)
                                .tabular_nums(true);
                        });
                        for item in clip_hits {
                            if ui
                                .button(&item.preview_text)
                                .icon(IconName::Clipboard)
                                .w_fill()
                                .ghost()
                                .clicked()
                            {
                                act.copy_text = Some(item.preview_text);
                                ui.close_dialog("cmd_palette");
                            }
                        }
                    }

                    ui.text(&palette_footer)
                        .text_size(11)
                        .text_color(pal.on_surface_variant);
                });
            });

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
                                                ui.icon(if picked {
                                                    IconName::SquareCheck
                                                } else {
                                                    IconName::User
                                                })
                                                .text_color(if picked {
                                                    pal.primary
                                                } else {
                                                    pal.on_surface_variant
                                                });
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
                                        ui.icon(if picked {
                                            IconName::SquareCheck
                                        } else {
                                            IconName::User
                                        })
                                        .text_color(if picked {
                                            pal.primary
                                        } else {
                                            pal.on_surface_variant
                                        });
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
            ui.open_dialog("image_preview_dialog");
        }
        let dialog_image_preview_title = self.i18n.t("dialog-image-preview-title");
        let action_copy_image = self.i18n.t("action-copy-image");
        let action_open_file = self.i18n.t("action-open-file");
        let action_close = self.i18n.t("action-close");
        let image_unavailable = self.i18n.t("image-unavailable");

        ui.dialog("image_preview_dialog")
            .title(&dialog_image_preview_title)
            .children(|ui| {
                if let Some(preview) = self.preview_image.clone() {
                    let bmp = self.get_or_load_bitmap(&preview.blake3_hash);
                    // cpui 0.3 caps a dialog at 512 logical pixels, including padding.
                    let (win_w, win_h) = ui.window_size();
                    let max_w = (win_w - 32.0).min(512.0) - 5.0 * ui.theme().spacing - 20.0;
                    let max_h = (win_h - 212.0).clamp(48.0, 520.0);
                    ui.column().w_fill().gap(12).children(|ui| {
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            ui.icon(IconName::Image).text_color(pal.accent_blue);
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
                                    let (w, h) = fit_image_size(sw, sh, max_w, max_h);
                                    ui.image(b).size(w, h).alt(&preview.title);
                                } else {
                                    ui.column().py(40).items_center().gap(6).children(|ui| {
                                        ui.icon(IconName::Image)
                                            .text_color(pal.on_surface_variant);
                                        ui.text(&image_unavailable)
                                            .text_size(12)
                                            .text_color(pal.on_surface_variant);
                                    });
                                }
                            });

                        ui.row().w_fill().gap(8).items_center().children(|ui| {
                            if bmp.is_some() {
                                if ui
                                    .button(&action_copy_image)
                                    .icon(IconName::Copy)
                                    .primary()
                                    .clicked()
                                {
                                    act.copy_image_blob = Some(preview.blake3_hash);
                                }
                            }
                            if let Some(lp) = preview.local_path.clone() {
                                if ui
                                    .button(&action_open_file)
                                    .icon(IconName::Folder)
                                    .outline()
                                    .clicked()
                                {
                                    act.open_path = Some(lp);
                                }
                            }
                            ui.spacer();
                            if ui.button(&action_close).ghost().clicked() {
                                self.preview_image = None;
                                ui.close_dialog("image_preview_dialog");
                            }
                        });
                    });
                }
            });
    }
}
