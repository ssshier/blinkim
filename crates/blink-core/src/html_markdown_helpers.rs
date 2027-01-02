//! Low-level HTML attribute, entity, language, and heuristic helpers for `html_markdown`.

pub(super) fn extract_cf_html_fragment(html: &str) -> &str {
    let lower = html.to_ascii_lowercase();
    let start_marker = "<!--startfragment-->";
    let end_marker = "<!--endfragment-->";
    if let Some(s) = lower.find(start_marker) {
        let content_start = s + start_marker.len();
        if let Some(rel_e) = lower[content_start..].find(end_marker) {
            return &html[content_start..content_start + rel_e];
        }
    }
    html
}

pub(super) fn looks_like_markdown_source(plain: &str) -> bool {
    if plain.lines().any(|line| {
        let t = line.trim_start();
        t.starts_with("```") || t.starts_with("~~~")
    }) {
        return true;
    }
    if plain.contains("](http://")
        || plain.contains("](https://")
        || plain.contains("](mailto:")
    {
        return true;
    }
    for delim in ["**", "~~"] {
        if let Some(first) = plain.find(delim) {
            let rest = &plain[first + delim.len()..];
            if let Some(second) = rest.find(delim) {
                if second > 0 {
                    return true;
                }
            }
        }
    }
    false
}

pub(super) fn looks_like_ide_code_html(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    let has_mono_font = lower.contains("font-family:")
        && [
            "menlo",
            "monaco",
            "consolas",
            "courier",
            "sf mono",
            "fira code",
            "jetbrains mono",
            "source code pro",
            "cascadia",
            "monospace",
        ]
        .iter()
        .any(|f| lower.contains(f));
    if !has_mono_font {
        return false;
    }
    let has_doc_tags = [
        "<h1", "<h2", "<h3", "<h4", "<h5", "<h6", "<ul", "<ol", "<li", "<blockquote", "<a ",
        "<pre", "<p>", "<p ", "<table",
    ]
    .iter()
    .any(|t| lower.contains(t));
    !has_doc_tags
}

pub(super) fn find_tag_end(html: &str, start: usize) -> Option<usize> {
    let bytes = html.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

pub(super) fn extract_attr(attrs: &str, name: &str) -> Option<String> {
    let bytes = attrs.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let key = &attrs[key_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let val = if bytes[i] == b'"' || bytes[i] == b'\'' {
            let q = bytes[i];
            i += 1;
            let vs = i;
            while i < bytes.len() && bytes[i] != q {
                i += 1;
            }
            let slice = &attrs[vs..i];
            if i < bytes.len() {
                i += 1;
            }
            slice
        } else {
            let vs = i;
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            &attrs[vs..i]
        };
        if key.eq_ignore_ascii_case(name) {
            return Some(decode_entities(val));
        }
    }
    None
}

pub(super) fn extract_code_lang(attrs: &str) -> Option<String> {
    for attr_name in ["data-language", "data-lang", "class"] {
        if let Some(val) = extract_attr(attrs, attr_name) {
            for token in val.split_whitespace() {
                let raw = token
                    .strip_prefix("language-")
                    .or_else(|| token.strip_prefix("lang-"))
                    .or_else(|| (attr_name != "class").then_some(token));
                if let Some(lang) = raw {
                    let clean: String = lang
                        .chars()
                        .take(24)
                        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '#' | '-' | '_'))
                        .collect();
                    if !clean.is_empty() {
                        return Some(clean);
                    }
                }
            }
        }
    }
    None
}

pub(super) fn detect_inline_style(style: &str, in_heading: bool) -> Option<(bool, bool, bool)> {
    let (mut bold, mut italic, mut strike) = (false, false, false);
    for decl in style.split(';') {
        let Some((raw_prop, raw_val)) = decl.split_once(':') else {
            continue;
        };
        let prop = raw_prop.trim().to_ascii_lowercase();
        let val = raw_val.trim().to_ascii_lowercase();
        match prop.as_str() {
            "font-weight"
                if !in_heading
                    && val.split_whitespace().any(|tok| {
                        matches!(tok, "bold" | "bolder" | "600" | "700" | "800" | "900")
                    }) =>
            {
                bold = true;
            }
            "font-style"
                if val
                    .split_whitespace()
                    .any(|tok| matches!(tok, "italic" | "oblique")) =>
            {
                italic = true;
            }
            "text-decoration" | "text-decoration-line"
                if val.split_whitespace().any(|tok| tok == "line-through") =>
            {
                strike = true;
            }
            _ => {}
        }
    }
    (bold || italic || strike).then_some((bold, italic, strike))
}

pub(super) fn sanitize_href(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let allowed = lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("mailto:");
    if !allowed
        || trimmed
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == ')')
    {
        return None;
    }
    Some(trimmed.to_string())
}

pub(super) fn collapse_inline_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_ws = false;
    for ch in s.chars() {
        let is_ws = ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' || ch == '\u{00A0}';
        if is_ws {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    out
}

pub(super) fn decode_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(semi_rel) = input[i + 1..].find(';') {
                if semi_rel <= 10 {
                    let entity = &input[i + 1..i + 1 + semi_rel];
                    if let Some(ch) = decode_one_entity(entity) {
                        out.push(ch);
                        i = i + 1 + semi_rel + 1;
                        continue;
                    }
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn decode_one_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" | "#39" => Some('\''),
        "nbsp" => Some(' '),
        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
            u32::from_str_radix(&entity[2..], 16).ok().and_then(char::from_u32)
        }
        _ if entity.starts_with('#') => entity[1..].parse::<u32>().ok().and_then(char::from_u32),
        _ => None,
    }
}

pub(super) fn normalize_markdown(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut blank_run = 0usize;
    for raw_line in input.replace("\r\n", "\n").lines() {
        let line = raw_line.trim_end();
        if line.is_empty() {
            blank_run += 1;
            if !out.is_empty() && blank_run == 1 {
                out.push('\n');
            }
        } else {
            if !out.is_empty() {
                out.push('\n');
            }
            blank_run = 0;
            out.push_str(line);
        }
    }
    out.trim().to_string()
}

pub(super) fn format_inline_code(buf: &mut String, raw: &str) -> bool {
    let text = raw.trim_matches('\n');
    if text.is_empty() {
        return false;
    }
    let ticks = if text.contains('`') { "``" } else { "`" };
    let pad = if text.starts_with('`') || text.ends_with('`') {
        " "
    } else {
        ""
    };
    buf.push_str(ticks);
    buf.push_str(pad);
    buf.push_str(text);
    buf.push_str(pad);
    buf.push_str(ticks);
    true
}

pub(super) fn format_link(buf: &mut String, raw_label: &str, href: Option<String>) -> bool {
    let label = raw_label.trim();
    if label.is_empty() {
        return false;
    }
    if let Some(url) = href {
        if label == url {
            buf.push_str(&url);
        } else {
            let escaped = label.replace(']', "\\]");
            buf.push('[');
            buf.push_str(&escaped);
            buf.push_str("](");
            buf.push_str(&url);
            buf.push(')');
        }
        true
    } else {
        buf.push_str(label);
        false
    }
}

pub(super) fn format_quote(buf: &mut String, raw_body: &str) -> bool {
    let body = raw_body.trim();
    if body.is_empty() {
        return false;
    }
    for (idx, line) in body.lines().enumerate() {
        if idx > 0 {
            buf.push('\n');
        }
        let t = line.trim();
        if t.is_empty() {
            buf.push('>');
        } else {
            buf.push_str("> ");
            buf.push_str(t);
        }
    }
    buf.push_str("\n\n");
    true
}

pub(super) fn format_pre(buf: &mut String, raw_code: &str, lang: Option<&str>) -> bool {
    let code = raw_code.trim_matches('\n');
    if code.is_empty() {
        return false;
    }
    let mut fence = "```".to_string();
    while code.contains(&fence) {
        fence.push('`');
    }
    buf.push_str(&fence);
    if let Some(l) = lang {
        buf.push_str(l);
    }
    buf.push('\n');
    buf.push_str(code);
    buf.push('\n');
    buf.push_str(&fence);
    buf.push_str("\n\n");
    true
}

pub(super) fn format_heading(buf: &mut String, level: u8, raw: &str) -> bool {
    let title = raw.trim().replace('\n', " ");
    if title.is_empty() {
        return false;
    }
    for _ in 0..level {
        buf.push('#');
    }
    buf.push(' ');
    buf.push_str(&title);
    buf.push_str("\n\n");
    true
}

pub(super) fn format_styled(
    buf: &mut String,
    raw: &str,
    bold: bool,
    italic: bool,
    strike: bool,
) -> bool {
    let lead_ws = raw.chars().take_while(|c| c.is_whitespace()).count();
    let trail_ws = raw.chars().rev().take_while(|c| c.is_whitespace()).count();
    let inner = raw.trim();
    if inner.is_empty() {
        if !raw.is_empty() {
            buf.push(' ');
        }
        return false;
    }
    let mut open = String::new();
    let mut close = String::new();
    if strike {
        open.push_str("~~");
        close.insert_str(0, "~~");
    }
    if bold {
        open.push_str("**");
        close.insert_str(0, "**");
    }
    if italic {
        open.push('*');
        close.insert(0, '*');
    }
    if lead_ws > 0 && !buf.is_empty() && !buf.ends_with(' ') && !buf.ends_with('\n') {
        buf.push(' ');
    }
    buf.push_str(&open);
    buf.push_str(inner);
    buf.push_str(&close);
    if trail_ws > 0 {
        buf.push(' ');
    }
    true
}
