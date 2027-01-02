//! Native `cpui` renderer for unified `blink_core::markdown` AST blocks.

use super::helpers::{
    mention_segments, BubbleCtx, MSG_BODY_FONT_SIZE, MSG_BODY_LINE_HEIGHT,
};
use crate::icons::{self, BlinkIcon};
use crate::state::UiActions;
use crate::theme::typo;
use blink_core::{MdBlock, MdSpan};
use cpui::{Color, CursorIcon, FontWeight, Response, Ui};

pub(super) fn render_markdown_blocks(
    ui: &mut Ui<'_>,
    blocks: &[MdBlock],
    ctx: &BubbleCtx<'_>,
    act: &mut UiActions,
) -> Response {
    render_markdown_blocks_styled(
        ui,
        blocks,
        ctx,
        ctx.mention_names,
        MSG_BODY_FONT_SIZE,
        MSG_BODY_LINE_HEIGHT,
        act,
    )
}

fn render_markdown_blocks_styled(
    ui: &mut Ui<'_>,
    blocks: &[MdBlock],
    ctx: &BubbleCtx<'_>,
    mention_names: &[String],
    base_size: f32,
    base_lh: f32,
    act: &mut UiActions,
) -> Response {
    let inline_code_bg = if ctx.dark_mode {
        ctx.pal.on_surface.alpha(0.12)
    } else if ctx.is_self {
        Color::hex(0xFFFFFF).alpha(0.55)
    } else {
        ctx.pal.on_surface.alpha(0.07)
    };
    let code_block_bg = if ctx.dark_mode {
        ctx.pal.background.alpha(0.58)
    } else if ctx.is_self {
        Color::hex(0xFFFFFF).alpha(0.68)
    } else {
        ctx.pal.surface_low
    };
    let hover_bg = if ctx.is_self && !ctx.dark_mode {
        Color::hex(0xFFFFFF).alpha(0.55)
    } else {
        ctx.pal.tint_soft(ctx.dark_mode)
    };

    if let [MdBlock::Paragraph(spans)] = blocks {
        return render_md_spans(
            ui,
            spans,
            mention_names,
            ctx.bubble_fg,
            ctx.pal.primary,
            inline_code_bg,
            base_size,
            base_lh,
            None,
            act,
        );
    }

    let (_, resp) = ui
        .column()
        .w_fill()
        .min_w(0)
        .gap(6)
        .children_with_response(|ui| {
            for block in blocks {
                match block {
                    MdBlock::Paragraph(spans) => {
                        render_md_spans(
                            ui,
                            spans,
                            mention_names,
                            ctx.bubble_fg,
                            ctx.pal.primary,
                            inline_code_bg,
                            base_size,
                            base_lh,
                            None,
                            act,
                        );
                    }
                    MdBlock::Heading { level, spans } => {
                        let (size, lh) = match level {
                            1 => (base_size + 3.0, base_lh + 4.0),
                            2 => (base_size + 1.5, base_lh + 2.0),
                            _ => (base_size + 0.5, base_lh + 1.0),
                        };
                        render_md_spans(
                            ui,
                            spans,
                            mention_names,
                            ctx.bubble_fg,
                            ctx.pal.primary,
                            inline_code_bg,
                            size,
                            lh,
                            Some(FontWeight::SEMIBOLD),
                            act,
                        );
                    }
                    MdBlock::Quote(spans) => {
                        ui.row()
                            .w_fill()
                            .min_w(0)
                            .gap(8)
                            .items_stretch()
                            .children(|ui| {
                                ui.column()
                                    .w(3)
                                    .rounded_full()
                                    .bg(ctx.pal.primary.alpha(0.55))
                                    .children(|_| {});
                                ui.column().w_fill().min_w(0).py(1).children(|ui| {
                                    render_md_spans(
                                        ui,
                                        spans,
                                        mention_names,
                                        ctx.meta_fg,
                                        ctx.pal.primary,
                                        inline_code_bg,
                                        base_size,
                                        base_lh,
                                        None,
                                        act,
                                    );
                                });
                            });
                    }
                    MdBlock::ListItem {
                        ordered,
                        index,
                        spans,
                    } => {
                        let marker = if *ordered {
                            format!("{index}.")
                        } else {
                            "•".to_string()
                        };
                        ui.row()
                            .w_fill()
                            .min_w(0)
                            .gap(6)
                            .items_start()
                            .children(|ui| {
                                ui.text(&marker)
                                    .text_size(base_size)
                                    .line_height(base_lh)
                                    .tabular_nums(true)
                                    .text_color(ctx.meta_fg);
                                ui.column().w_fill().min_w(0).children(|ui| {
                                    render_md_spans(
                                        ui,
                                        spans,
                                        mention_names,
                                        ctx.bubble_fg,
                                        ctx.pal.primary,
                                        inline_code_bg,
                                        base_size,
                                        base_lh,
                                        None,
                                        act,
                                    );
                                });
                            });
                    }
                    MdBlock::CodeBlock { lang, code } => {
                        render_code_block(
                            ui,
                            lang.as_deref(),
                            code,
                            ctx,
                            code_block_bg,
                            hover_bg,
                            act,
                        );
                    }
                }
            }
        });
    resp
}

#[allow(clippy::too_many_arguments)]
fn render_md_spans(
    ui: &mut Ui<'_>,
    spans: &[MdSpan],
    mention_names: &[String],
    fg: Color,
    accent: Color,
    code_bg: Color,
    font_size: f32,
    line_height: f32,
    base_weight: Option<FontWeight>,
    act: &mut UiActions,
) -> Response {
    let (clicked_url, resp) = ui
        .rich_text::<String>(|runs| {
            for span in spans {
                match span {
                    MdSpan::Text(s) => {
                        for (part, is_mention) in mention_segments(s, mention_names) {
                            if is_mention {
                                runs.bold(part).text_color(accent);
                            } else {
                                let mut r = runs.text(part);
                                if let Some(w) = base_weight {
                                    r = r.font_weight(w);
                                }
                                let _ = r;
                            }
                        }
                    }
                    MdSpan::Styled {
                        text,
                        bold,
                        italic,
                        strike,
                    } => {
                        let mut r = runs.text(text);
                        if *bold {
                            r = r.font_bold();
                        } else if let Some(w) = base_weight {
                            r = r.font_weight(w);
                        }
                        if *italic {
                            r = r.italic();
                        }
                        if *strike {
                            r = r.line_through();
                        }
                        let _ = r;
                    }
                    MdSpan::Code(code) => {
                        let mut r = runs.code(code).bg(code_bg).text_color(fg);
                        if let Some(w) = base_weight {
                            r = r.font_weight(w);
                        }
                        let _ = r;
                    }
                    MdSpan::Link { label, url } => {
                        let mut r = runs.link(label, url.clone()).text_color(accent).underline();
                        if let Some(w) = base_weight {
                            r = r.font_weight(w);
                        }
                        let _ = r;
                    }
                }
            }
        })
        .selectable()
        .text_size(font_size)
        .line_height(line_height)
        .text_color(fg)
        .w_fill()
        .key_with_response();

    if let Some(url) = clicked_url {
        act.open_url = Some(url);
    }
    resp
}

fn render_code_block(
    ui: &mut Ui<'_>,
    lang: Option<&str>,
    code: &str,
    ctx: &BubbleCtx<'_>,
    bg: Color,
    hover_bg: Color,
    act: &mut UiActions,
) {
    ui.column()
        .w_fill()
        .min_w(0)
        .px(10)
        .py(8)
        .gap(6)
        .rounded(8)
        .bg(bg)
        .border(0.5, ctx.pal.outline_variant)
        .children(|ui| {
            ui.row()
                .w_fill()
                .min_w(0)
                .gap(8)
                .items_center()
                .justify_between()
                .children(|ui| {
                    ui.text(lang.unwrap_or("code"))
                        .text_size(typo::CAPTION)
                        .line_height(15.0)
                        .font_medium()
                        .text_color(ctx.meta_fg);
                    let (_, copy_resp) = ui
                        .row()
                        .px(6)
                        .py(2)
                        .gap(4)
                        .rounded(6)
                        .items_center()
                        .hover(|s| s.bg(hover_bg))
                        .children_with_response(|ui| {
                            icons::draw(ui, BlinkIcon::Copy, 11.5, ctx.pal.primary);
                            ui.text(ctx.action_write_clip)
                                .text_size(typo::CAPTION)
                                .line_height(15.0)
                                .font_medium()
                                .text_color(ctx.pal.primary);
                        });
                    if copy_resp.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if copy_resp.clicked() {
                        act.copy_text = Some(code.to_string());
                    }
                });
            let display_code = if code.is_empty() { " " } else { code };
            ui.rich_text::<()>(|runs| {
                runs.text(display_code).mono();
            })
            .selectable()
            .text_size(typo::UI - 0.5)
            .line_height(18.5)
            .text_color(ctx.bubble_fg)
            .w_fill();
        });
}

pub(super) fn clipboard_preview_slice(text: &str, max_lines: usize, max_chars: usize) -> &str {
    let mut lines = 1usize;
    for (chars, (idx, ch)) in text.char_indices().enumerate() {
        if chars >= max_chars {
            return &text[..idx];
        }
        if ch == '\n' {
            if lines >= max_lines {
                return &text[..idx];
            }
            lines += 1;
        }
    }
    text
}

pub(super) fn render_clipboard_markdown(
    ui: &mut Ui<'_>,
    text: &str,
    collapsed: bool,
    max_lines: usize,
    max_chars: usize,
    ctx: &BubbleCtx<'_>,
    act: &mut UiActions,
) -> Response {
    let preview = if collapsed {
        clipboard_preview_slice(text, max_lines, max_chars)
    } else {
        text
    };
    let blocks = blink_core::parse_markdown(preview);
    if blink_core::is_plain_markdown(&blocks) {
        let t = ui
            .text(text)
            .w_fill()
            .selectable()
            .text_size(typo::UI)
            .line_height(20.0)
            .text_color(ctx.bubble_fg);
        if collapsed {
            t.line_clamp(max_lines as u32).response()
        } else {
            t.response()
        }
    } else {
        render_markdown_blocks_styled(ui, &blocks, ctx, &[], typo::UI, 20.0, act)
    }
}
