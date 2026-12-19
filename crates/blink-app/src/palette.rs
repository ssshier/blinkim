//! Global search, shared by the chat toolbar and Cmd/Ctrl+K.
use crate::icons::{self, BlinkIcon};
use crate::state::{format_hlc_time, BlinkApp, NavView, UiActions};
use crate::theme::DshPalette;
use blink_core::{
    ClipboardContentType, ClipboardItemRecord, ConversationSummary, ConversationType, SearchHit,
};
use blink_i18n::I18n;
use cpui::{CursorIcon, Key, Response, Ui};

const DIALOG: &str = "cmd_palette";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Scope {
    #[default]
    All,
    Chats,
    Messages,
    Clipboard,
}

#[derive(Default)]
pub(crate) struct Palette {
    query: String,
    scope: Scope,
    selected: usize,
    // Invalidate on edit or message refresh, not on cursor blinks and hover frames.
    pub(crate) message_hits: Option<Vec<SearchHit>>,
}

enum Entry<'a> {
    Chat(&'a ConversationSummary),
    Message(&'a ConversationSummary, &'a SearchHit),
    Clip(&'a ClipboardItemRecord),
}

impl Entry<'_> {
    fn scope(&self) -> Scope {
        match self {
            Self::Chat(_) => Scope::Chats,
            Self::Message(..) => Scope::Messages,
            Self::Clip(_) => Scope::Clipboard,
        }
    }

    fn activate(&self, act: &mut UiActions) {
        match self {
            Self::Chat(c) | Self::Message(c, _) => act.select_conv = Some(c.conv_id),
            Self::Clip(item) if item.content_type == ClipboardContentType::Image => {
                act.copy_image_blob = Some(item.blob_hash.unwrap_or(item.blake3_hash));
            }
            Self::Clip(item) => act.copy_text = Some(item.preview_text.clone()),
        }
    }

    fn row(&self, ui: &mut Ui<'_>, pal: DshPalette, selected: bool, i18n: &I18n) -> Response {
        let fallback;
        let image_title;
        let (icon, title, detail, time) = match self {
            Self::Chat(c) => {
                let icon = match c.conv_type {
                    ConversationType::SelfCluster => BlinkIcon::Bookmark,
                    ConversationType::Group => BlinkIcon::Users,
                    ConversationType::Chat => BlinkIcon::User,
                };
                (
                    icon,
                    &c.title,
                    Some(match c.last_preview.as_deref() {
                        Some(text) => text,
                        None => {
                            fallback = i18n.t("e2ee-session");
                            &fallback
                        }
                    }),
                    c.last_msg_hlc.wall_ms(),
                )
            }
            Self::Message(c, h) => (
                BlinkIcon::MessageSquare,
                &c.title,
                Some(h.snippet.as_str()),
                h.hlc_ts.wall_ms(),
            ),
            Self::Clip(item) => {
                let icon = match item.content_type {
                    ClipboardContentType::Image => BlinkIcon::Image,
                    ClipboardContentType::FileRef => BlinkIcon::File,
                    ClipboardContentType::Text => BlinkIcon::Clipboard,
                };
                let title = if item.content_type == ClipboardContentType::Image {
                    let label = i18n.t("palette-image");
                    image_title = match item
                        .preview_text
                        .strip_prefix("[Image ")
                        .and_then(|s| s.strip_suffix(']'))
                    {
                        Some(size) => format!("{label} · {size}"),
                        None => label,
                    };
                    &image_title
                } else {
                    &item.preview_text
                };
                (icon, title, None, 0)
            }
        };
        let bg = if selected {
            pal.tint_soft(pal.is_dark())
        } else {
            pal.surface.alpha(0.0)
        };
        let tint = if detail.is_some() {
            pal.primary
        } else {
            pal.on_surface_variant
        };
        let (_, response) = ui
            .row()
            .w_fill()
            .h(if detail.is_some() { 54 } else { 42 })
            .px(10)
            .gap(10)
            .items_center()
            .rounded(11)
            .bg(bg)
            .hover(|s| s.bg(if selected { bg } else { pal.surface_container }))
            .children_with_response(|ui| {
                ui.column()
                    .w(34)
                    .h(34)
                    .rounded(if detail.is_some() { 17 } else { 8 })
                    .items_center()
                    .justify_center()
                    .bg(if selected {
                        pal.primary
                    } else {
                        tint.alpha(0.10)
                    })
                    .children(|ui| {
                        icons::draw(ui, icon, 16.0, if selected { pal.on_primary } else { tint })
                    });
                ui.column().w_fill().min_w(0).gap(2).children(|ui| {
                    let text = ui
                        .text(single_line(title))
                        .truncate()
                        .text_size(13)
                        .text_color(if selected {
                            pal.user_bubble_fg
                        } else {
                            pal.on_surface
                        });
                    if detail.is_some() {
                        text.font_semibold();
                    } else {
                        text.font_medium();
                    }
                    if let Self::Message(_, hit) = self {
                        message_snippet(ui, pal, &hit.snippet);
                    } else if let Some(preview) = detail {
                        ui.text(single_line(preview))
                            .truncate()
                            .text_size(12)
                            .text_color(pal.on_surface_variant);
                    }
                });
                if detail.is_none() {
                    icons::draw(
                        ui,
                        BlinkIcon::Copy,
                        15.0,
                        if selected {
                            pal.primary
                        } else {
                            pal.on_surface_variant
                        },
                    );
                } else if time > 0 {
                    ui.text(format_hlc_time(time))
                        .text_size(11)
                        .tabular_nums(true)
                        .text_color(pal.on_surface_variant);
                }
            });
        if response.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        response
    }
}

fn single_line(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains(['\n', '\r', '\t']) {
        text.split_whitespace().collect::<Vec<_>>().join(" ").into()
    } else {
        text.into()
    }
}

// The store wraps each FTS match in square brackets.
fn message_snippet(ui: &mut Ui<'_>, pal: DshPalette, snippet: &str) {
    let text = single_line(snippet);
    ui.rich_text::<()>(|runs| {
        let mut rest = text.as_ref();
        while let Some((prefix, tail)) = rest.split_once('[') {
            let Some((matched, suffix)) = tail.split_once(']') else {
                break;
            };
            runs.text(prefix);
            runs.text(matched).text_color(pal.primary).font_bold();
            rest = suffix;
        }
        runs.text(rest);
    })
    .text_size(12)
    .text_color(pal.on_surface_variant)
    .truncate();
}

impl BlinkApp {
    fn update_message_hits(&mut self) {
        let query = self.palette.query.trim();
        if query.is_empty()
            || self.palette.message_hits.is_some()
            || !matches!(self.palette.scope, Scope::All | Scope::Messages)
        {
            return;
        }
        // Treat punctuation in file names and pasted text as literal input.
        let terms = query
            .split_whitespace()
            .map(|t| format!("\"{}\"*", t.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" ");
        self.palette.message_hits =
            Some(self.client.search_messages(&terms, 50).unwrap_or_default());
    }

    fn palette_entries(&self) -> Vec<Entry<'_>> {
        let q = self.palette.query.trim().to_lowercase();
        let scope = self.palette.scope;
        let limit = if scope == Scope::All { 3 } else { 50 };
        let mut entries = Vec::new();
        if matches!(scope, Scope::All | Scope::Chats) {
            entries.extend(
                self.conversations
                    .iter()
                    .filter(|c| q.is_empty() || c.title.to_lowercase().contains(&q))
                    .take(limit)
                    .map(Entry::Chat),
            );
        }
        if !q.is_empty() && matches!(scope, Scope::All | Scope::Messages) {
            let hits = self.palette.message_hits.as_deref().unwrap_or_default();
            entries.extend(
                hits.iter()
                    .filter_map(|h| {
                        self.conversations
                            .iter()
                            .find(|c| c.conv_id == h.conv_id)
                            .map(|c| Entry::Message(c, h))
                    })
                    .take(if scope == Scope::All { 6 } else { 50 }),
            );
        }
        if matches!(scope, Scope::All | Scope::Clipboard) {
            let image = self.i18n.t("palette-image").to_lowercase();
            entries.extend(
                self.clipboard_items
                    .iter()
                    .filter(|item| {
                        q.is_empty()
                            || item.preview_text.to_lowercase().contains(&q)
                            || (item.content_type == ClipboardContentType::Image
                                && image.contains(&q))
                    })
                    .take(limit)
                    .map(Entry::Clip),
            );
        }
        entries
    }

    pub(crate) fn render_palette(&mut self, ui: &mut Ui<'_>, pal: DshPalette, act: &mut UiActions) {
        if act.open_cmd_palette {
            self.palette = Palette::default();
            ui.open_dialog(DIALOG);
        }
        let close = ui.dialog(DIALOG).children(|ui| {
            let height = (ui.window_size().1 - 204.0).clamp(96.0, 352.0);
            ui.column().w_fill().gap(9).children(|ui| {
                let (input, dismiss) = ui
                    .row()
                    .w_fill()
                    .h(44)
                    .px(10)
                    .gap(9)
                    .items_center()
                    .rounded(12)
                    .bg(pal.surface_high)
                    .border(1, pal.outline_variant)
                    .focus_within(|s| s.border(1, pal.primary.alpha(0.65)))
                    .children(|ui| {
                        icons::draw(ui, BlinkIcon::Search, 19.0, pal.primary);
                        let input = ui
                            .text_input(&mut self.palette.query)
                            .aria_label(self.i18n.t("palette-title"))
                            .placeholder(self.i18n.t("palette-placeholder"))
                            .w_fill()
                            .unframed()
                            .autofocus()
                            .clearable()
                            .response();
                        let dismiss = ui
                            .button("Esc")
                            .small()
                            .tooltip(self.i18n.t("action-close"))
                            .clicked();
                        (input, dismiss)
                    });
                let tabs = [
                    (Scope::All, self.i18n.t("palette-all")),
                    (Scope::Chats, self.i18n.t("palette-chats")),
                    (Scope::Messages, self.i18n.t("palette-messages")),
                    (Scope::Clipboard, self.i18n.t("palette-clipboard")),
                ];
                let switched = ui.tabs(&mut self.palette.scope, &tabs).line().changed();
                if switched || act.open_cmd_palette {
                    ui.focus(&input);
                }
                if input.changed() {
                    self.palette.message_hits = None;
                }
                let reset = switched || input.changed() || act.open_cmd_palette;
                let down = ui.key_pressed_on(&input, Key::Down);
                let up = ui.key_pressed_on(&input, Key::Up);
                let empty_query = self.palette.query.trim().is_empty();
                let scope = self.palette.scope;
                let mut selected = if reset { 0 } else { self.palette.selected };
                let recent = self.i18n.t("palette-recent");
                self.update_message_hits();
                let entries = self.palette_entries();
                let len = entries.len();
                selected = selected.min(len.saturating_sub(1));
                if len > 0 {
                    if down {
                        selected = (selected + 1) % len;
                    }
                    if up {
                        selected = (selected + len - 1) % len;
                    }
                }
                let mut chosen = input.submitted().then_some(selected);
                let (_, scroll) = ui
                    .scroll()
                    .w_fill()
                    .h(height)
                    .gap(0)
                    .children_with_response(|ui| {
                        if len == 0 {
                            let label = match (scope, empty_query) {
                                (Scope::Messages, true) => "palette-message-hint",
                                (Scope::Clipboard, true) => "clip-empty-title",
                                _ => "palette-empty",
                            };
                            ui.column()
                                .w_fill()
                                .h(height)
                                .items_center()
                                .justify_center()
                                .gap(8)
                                .children(|ui| {
                                    icons::draw(ui, BlinkIcon::Search, 26.0, pal.primary);
                                    ui.text(self.i18n.t(label)).font_semibold().text_size(14);
                                    if !empty_query {
                                        ui.text(self.i18n.t("palette-try-again"))
                                            .text_size(12)
                                            .text_color(pal.on_surface_variant);
                                    }
                                });
                        }
                        let mut last = None;
                        for (i, item) in entries.iter().enumerate() {
                            let section = item.scope();
                            if scope == Scope::All && last != Some(section) {
                                let title = match section {
                                    Scope::Chats if empty_query => &recent,
                                    Scope::Chats => &tabs[1].1,
                                    Scope::Messages => &tabs[2].1,
                                    _ => &tabs[3].1,
                                };
                                ui.row().w_fill().h(28).px(8).items_center().children(|ui| {
                                    ui.text(title)
                                        .text_size(12)
                                        .font_semibold()
                                        .text_color(pal.on_surface_variant);
                                });
                                last = Some(section);
                            }
                            let response = item.row(ui, pal, i == selected, &self.i18n);
                            if response.clicked() {
                                chosen = Some(i);
                            }
                            if i == selected && (up || down) {
                                ui.scroll_into_view(&response);
                            }
                        }
                    });
                if reset || ((up || down) && selected == 0) {
                    ui.set_scroll_offset(&scroll, 0);
                }
                let copy = entries
                    .get(selected)
                    .is_some_and(|e| e.scope() == Scope::Clipboard);
                let activate = chosen.and_then(|i| entries.get(i));
                if let Some(entry) = activate {
                    entry.activate(act);
                }
                let activated = activate.is_some();
                self.palette.selected = selected;
                ui.separator();
                footer(ui, pal, &self.i18n, len > 0, copy);
                dismiss || activated
            })
        });
        if close == Some(true) {
            if act.select_conv.is_some() {
                self.nav = NavView::Chat;
            }
            ui.close_dialog(DIALOG);
            ui.request_repaint();
        }
    }
}

fn footer(ui: &mut Ui<'_>, pal: DshPalette, i18n: &I18n, has_results: bool, copy: bool) {
    let wide = ui.window_size().0 >= 500.0;
    ui.row()
        .w_fill()
        .items_center()
        .gap(6)
        .h(24)
        .text_size(11)
        .text_color(pal.on_surface_variant)
        .children(|ui| {
            if has_results {
                ui.kbd("↑");
                ui.kbd("↓");
                ui.text(i18n.t("palette-select"));
                ui.kbd("Enter");
                ui.text(i18n.t(if copy { "palette-copy" } else { "palette-open" }));
            }
            ui.spacer();
            if wide {
                icons::draw(ui, BlinkIcon::Lock, 13.0, pal.on_surface_variant);
                ui.text(i18n.t("palette-local"));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{dsh_theme, DshAccent};
    use blink_sdk::BlinkConfig;
    use cpui::{Context, Offscreen, Shortcut};

    fn app() -> BlinkApp {
        BlinkApp::initialize(BlinkConfig {
            data_dir: ":memory:".into(),
            enable_lan_discovery: false,
            ..Default::default()
        })
        .unwrap()
    }

    #[test]
    fn keyboard_opens_selected_chat_and_filters_without_sending_draft() {
        let mut app = app();
        let first = app.active_conv.unwrap();
        app.composer_text = "Unsent draft".into();
        app.client.create_group("Design".into(), vec![]).unwrap();
        app.refresh();
        let mut theme = dsh_theme(false, DshAccent::Mist);
        theme.motion = 0.0;
        let mut ctx = Context::new(theme);
        let mut target = Offscreen::new(940.0, 650.0, 1.0).unwrap();
        let initial = app.conversations[0].conv_id;
        let expected = app.conversations[1].conv_id;
        app.active_conv = Some(initial);
        ctx.input.shortcuts.push(Shortcut::command('k'));
        for _ in 0..4 {
            ctx.frame(&mut target, &mut app);
        }
        ctx.input.keys.push(Key::Down);
        ctx.frame(&mut target, &mut app);
        assert_eq!(app.palette.selected, 1);
        ctx.input.keys.push(Key::Enter);
        ctx.frame(&mut target, &mut app);
        assert_eq!(app.active_conv, Some(expected));
        app.client
            .send_text(first, "report-2026.pdf".into(), None, vec![])
            .unwrap();
        app.refresh();
        ctx.frame(&mut target, &mut app);
        ctx.input.shortcuts.push(Shortcut::command('k'));
        for _ in 0..4 {
            ctx.frame(&mut target, &mut app);
        }
        ctx.input.text.push_str("report-202");
        ctx.frame(&mut target, &mut app);
        assert_eq!(app.palette.query, "report-202");
        assert_eq!(app.palette_entries().len(), 1);
        ctx.input.text.push_str("xyz");
        ctx.frame(&mut target, &mut app);
        assert!(app.palette_entries().is_empty());
        ctx.input.keys.push(Key::Escape);
        ctx.frame(&mut target, &mut app);
        assert_eq!(app.active_conv, Some(expected));
        assert!(app.composer_text.is_empty());
        assert_eq!(app.drafts.get(&initial).map(String::as_str), Some("Unsent draft"));
        assert!(app
            .client
            .list_messages(initial, None, 10)
            .unwrap()
            .iter()
            .all(|m| !matches!(&m.body, blink_core::MessageBody::Text { text, .. } if text == "Unsent draft")));
        app.select_conversation(initial);
        assert_eq!(app.composer_text, "Unsent draft");
        app.client.shutdown();
    }

    #[test]
    fn clipboard_actions_use_original_text_or_image_hash() {
        let mut app = app();
        let mut item = ClipboardItemRecord {
            item_id: [0; 16],
            blake3_hash: [1; 32],
            source_device: app.client.self_device_id(),
            content_type: ClipboardContentType::Text,
            preview_text: "First\nSecond".into(),
            blob_hash: None,
            created_at: 0,
        };
        let mut act = UiActions::default();
        Entry::Clip(&item).activate(&mut act);
        assert_eq!(act.copy_text.as_deref(), Some("First\nSecond"));
        item.content_type = ClipboardContentType::Image;
        item.preview_text = "[Image 12 KB]".into();
        item.blob_hash = Some([2; 32]);
        app.clipboard_items.push(item);
        app.palette.scope = Scope::Clipboard;
        app.palette.query = "图片".into();
        let mut act = UiActions::default();
        app.palette_entries()[0].activate(&mut act);
        assert_eq!(act.copy_image_blob, Some([2; 32]));
        assert!(act.copy_text.is_none());
        app.client.shutdown();
    }
}
