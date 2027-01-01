//! Unified basic Markdown parser for BlinkIM chat messages (Desktop, Android, iOS).
//!
//! Produces a flat, FFI-friendly AST (`Vec<MdBlock>`) with linear-time parsing,
//! IM-friendly single-newline preservation, CJK adjacency support, and strict URL filtering.

use std::borrow::Cow;

#[path = "markdown_inline.rs"]
mod inline;

use inline::parse_inline;

pub const MAX_MARKDOWN_PARSE_BYTES: usize = 64 * 1024;
pub const MAX_MARKDOWN_BLOCKS: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MdSpan {
    Text(String),
    Styled {
        text: String,
        bold: bool,
        italic: bool,
        strike: bool,
    },
    Code(String),
    Link {
        label: String,
        url: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MdBlock {
    Paragraph(Vec<MdSpan>),
    Heading {
        level: u8,
        spans: Vec<MdSpan>,
    },
    Quote(Vec<MdSpan>),
    ListItem {
        ordered: bool,
        index: u32,
        spans: Vec<MdSpan>,
    },
    CodeBlock {
        lang: Option<String>,
        code: String,
    },
}

pub fn parse_markdown(input: &str) -> Vec<MdBlock> {
    if input.is_empty() {
        return Vec::new();
    }
    let normalized: Cow<'_, str> = if input.contains('\r') {
        Cow::Owned(input.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(input)
    };
    let text = normalized.as_ref();
    if text.len() > MAX_MARKDOWN_PARSE_BYTES || !has_markdown_trigger(text) {
        return vec![MdBlock::Paragraph(vec![MdSpan::Text(text.to_string())])];
    }

    let lines: Vec<&str> = text.split('\n').collect();
    let mut blocks = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        if lines[i].trim().is_empty() {
            i += 1;
            continue;
        }
        if blocks.len() + 1 >= MAX_MARKDOWN_BLOCKS {
            let rest = lines[i..].join("\n");
            if !rest.trim().is_empty() {
                blocks.push(MdBlock::Paragraph(vec![MdSpan::Text(rest)]));
            }
            break;
        }

        if let Some((fence_ch, fence_len, lang)) = parse_fence_open(lines[i]) {
            i += 1;
            let mut code_lines = Vec::new();
            while i < lines.len() {
                if is_fence_close(lines[i], fence_ch, fence_len) {
                    i += 1;
                    break;
                }
                code_lines.push(lines[i]);
                i += 1;
            }
            blocks.push(MdBlock::CodeBlock {
                lang,
                code: code_lines.join("\n"),
            });
            continue;
        }

        if let Some((level, content)) = parse_heading(lines[i]) {
            blocks.push(MdBlock::Heading {
                level,
                spans: parse_inline(content),
            });
            i += 1;
            continue;
        }

        if strip_quote_prefix(lines[i]).is_some() {
            let mut q_lines = Vec::new();
            while i < lines.len() {
                let Some(q) = strip_quote_prefix(lines[i]) else {
                    break;
                };
                q_lines.push(q);
                i += 1;
            }
            blocks.push(MdBlock::Quote(parse_inline(&q_lines.join("\n"))));
            continue;
        }

        if let Some(content) = parse_unordered_list(lines[i]) {
            blocks.push(MdBlock::ListItem {
                ordered: false,
                index: 0,
                spans: parse_inline(content),
            });
            i += 1;
            continue;
        }

        if let Some((index, content)) = parse_ordered_list(lines[i]) {
            blocks.push(MdBlock::ListItem {
                ordered: true,
                index,
                spans: parse_inline(content),
            });
            i += 1;
            continue;
        }

        let mut p_lines = vec![lines[i]];
        i += 1;
        while i < lines.len() && !lines[i].trim().is_empty() && !starts_special_block(lines[i]) {
            p_lines.push(lines[i]);
            i += 1;
        }
        blocks.push(MdBlock::Paragraph(parse_inline(&p_lines.join("\n"))));
    }

    blocks
}

pub fn is_plain_markdown(blocks: &[MdBlock]) -> bool {
    match blocks {
        [] => true,
        [MdBlock::Paragraph(spans)] => spans.iter().all(|s| matches!(s, MdSpan::Text(_))),
        _ => false,
    }
}

fn has_markdown_trigger(s: &str) -> bool {
    if s.contains("\n\n") {
        return true;
    }
    s.bytes().any(|b| {
        matches!(
            b,
            b'*' | b'_' | b'~' | b'`' | b'[' | b'\\' | b'#' | b'>' | b'-' | b'+' | b'.' | b':'
        )
    })
}

fn starts_special_block(line: &str) -> bool {
    parse_fence_open(line).is_some()
        || parse_heading(line).is_some()
        || strip_quote_prefix(line).is_some()
        || parse_unordered_list(line).is_some()
        || parse_ordered_list(line).is_some()
}

fn strip_up_to_3_spaces(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut n = 0;
    while n < 3 && n < bytes.len() && bytes[n] == b' ' {
        n += 1;
    }
    &line[n..]
}

fn parse_fence_open(line: &str) -> Option<(u8, usize, Option<String>)> {
    let s = strip_up_to_3_spaces(line);
    let first = *s.as_bytes().first()?;
    if first != b'`' && first != b'~' {
        return None;
    }
    let len = s.bytes().take_while(|&b| b == first).count();
    if len < 3 {
        return None;
    }
    let rest = s[len..].trim();
    if first == b'`' && rest.contains('`') {
        return None;
    }
    let lang = rest
        .split_whitespace()
        .next()
        .map(|tok| {
            tok.chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '#' | '.'))
                .take(24)
                .collect::<String>()
        })
        .filter(|l| !l.is_empty());
    Some((first, len, lang))
}

fn is_fence_close(line: &str, fence_ch: u8, min_len: usize) -> bool {
    let s = strip_up_to_3_spaces(line);
    let len = s.bytes().take_while(|&b| b == fence_ch).count();
    len >= min_len && s[len..].trim().is_empty()
}

fn parse_heading(line: &str) -> Option<(u8, &str)> {
    let s = strip_up_to_3_spaces(line);
    let hashes = s.bytes().take_while(|&b| b == b'#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = s.get(hashes..)?.strip_prefix(' ')?;
    let content = rest.trim();
    if content.is_empty() {
        return None;
    }
    Some((hashes.min(3) as u8, content))
}

fn strip_quote_prefix(line: &str) -> Option<&str> {
    let s = strip_up_to_3_spaces(line);
    let after = s.strip_prefix('>')?;
    Some(after.strip_prefix(' ').unwrap_or(after))
}

fn parse_unordered_list(line: &str) -> Option<&str> {
    let s = strip_up_to_3_spaces(line);
    let first = *s.as_bytes().first()?;
    if matches!(first, b'-' | b'*' | b'+') {
        let rest = s.get(1..)?.strip_prefix(' ')?;
        if !rest.trim().is_empty() {
            return Some(rest);
        }
    }
    None
}

fn parse_ordered_list(line: &str) -> Option<(u32, &str)> {
    let s = strip_up_to_3_spaces(line);
    let digits = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 || digits > 9 {
        return None;
    }
    let rest = s.get(digits..)?.strip_prefix(". ")?;
    if rest.trim().is_empty() {
        return None;
    }
    let idx: u32 = s[..digits].parse().ok()?;
    Some((idx, rest))
}

#[cfg(test)]
#[path = "markdown_tests.rs"]
mod tests;
