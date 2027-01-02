//! Lightweight, linear-time HTML-to-basic-Markdown converter for rich clipboard paste.
//! Maps only the Markdown subset rendered by `crate::markdown` and falls back to `plain_fallback`
//! whenever HTML carries no semantic formatting or looks like IDE syntax-highlighted code.

#[path = "html_markdown_helpers.rs"]
mod helpers;

use helpers::{
    collapse_inline_ws, decode_entities, detect_inline_style, extract_attr,
    extract_cf_html_fragment, extract_code_lang, find_tag_end, format_heading, format_inline_code,
    format_link, format_pre, format_quote, format_styled, looks_like_ide_code_html,
    looks_like_markdown_source, normalize_markdown, sanitize_href,
};

const MAX_HTML_BYTES: usize = 256 * 1024;
const MAX_FRAME_DEPTH: usize = 64;

/// Resolve clipboard text by converting rich HTML into BlinkIM's basic Markdown subset
/// when semantic formatting is present, otherwise returning `plain` verbatim.
pub fn resolve_rich_clipboard_text(html: Option<&str>, plain: &str) -> String {
    match html {
        Some(raw) if !raw.trim().is_empty() => html_to_markdown(raw, plain),
        _ => plain.to_string(),
    }
}

/// Convert clipboard HTML into BlinkIM's basic Markdown subset, falling back to `plain_fallback`
/// if the input is oversized, looks like IDE-highlighted source code, already contains Markdown
/// syntax in `plain_fallback`, or carries no semantic Markdown formatting.
pub fn html_to_markdown(html: &str, plain_fallback: &str) -> String {
    let trimmed = html.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_HTML_BYTES {
        return plain_fallback.to_string();
    }
    if looks_like_markdown_source(plain_fallback) {
        return plain_fallback.to_string();
    }

    let fragment = extract_cf_html_fragment(trimmed);
    if looks_like_ide_code_html(fragment) {
        return plain_fallback.to_string();
    }

    let mut conv = Converter::new();
    conv.parse(fragment);
    let out = normalize_markdown(&conv.finish());
    if !conv.has_rich_signal || out.is_empty() {
        plain_fallback.to_string()
    } else {
        out
    }
}

#[derive(Clone, Debug)]
enum ListKind {
    Unordered,
    Ordered(u32),
}

#[derive(Clone, Debug)]
enum FrameKind {
    Styled {
        bold: bool,
        italic: bool,
        strike: bool,
    },
    InlineCode,
    Link(Option<String>),
    Pre { lang: Option<String> },
    Quote,
    Heading(u8),
}

struct Frame {
    tag: String,
    kind: FrameKind,
    buf: String,
}

struct Converter {
    out: String,
    frames: Vec<Frame>,
    lists: Vec<ListKind>,
    skip_tag: Option<(String, usize)>,
    has_rich_signal: bool,
    in_pre: usize,
    in_code: usize,
    in_heading: usize,
}

impl Converter {
    fn new() -> Self {
        Self {
            out: String::new(),
            frames: Vec::new(),
            lists: Vec::new(),
            skip_tag: None,
            has_rich_signal: false,
            in_pre: 0,
            in_code: 0,
            in_heading: 0,
        }
    }

    fn buf_mut(&mut self) -> &mut String {
        self.frames
            .last_mut()
            .map(|f| &mut f.buf)
            .unwrap_or(&mut self.out)
    }

    fn keep_leading_space(&self) -> bool {
        matches!(
            self.frames.last().map(|f| &f.kind),
            Some(FrameKind::Styled { .. })
        )
    }

    fn ensure_newlines(&mut self, count: usize) {
        let buf = self.buf_mut();
        if buf.is_empty() {
            return;
        }
        let trailing = buf.bytes().rev().take_while(|&b| b == b'\n').count();
        for _ in trailing..count {
            buf.push('\n');
        }
    }

    fn push_text(&mut self, raw: &str) {
        if self.skip_tag.is_some() || raw.is_empty() {
            return;
        }
        let decoded = decode_entities(raw);
        if self.in_pre > 0 {
            let normalized = decoded.replace("\r\n", "\n").replace('\r', "\n");
            self.buf_mut().push_str(&normalized);
            return;
        }
        let mut collapsed = collapse_inline_ws(&decoded);
        if self.in_code > 0 {
            self.buf_mut().push_str(&collapsed);
            return;
        }
        if collapsed.is_empty() {
            return;
        }
        let keep_lead = self.keep_leading_space();
        let buf = self.buf_mut();
        if collapsed.starts_with(' ')
            && !keep_lead
            && (buf.is_empty() || buf.ends_with('\n') || buf.ends_with(' '))
        {
            collapsed.remove(0);
        }
        buf.push_str(&collapsed);
    }

    fn parse(&mut self, html: &str) {
        let bytes = html.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'<' {
                if html[i..].starts_with("<!--") {
                    if let Some(end) = html[i + 4..].find("-->") {
                        i = i + 4 + end + 3;
                        continue;
                    }
                    break;
                }
                if let Some(close) = find_tag_end(html, i + 1) {
                    self.handle_tag(&html[i + 1..close]);
                    i = close + 1;
                    continue;
                }
            }
            let next_lt = html[i..].find('<').map(|p| i + p).unwrap_or(bytes.len());
            if next_lt == i {
                self.push_text("<");
                i += 1;
            } else {
                self.push_text(&html[i..next_lt]);
                i = next_lt;
            }
        }
    }

    fn handle_tag(&mut self, raw_tag: &str) {
        let trimmed = raw_tag.trim();
        if trimmed.is_empty() || trimmed.starts_with('!') || trimmed.starts_with('?') {
            return;
        }
        let is_close = trimmed.starts_with('/');
        let self_closing = !is_close && trimmed.ends_with('/');
        let body = trimmed.trim_start_matches('/').trim_end_matches('/').trim();
        let name_end = body
            .find(|c: char| c.is_ascii_whitespace() || c == '/')
            .unwrap_or(body.len());
        let tag = body[..name_end].to_ascii_lowercase();
        let attrs = body[name_end..].trim();

        if let Some((ref skip, ref mut depth)) = self.skip_tag {
            if &tag == skip {
                if is_close {
                    *depth = depth.saturating_sub(1);
                    if *depth == 0 {
                        self.skip_tag = None;
                    }
                } else if !self_closing {
                    *depth += 1;
                }
            }
            return;
        }
        if is_close {
            self.handle_close_tag(&tag);
        } else {
            self.handle_open_tag(&tag, attrs, self_closing);
        }
    }

    fn handle_open_tag(&mut self, tag: &str, attrs: &str, self_closing: bool) {
        if matches!(
            tag,
            "script" | "style" | "head" | "title" | "noscript" | "template" | "svg"
        ) {
            if !self_closing {
                self.skip_tag = Some((tag.to_string(), 1));
            }
            return;
        }
        if tag == "img" {
            return;
        }
        if tag == "br" {
            let trim_trailing_space = self.in_pre == 0;
            let buf = self.buf_mut();
            if trim_trailing_space {
                while buf.ends_with(' ') {
                    buf.pop();
                }
            }
            buf.push('\n');
            return;
        }
        if tag == "hr" {
            self.ensure_newlines(2);
            return;
        }
        if self.in_pre > 0 {
            if tag == "code" {
                if let Some(lang) = extract_code_lang(attrs) {
                    if let Some(Frame {
                        kind: FrameKind::Pre { lang: slot },
                        ..
                    }) = self
                        .frames
                        .iter_mut()
                        .rev()
                        .find(|f| matches!(f.kind, FrameKind::Pre { .. }))
                    {
                        if slot.is_none() {
                            *slot = Some(lang);
                        }
                    }
                }
            } else if matches!(tag, "div" | "p")
                && !self.buf_mut().is_empty()
                && !self.buf_mut().ends_with('\n')
            {
                self.buf_mut().push('\n');
            }
            return;
        }

        match tag {
            "pre" if !self_closing => {
                self.ensure_newlines(2);
                self.in_pre += 1;
                self.push_frame(tag, FrameKind::Pre { lang: extract_code_lang(attrs) });
            }
            "code" if !self_closing => {
                self.in_code += 1;
                self.push_frame(tag, FrameKind::InlineCode);
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" if !self_closing => {
                self.ensure_newlines(2);
                let lvl = match tag {
                    "h1" => 1,
                    "h2" => 2,
                    _ => 3,
                };
                self.in_heading += 1;
                self.push_frame(tag, FrameKind::Heading(lvl));
            }
            "blockquote" if !self_closing => {
                self.ensure_newlines(2);
                self.push_frame(tag, FrameKind::Quote);
            }
            "ul" if !self_closing => {
                self.ensure_newlines(1);
                self.lists.push(ListKind::Unordered);
            }
            "ol" if !self_closing => {
                self.ensure_newlines(1);
                let start = extract_attr(attrs, "start")
                    .and_then(|s| s.trim().parse::<u32>().ok())
                    .filter(|&n| n > 0)
                    .unwrap_or(1);
                self.lists.push(ListKind::Ordered(start));
            }
            "li" if !self_closing => {
                self.ensure_newlines(1);
                self.has_rich_signal = true;
                let marker = match self.lists.last_mut() {
                    Some(ListKind::Ordered(n)) => {
                        let cur = *n;
                        *n = n.saturating_add(1);
                        format!("{cur}. ")
                    }
                    _ => "- ".to_string(),
                };
                self.buf_mut().push_str(&marker);
            }
            "p" | "section" | "article" | "header" | "footer" => self.ensure_newlines(2),
            "div" | "tr" => self.ensure_newlines(1),
            "td" | "th" => {
                let buf = self.buf_mut();
                if !buf.is_empty() && !buf.ends_with('\n') && !buf.ends_with(' ') {
                    buf.push(' ');
                }
            }
            "strong" | "b" if !self_closing && self.in_heading == 0 => {
                self.push_frame(
                    tag,
                    FrameKind::Styled {
                        bold: true,
                        italic: false,
                        strike: false,
                    },
                );
            }
            "em" | "i" if !self_closing => self.push_frame(
                tag,
                FrameKind::Styled {
                    bold: false,
                    italic: true,
                    strike: false,
                },
            ),
            "del" | "s" | "strike" if !self_closing => self.push_frame(
                tag,
                FrameKind::Styled {
                    bold: false,
                    italic: false,
                    strike: true,
                },
            ),
            "a" if !self_closing => {
                let href = extract_attr(attrs, "href").and_then(|h| sanitize_href(&h));
                self.push_frame(tag, FrameKind::Link(href));
            }
            "span" if !self_closing => {
                if let Some(style) = extract_attr(attrs, "style") {
                    if let Some((bold, italic, strike)) =
                        detect_inline_style(&style, self.in_heading > 0)
                    {
                        self.push_frame(tag, FrameKind::Styled { bold, italic, strike });
                    }
                }
            }
            _ => {}
        }
    }

    fn handle_close_tag(&mut self, tag: &str) {
        if self.in_pre > 0 {
            if tag == "pre" {
                self.in_pre -= 1;
                self.pop_frame_for("pre");
            }
            return;
        }
        match tag {
            "ul" | "ol" => {
                self.lists.pop();
                self.ensure_newlines(2);
            }
            "li" | "div" | "tr" => self.ensure_newlines(1),
            "p" | "section" | "article" | "header" | "footer" => self.ensure_newlines(2),
            "code" => {
                self.in_code = self.in_code.saturating_sub(1);
                self.pop_frame_for("code");
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.in_heading = self.in_heading.saturating_sub(1);
                self.pop_frame_for(tag);
            }
            "blockquote" | "strong" | "b" | "em" | "i" | "del" | "s" | "strike" | "a" | "span" => {
                self.pop_frame_for(tag);
            }
            _ => {}
        }
    }

    fn push_frame(&mut self, tag: &str, kind: FrameKind) {
        if self.frames.len() < MAX_FRAME_DEPTH {
            self.frames.push(Frame {
                tag: tag.to_string(),
                kind,
                buf: String::new(),
            });
        }
    }

    fn pop_frame_for(&mut self, tag: &str) {
        let Some(pos) = self.frames.iter().rposition(|f| f.tag == tag) else {
            return;
        };
        while self.frames.len() > pos {
            if let Some(frame) = self.frames.pop() {
                self.emit_frame(frame);
            }
        }
    }

    fn emit_frame(&mut self, frame: Frame) {
        match frame.kind {
            FrameKind::Styled {
                bold,
                italic,
                strike,
            } => {
                if format_styled(self.buf_mut(), &frame.buf, bold, italic, strike) {
                    self.has_rich_signal = true;
                }
            }
            FrameKind::InlineCode => {
                if format_inline_code(self.buf_mut(), &frame.buf) {
                    self.has_rich_signal = true;
                }
            }
            FrameKind::Link(href) => {
                if format_link(self.buf_mut(), &frame.buf, href) {
                    self.has_rich_signal = true;
                }
            }
            FrameKind::Heading(lvl) => {
                if !frame.buf.trim().is_empty() {
                    self.ensure_newlines(2);
                    if format_heading(self.buf_mut(), lvl, &frame.buf) {
                        self.has_rich_signal = true;
                    }
                }
            }
            FrameKind::Quote => {
                if !frame.buf.trim().is_empty() {
                    self.ensure_newlines(2);
                    if format_quote(self.buf_mut(), &frame.buf) {
                        self.has_rich_signal = true;
                    }
                }
            }
            FrameKind::Pre { lang } => {
                if !frame.buf.trim_matches('\n').is_empty() {
                    self.ensure_newlines(2);
                    if format_pre(self.buf_mut(), &frame.buf, lang.as_deref()) {
                        self.has_rich_signal = true;
                    }
                }
            }
        }
    }

    fn finish(&mut self) -> String {
        while let Some(frame) = self.frames.pop() {
            self.emit_frame(frame);
        }
        std::mem::take(&mut self.out)
    }
}
