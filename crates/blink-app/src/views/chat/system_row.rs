//! Timeline auxiliary rows: empty state, date dividers, system notices, and scroll persistence.

use crate::icons::{self, BlinkIcon};
use super::helpers::avatar_colors;
use crate::state::{short_initial, BlinkApp, SavedScroll, UiActions};
use crate::theme::{typo, DshPalette};
use blink_core::{ConversationId, DeviceId};
use cpui::{CursorIcon, Response, Ui};

pub(super) fn render_today_and_empty(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    is_empty: bool,
    show_today_divider: bool,
    hlc_divider: &str,
    empty_chat: &str,
) {
    if show_today_divider {
        ui.row().w_fill().pb(6).justify_center().children(|ui| {
            ui.row()
                .px(10)
                .py(3)
                .rounded_full()
                .bg(pal.surface.alpha(0.75))
                .children(|ui| {
                    ui.text(hlc_divider)
                        .text_size(11)
                        .text_color(pal.on_surface_variant);
                });
        });
    }
    if is_empty {
        ui.column()
            .w_fill()
            .py(48)
            .items_center()
            .gap(8)
            .children(|ui| {
                icons::show(ui, BlinkIcon::Lock, pal.on_surface_variant);
                ui.text(empty_chat)
                    .text_size(13)
                    .text_color(pal.on_surface_variant);
            });
    }
}

pub(super) fn render_date_divider(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    is_first: bool,
    date_label: &str,
) {
    ui.row()
        .w_fill()
        .pt(if is_first { 2 } else { 14 })
        .pb(4)
        .justify_center()
        .children(|ui| {
            ui.row()
                .px(10)
                .py(2)
                .rounded_full()
                .bg(pal.on_surface_variant.alpha(0.14))
                .children(|ui| {
                    ui.text(date_label)
                        .text_size(11)
                        .text_color(pal.on_surface_variant);
                });
        });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_system_row(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    dark_mode: bool,
    tight_top: bool,
    is_decrypt_failed: bool,
    plain_text: &str,
    msg_decrypt_failed: &str,
    action_sync_keys: &str,
    act: &mut UiActions,
) {
    ui.row()
        .w_fill()
        .pt(if tight_top { 4 } else { 12 })
        .pb(2)
        .justify_center()
        .children(|ui| {
            if is_decrypt_failed {
                ui.row()
                    .px(12)
                    .py(6)
                    .gap(8)
                    .rounded_full()
                    .bg(pal.badge_bg(pal.warning, dark_mode))
                    .border(0.5, pal.warning.alpha(0.28))
                    .items_center()
                    .children(|ui| {
                        icons::draw(ui, BlinkIcon::Shield, 13.0, pal.warning);
                        ui.text(msg_decrypt_failed)
                            .text_size(typo::CAPTION)
                            .text_color(pal.warning);
                        let (_, sync_resp) = ui
                            .row()
                            .px(8)
                            .py(2.5)
                            .gap(4)
                            .rounded_full()
                            .bg(pal.surface_high.alpha(if dark_mode { 0.85 } else { 0.92 }))
                            .items_center()
                            .children_with_response(|ui| {
                                icons::draw(ui, BlinkIcon::RefreshCw, 11.0, pal.primary);
                                ui.text(action_sync_keys)
                                    .text_size(typo::CAPTION)
                                    .font_medium()
                                    .text_color(pal.primary);
                            });
                        if sync_resp.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if sync_resp.clicked() {
                            act.sync_keys = true;
                        }
                    });
            } else {
                ui.row()
                    .px(10)
                    .py(3)
                    .rounded_full()
                    .bg(pal.surface_container.alpha(0.72))
                    .children(|ui| {
                        ui.text(plain_text)
                            .text_size(11)
                            .text_color(pal.on_surface_variant);
                    });
            }
        });
}

impl BlinkApp {
    pub(super) fn sync_chat_scroll_state(
        &mut self,
        ui: &mut Ui<'_>,
        scroll_resp: &Response,
        active_conv: Option<ConversationId>,
        load_older_clicked: bool,
    ) {
        let current_metrics = ui.scroll_metrics(scroll_resp);
        #[cfg(test)]
        {
            self.last_chat_scroll = current_metrics;
        }
        if let Some(cid) = active_conv {
            if let Some(metrics) = current_metrics {
                self.last_chat_scroll_metrics = Some((cid, metrics.offset, metrics.extent));
            }
            if self.scroll_to_bottom_conv == Some(cid) {
                self.scroll_to_bottom_conv = None;
                self.pending_prepend_anchor = None;
                self.chat_away_from_bottom = false;
                self.chat_unread_below = 0;
                self.conv_scroll.insert(cid, SavedScroll::Bottom);
                ui.scroll_to_end(scroll_resp);
            } else if let Some(metrics) = current_metrics {
                if let Some((a_cid, old_offset, old_extent)) = self.pending_prepend_anchor {
                    if a_cid == cid && (metrics.extent - old_extent).abs() > 0.5 {
                        self.pending_prepend_anchor = None;
                        let new_offset = old_offset + (metrics.extent - old_extent).max(0.0);
                        ui.set_scroll_offset(scroll_resp, new_offset);
                        self.conv_scroll.insert(cid, SavedScroll::Offset(new_offset));
                        let remaining = (metrics.max_offset() - new_offset).max(0.0);
                        self.chat_away_from_bottom = remaining > 80.0;
                    } else if a_cid != cid {
                        self.pending_prepend_anchor = None;
                    }
                } else {
                    let at_end = ui.is_scrolled_to_end(scroll_resp);
                    let remaining = (metrics.max_offset() - metrics.offset).max(0.0);
                    let saved = if at_end {
                        SavedScroll::Bottom
                    } else {
                        SavedScroll::Offset(metrics.offset)
                    };
                    self.conv_scroll.insert(cid, saved);
                    if at_end || remaining <= 24.0 {
                        self.chat_away_from_bottom = false;
                        self.chat_unread_below = 0;
                    } else if remaining > 80.0 {
                        self.chat_away_from_bottom = true;
                    }
                }
            } else {
                match self
                    .conv_scroll
                    .get(&cid)
                    .copied()
                    .unwrap_or(SavedScroll::Bottom)
                {
                    SavedScroll::Bottom => {
                        self.chat_away_from_bottom = false;
                        self.chat_unread_below = 0;
                        ui.scroll_to_end(scroll_resp);
                    }
                    SavedScroll::Offset(offset) => ui.set_scroll_offset(scroll_resp, offset),
                }
            }
            if load_older_clicked {
                self.load_older_messages();
            }
        }
    }
}

impl BlinkApp {
    pub(super) fn render_chat_jump_pill(&self, ui: &mut Ui<'_>, pal: DshPalette) -> bool {
        if !self.chat_away_from_bottom || self.messages.is_empty() {
            return false;
        }
        let cnt = self.chat_unread_below.to_string();
        let new_lbl = self
            .i18n
            .t_vars("chat-new-messages-below", &[("count", cnt.as_str())]);
        let tip = self.i18n.t("chat-jump-bottom");
        render_jump_to_bottom_pill(
            ui,
            pal,
            self.dark_mode,
            self.chat_unread_below,
            &new_lbl,
            &tip,
        )
    }
}

pub(super) fn render_jump_to_bottom_pill(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    dark_mode: bool,
    unread_below: u32,
    new_msgs_label: &str,
    tooltip: &str,
) -> bool {
    let has_new = unread_below > 0;
    let bg = if dark_mode {
        pal.surface_high.alpha(0.94)
    } else {
        pal.surface_high.alpha(0.96)
    };
    let hover_bg = if has_new {
        pal.tint_soft(dark_mode)
    } else {
        pal.surface_container
    };
    let border = if has_new {
        pal.primary.alpha(0.36)
    } else {
        pal.glass_border
    };
    let (_, resp) = ui
        .row()
        .absolute()
        .bottom(14)
        .right(18)
        .h(34)
        .min_w(34)
        .px(if has_new { 12 } else { 0 })
        .gap(6)
        .rounded_full()
        .bg(bg)
        .border(1, border)
        .shadow(14, 4, pal.glass_shadow)
        .items_center()
        .justify_center()
        .hover(|s| s.bg(hover_bg))
        .children_with_response(|ui| {
            icons::draw(ui, BlinkIcon::ArrowDown, 15.0, pal.primary);
            if has_new {
                ui.text(new_msgs_label)
                    .text_size(typo::CAPTION)
                    .font_semibold()
                    .tabular_nums(true)
                    .text_color(pal.primary);
            }
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
        ui.tooltip(&resp, tooltip);
    }
    resp.clicked()
}

pub(super) fn render_peer_avatar(
    ui: &mut Ui<'_>,
    pal: DshPalette,
    dark_mode: bool,
    is_group: bool,
    is_group_start: bool,
    sender_id: DeviceId,
    primary_label: &str,
) {
    if is_group_start {
        let (av_bg, av_fg) = avatar_colors(sender_id, pal, dark_mode, is_group);
        ui.column()
            .w(32)
            .h(32)
            .rounded_full()
            .bg(av_bg)
            .border(1, av_fg.alpha(if dark_mode { 0.22 } else { 0.14 }))
            .items_center()
            .justify_center()
            .children(|ui| {
                ui.text(short_initial(primary_label))
                    .text_size(12)
                    .font_semibold()
                    .text_color(av_fg);
            });
    } else {
        ui.column().w(32).h(1).children(|_| {});
    }
}
