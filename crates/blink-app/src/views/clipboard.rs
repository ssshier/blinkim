//! VIEW 3: 跨端剪贴板中心 (2-Pane Floating Mist Glass)

use crate::icons::{self, BlinkIcon};
use crate::state::{
    clip_text_stats, fit_image_size, format_clip_meta, format_hlc_time, BlinkApp, ClipFilter,
    ImagePreviewState, UiActions, CLIP_COLLAPSE_CHARS, CLIP_COLLAPSE_LINES,
};
use crate::theme::{primary_pill_button, tonal_pill_button, typo, DshPalette};
use blink_core::{ClipboardContentType, ClipboardItemRecord};
use cpui::{CursorIcon, Ui};

impl BlinkApp {
    pub(crate) fn render_clipboard_hub(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        act: &mut UiActions,
    ) {
        let clip_title = self.i18n.t("clip-title");
        let clip_subtitle = self.i18n.t("clip-subtitle");
        let clip_auto_title = self.i18n.t("clip-auto-title");
        let clip_auto_desc = self.i18n.t("clip-auto-desc");
        let clip_filter_label = self.i18n.t("clip-filter-label");
        let clip_filter_all = self.i18n.t("clip-filter-all");
        let clip_filter_text = self.i18n.t("clip-filter-text");
        let clip_filter_files = self.i18n.t("clip-filter-files");
        let clip_ring_label = self.i18n.t("clip-ring-label");
        let clip_stream_title = self.i18n.t("clip-stream-title");
        let clip_stream_subtitle = self
            .i18n
            .t_vars("clip-stream-subtitle", &[("shortcut", crate::CMD_PALETTE_SHORTCUT)]);
        let action_push_clip = self.i18n.t("action-push-clip");
        let clip_search_placeholder = self.i18n.t("clip-search-placeholder");
        let clip_empty_title = self.i18n.t("clip-empty-title");
        let clip_empty_desc = self.i18n.t("clip-empty-desc");
        let clip_from_device = self.i18n.t("clip-from-device");
        let action_write_clip_short = self.i18n.t("action-write-clip-short");
        let action_forward_chat = self.i18n.t("action-forward-chat");
        let clip_expand = self.i18n.t("clip-expand");
        let clip_collapse = self.i18n.t("clip-collapse");
        let clip_meta_lines = self.i18n.t("clip-meta-lines");
        let clip_meta_chars = self.i18n.t("clip-meta-chars");

        ui.column()
            .w(crate::theme::layout::PANEL_SIDEBAR_W)
            .h_fill()
            .p(16)
            .gap(14)
            .rounded(crate::theme::layout::PANEL_RADIUS)
            .bg_gradient(pal.glass_gradient())
            .border(1, pal.glass_border)
            .shadow(18, 4, pal.glass_shadow)
            .children(|ui| {
                ui.text(&clip_title).text_size(18).font_semibold();
                ui.text(&clip_subtitle)
                    .text_size(12)
                    .text_color(pal.on_surface_variant);

                ui.column()
                    .w_fill()
                    .p(12)
                    .gap(4)
                    .rounded(16)
                    .bg(pal.surface_low)
                    .border(1, pal.outline_variant)
                    .children(|ui| {
                        ui.text(&clip_auto_title).font_semibold().text_size(13);
                        ui.text(&clip_auto_desc)
                            .text_size(11)
                            .text_color(pal.on_surface_variant);
                    });

                ui.text(&clip_filter_label)
                    .text_size(11)
                    .text_color(pal.on_surface_variant);

                let filters = [
                    (
                        ClipFilter::All,
                        BlinkIcon::Clipboard,
                        format!("{clip_filter_all} ({})", self.clipboard_items.len()),
                    ),
                    (ClipFilter::TextCode, BlinkIcon::Code, clip_filter_text.clone()),
                    (ClipFilter::Files, BlinkIcon::File, clip_filter_files.clone()),
                ];
                let dark = pal.is_dark();
                for (f, icon, label) in filters {
                    let active = self.clip_filter == f;
                    let row_bg = if active {
                        pal.tint_soft(dark)
                    } else {
                        pal.surface.alpha(0.0)
                    };
                    let fg = if active {
                        pal.primary
                    } else {
                        pal.on_surface_variant
                    };
                    let hover_bg = if active {
                        pal.tint_soft(dark)
                    } else {
                        pal.control_track(dark)
                    };
                    let (_, resp) = ui
                        .row()
                        .w_fill()
                        .px(14)
                        .py(9)
                        .gap(10)
                        .items_center()
                        .rounded(12)
                        .bg(row_bg)
                        .hover(|s| s.bg(hover_bg))
                        .children_with_response(|ui| {
                            icons::show(ui, icon, fg);
                            ui.text(label).text_size(13).font_medium().text_color(fg);
                        });
                    if resp.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if resp.clicked() {
                        self.clip_filter = f;
                    }
                }

                ui.spacer();
                ui.row()
                    .w_fill()
                    .p(10)
                    .rounded(12)
                    .bg(pal.surface_container)
                    .items_center()
                    .children(|ui| {
                        ui.text(&clip_ring_label)
                            .text_size(11)
                            .text_color(pal.on_surface_variant);
                        ui.spacer();
                        ui.text(format!("{}", self.clipboard_items.len()))
                            .text_size(11)
                            .font_medium()
                            .tabular_nums(true);
                    });
            });

        ui.scroll().fill().p(16).gap(14).children(|ui| {
            ui.row().w_fill().items_center().gap(12).children(|ui| {
                ui.column().gap(2).children(|ui| {
                    ui.text(&clip_stream_title).text_size(20).font_semibold();
                    ui.text(&clip_stream_subtitle)
                        .text_size(12)
                        .text_color(pal.on_surface_variant);
                });
                ui.spacer();
                if primary_pill_button(
                    ui,
                    &action_push_clip,
                    Some(BlinkIcon::Clipboard),
                    pal,
                    true,
                    false,
                ) {
                    act.request_clip_confirmation = true;
                }
            });

            ui.text_input(&mut self.clip_search_query)
                .icon(&icons::bmp(BlinkIcon::Search, pal.on_surface_variant))
                .placeholder(&clip_search_placeholder)
                .w_fill()
                .clearable();

            let q = self.clip_search_query.trim().to_lowercase();
            let filtered: Vec<ClipboardItemRecord> = self
                .clipboard_items
                .iter()
                .filter(|c| {
                    self.clip_filter.matches(c.content_type)
                        && (q.is_empty() || c.preview_text.to_lowercase().contains(&q))
                })
                .cloned()
                .collect();

            if filtered.is_empty() {
                ui.column()
                    .w_fill()
                    .p(32)
                    .gap(8)
                    .items_center()
                    .rounded(18)
                    .bg_gradient(pal.glass_gradient())
                    .border(1, pal.glass_border)
                    .shadow(16, 4, pal.glass_shadow)
                    .children(|ui| {
                        icons::show(ui, BlinkIcon::Clipboard, pal.on_surface_variant);
                        ui.text(&clip_empty_title).font_semibold();
                        ui.text(&clip_empty_desc)
                            .text_size(12)
                            .text_color(pal.on_surface_variant);
                    });
            } else {
                let image_click_preview = self.i18n.t("image-click-preview");
                for item in filtered {
                    let is_img = item.content_type == ClipboardContentType::Image;
                    let target_hash = item.blob_hash.unwrap_or(item.blake3_hash);
                    let bmp = if is_img {
                        self.get_or_load_bitmap(&target_hash)
                    } else {
                        None
                    };
                    let src_name = if item.source_device == self.client.self_device_id() {
                        self.client.device_name().to_string()
                    } else {
                        self.discovered_devices
                            .iter()
                            .find(|d| d.device_id == item.source_device)
                            .map(|d| d.nickname.clone())
                            .unwrap_or_else(|| item.source_device.short_fingerprint())
                    };
                    ui.column()
                        .w_fill()
                        .p(14)
                        .gap(10)
                        .rounded(16)
                        .bg(pal.surface_high)
                        .border(1, pal.outline_variant)
                        .children(|ui| {
                            ui.row().w_fill().items_center().gap(8).children(|ui| {
                                icons::show(
                                    ui,
                                    if is_img { BlinkIcon::Image } else { BlinkIcon::Code },
                                    pal.on_surface_variant,
                                );
                                ui.text(format!("{clip_from_device} {src_name}"))
                                    .text_size(12)
                                    .font_medium()
                                    .text_color(pal.on_surface_variant);
                                if !is_img && !item.preview_text.trim().is_empty() {
                                    let meta = format_clip_meta(
                                        &item.preview_text,
                                        &clip_meta_lines,
                                        &clip_meta_chars,
                                    );
                                    ui.row()
                                        .px(6)
                                        .py(1.5)
                                        .rounded_full()
                                        .bg(pal.control_track(pal.is_dark()))
                                        .items_center()
                                        .children(|ui| {
                                            ui.text(&meta)
                                                .text_size(typo::CAPTION)
                                                .tabular_nums(true)
                                                .text_color(pal.on_surface_variant);
                                        });
                                }
                                ui.spacer();
                                ui.text(format_hlc_time(item.created_at))
                                    .text_size(11)
                                    .tabular_nums(true)
                                    .text_color(pal.on_surface_variant);
                                if tonal_pill_button(
                                    ui,
                                    &action_write_clip_short,
                                    Some(BlinkIcon::Copy),
                                    pal,
                                    Some(pal.primary),
                                    false,
                                ) {
                                    if is_img {
                                        act.copy_image_blob = Some(target_hash);
                                    } else if let Some(h) = item.blob_hash {
                                        act.copy_clip_blob = Some((h, item.preview_text.clone()));
                                    } else {
                                        act.copy_text = Some(item.preview_text.clone());
                                    }
                                }
                                if !is_img
                                    && ui
                                        .button(&action_forward_chat)
                                        .small()
                                        .ghost()
                                        .clicked()
                                {
                                    act.forward_clip_text =
                                        Some((item.blob_hash, item.preview_text.clone()));
                                }
                            });

                            if let Some(ref b) = bmp {
                                let (sw, sh) = b.size();
                                let (w, h) = fit_image_size(sw, sh, 320.0, 220.0);
                                let (_, img_resp) = ui
                                    .column()
                                    .w(w + 12.0)
                                    .h(h + 12.0)
                                    .p(6)
                                    .rounded(12)
                                    .bg(pal.surface_container)
                                    .children_with_response(|ui| {
                                        ui.image(b).size(w, h).alt(&image_click_preview).tooltip(&image_click_preview);
                                    });
                                if img_resp.hovered() {
                                    ui.set_cursor(CursorIcon::Pointer);
                                }
                                if img_resp.clicked() {
                                    let local_path = self
                                        .client
                                        .find_blob(&target_hash)
                                        .ok()
                                        .flatten()
                                        .and_then(|bl| bl.local_path.map(std::path::PathBuf::from));
                                    act.open_image_preview = Some(ImagePreviewState {
                                        blake3_hash: target_hash,
                                        title: item.preview_text.clone(),
                                        local_path,
                                        is_clipboard_image: true,
                                    });
                                }
                            } else {
                                let (line_count, char_count) = clip_text_stats(&item.preview_text);
                                let is_long = line_count > CLIP_COLLAPSE_LINES
                                    || char_count > CLIP_COLLAPSE_CHARS;
                                let is_expanded = self.expanded_clip_items.contains(&item.item_id);
                                ui.column()
                                    .w_fill()
                                    .min_w(0)
                                    .p(10)
                                    .gap(6)
                                    .rounded(12)
                                    .bg(pal.surface_container)
                                    .border(0.5, pal.outline_variant)
                                    .children(|ui| {
                                        let t = ui
                                            .text(&item.preview_text)
                                            .w_fill()
                                            .mono()
                                            .selectable()
                                            .text_size(12.5)
                                            .line_height(19.0);
                                        if is_long && !is_expanded {
                                            let _ = t.line_clamp(CLIP_COLLAPSE_LINES as u32);
                                        } else {
                                            drop(t);
                                        }
                                        if is_long {
                                            let toggle_label = if is_expanded {
                                                &clip_collapse
                                            } else {
                                                &clip_expand
                                            };
                                            let toggle_icon = if is_expanded {
                                                BlinkIcon::ArrowUp
                                            } else {
                                                BlinkIcon::ArrowDown
                                            };
                                            let (_, t_resp) = ui
                                                .row()
                                                .pt(2)
                                                .gap(4)
                                                .items_center()
                                                .children_with_response(|ui| {
                                                    icons::draw(ui, toggle_icon, 12.0, pal.primary);
                                                    ui.text(toggle_label)
                                                        .text_size(typo::CAPTION)
                                                        .font_medium()
                                                        .text_color(pal.primary);
                                                });
                                            if t_resp.hovered() {
                                                ui.set_cursor(CursorIcon::Pointer);
                                            }
                                            if t_resp.clicked() {
                                                act.toggle_clip_item = Some(item.item_id);
                                            }
                                        }
                                    });
                            }
                        });
                }
            }
        });
    }
}
