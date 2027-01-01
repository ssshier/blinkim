//! Inline Markdown parser (escapes, inline code, links, autolinks, emphasis, strikethrough).

use super::MdSpan;

const MAX_INLINE_DEPTH: usize = 4;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct StyleFlags {
    bold: bool,
    italic: bool,
    strike: bool,
}

impl StyleFlags {
    fn is_plain(self) -> bool {
        !self.bold && !self.italic && !self.strike
    }
}

pub(super) fn parse_inline(text: &str) -> Vec<MdSpan> {
    let mut out = Vec::new();
    parse_inline_into(text, StyleFlags::default(), 0, &mut out);
    out
}

fn push_styled(out: &mut Vec<MdSpan>, text: &str, flags: StyleFlags) {
    if text.is_empty() {
        return;
    }
    if flags.is_plain() {
        if let Some(MdSpan::Text(prev)) = out.last_mut() {
            prev.push_str(text);
        } else {
            out.push(MdSpan::Text(text.to_string()));
        }
    } else if let Some(MdSpan::Styled {
        text: prev,
        bold,
        italic,
        strike,
    }) = out.last_mut()
    {
        if *bold == flags.bold && *italic == flags.italic && *strike == flags.strike {
            prev.push_str(text);
            return;
        }
        out.push(MdSpan::Styled {
            text: text.to_string(),
            bold: flags.bold,
            italic: flags.italic,
            strike: flags.strike,
        });
    } else {
        out.push(MdSpan::Styled {
            text: text.to_string(),
            bold: flags.bold,
            italic: flags.italic,
            strike: flags.strike,
        });
    }
}

fn is_escapable_punct(b: u8) -> bool {
    matches!(
        b,
        b'*' | b'_' | b'~' | b'`' | b'[' | b']' | b'(' | b')' | b'\\' | b'!' | b'#' | b'>'
            | b'-' | b'+'
    )
}

#[derive(Default)]
struct NoCloseCache {
    delims: [bool; 5],
    backticks: u64,
}

impl NoCloseCache {
    fn delim_slot(b: u8, run: usize) -> Option<usize> {
        match (b, run) {
            (b'*', 1) => Some(0),
            (b'*', 2) => Some(1),
            (b'*', 3) => Some(2),
            (b'_', 1) => Some(3),
            (b'~', 2) => Some(4),
            _ => None,
        }
    }

    fn delim_dead(&self, b: u8, run: usize) -> bool {
        Self::delim_slot(b, run).is_some_and(|s| self.delims[s])
    }

    fn mark_delim_dead(&mut self, b: u8, run: usize) {
        if let Some(s) = Self::delim_slot(b, run) {
            self.delims[s] = true;
        }
    }

    fn backticks_dead(&self, ticks: usize) -> bool {
        ticks <= 64 && (self.backticks & (1u64 << (ticks - 1))) != 0
    }

    fn mark_backticks_dead(&mut self, ticks: usize) {
        if ticks <= 64 {
            self.backticks |= 1u64 << (ticks - 1);
        }
    }
}

fn starts_with_ignore_ascii_case(s: &str, prefix: &[u8]) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= prefix.len() && bytes[..prefix.len()].eq_ignore_ascii_case(prefix)
}

fn parse_inline_into(text: &str, flags: StyleFlags, depth: usize, out: &mut Vec<MdSpan>) {
    let bytes = text.as_bytes();
    let mut cache = NoCloseCache::default();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];

        if b == b'\\' && i + 1 < bytes.len() && is_escapable_punct(bytes[i + 1]) {
            push_styled(out, &text[i + 1..i + 2], flags);
            i += 2;
            continue;
        }

        if b == b'!' && bytes.get(i + 1) == Some(&b'[') {
            if let Some(end) = match_bracket_paren_end(text, i + 1) {
                push_styled(out, &text[i..end], flags);
                i = end;
                continue;
            }
        }

        if b == b'`' {
            let ticks = bytes[i..].iter().take_while(|&&c| c == b'`').count();
            if !cache.backticks_dead(ticks) {
                if let Some((content_end, next_i)) = find_closing_backticks(bytes, i + ticks, ticks) {
                    let raw = &text[i + ticks..content_end];
                    let code = if raw.len() >= 2
                        && raw.starts_with(' ')
                        && raw.ends_with(' ')
                        && raw.bytes().any(|c| c != b' ')
                    {
                        &raw[1..raw.len() - 1]
                    } else {
                        raw
                    };
                    if !code.is_empty() {
                        out.push(MdSpan::Code(code.to_string()));
                        i = next_i;
                        continue;
                    }
                } else {
                    cache.mark_backticks_dead(ticks);
                }
            }
            push_styled(out, &text[i..i + ticks], flags);
            i += ticks;
            continue;
        }

        if b == b'[' {
            if let Some((label, url, next_i)) = parse_md_link(text, i) {
                if !label.is_empty() && is_safe_url(url) {
                    out.push(MdSpan::Link {
                        label: label.to_string(),
                        url: url.to_string(),
                    });
                    i = next_i;
                    continue;
                }
                push_styled(out, &text[i..next_i], flags);
                i = next_i;
                continue;
            }
            push_styled(out, "[", flags);
            i += 1;
            continue;
        }

        if matches!(b, b'h' | b'H' | b'm' | b'M')
            && !text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric())
        {
            if let Some((url, next_i)) = parse_autolink(text, i) {
                out.push(MdSpan::Link {
                    label: url.to_string(),
                    url: url.to_string(),
                });
                i = next_i;
                continue;
            }
        }

        if matches!(b, b'*' | b'_' | b'~') {
            let run = bytes[i..].iter().take_while(|&&c| c == b).count();
            let valid_len = match b {
                b'*' => (1..=3).contains(&run),
                b'_' => run == 1,
                b'~' => run == 2,
                _ => false,
            };
            if valid_len && depth < MAX_INLINE_DEPTH && !cache.delim_dead(b, run) {
                let prev_alnum = text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric());
                let next_ws = text[i + run..]
                    .chars()
                    .next()
                    .is_none_or(|c| c.is_whitespace());
                if !next_ws && (b != b'_' || !prev_alnum) {
                    if let Some((inner_end, next_i)) = find_closing_delim(text, i + run, b, run) {
                        let inner = &text[i + run..inner_end];
                        if !inner.is_empty() {
                            let mut next_flags = flags;
                            match (b, run) {
                                (b'*', 1) | (b'_', 1) => next_flags.italic = true,
                                (b'*', 2) => next_flags.bold = true,
                                (b'*', 3) => {
                                    next_flags.bold = true;
                                    next_flags.italic = true;
                                }
                                (b'~', 2) => next_flags.strike = true,
                                _ => {}
                            }
                            parse_inline_into(inner, next_flags, depth + 1, out);
                            i = next_i;
                            continue;
                        }
                    } else {
                        cache.mark_delim_dead(b, run);
                    }
                }
            }
            push_styled(out, &text[i..i + run], flags);
            i += run;
            continue;
        }

        let start = i;
        let ch = text[i..].chars().next().unwrap();
        i += ch.len_utf8();
        while i < bytes.len() {
            let nb = bytes[i];
            if matches!(
                nb,
                b'\\' | b'!' | b'`' | b'[' | b'*' | b'_' | b'~' | b'h' | b'H' | b'm' | b'M'
            ) {
                break;
            }
            let c = text[i..].chars().next().unwrap();
            i += c.len_utf8();
        }
        push_styled(out, &text[start..i], flags);
    }
}

fn find_closing_backticks(bytes: &[u8], start: usize, ticks: usize) -> Option<(usize, usize)> {
    let mut j = start;
    while j < bytes.len() {
        if bytes[j] == b'`' {
            let run = bytes[j..].iter().take_while(|&&c| c == b'`').count();
            if run == ticks {
                return Some((j, j + run));
            }
            j += run;
        } else {
            j += 1;
        }
    }
    None
}

fn match_bracket_paren_end(text: &str, open_bracket: usize) -> Option<usize> {
    parse_md_link(text, open_bracket).map(|(_, _, end)| end)
}

fn parse_md_link(text: &str, open_bracket: usize) -> Option<(&str, &str, usize)> {
    let bytes = text.as_bytes();
    let mut j = open_bracket + 1;
    let mut close_bracket = None;
    while j < bytes.len() {
        match bytes[j] {
            b'\\' if j + 1 < bytes.len() => j += 2,
            b'[' | b'\n' => return None,
            b']' => {
                close_bracket = Some(j);
                break;
            }
            _ => j += 1,
        }
    }
    let cb = close_bracket?;
    if bytes.get(cb + 1) != Some(&b'(') {
        return None;
    }
    let url_start = cb + 2;
    let mut k = url_start;
    let mut paren_depth = 0u32;
    while k < bytes.len() {
        match bytes[k] {
            b'\n' | b' ' | b'\t' => return None,
            b'(' => {
                paren_depth += 1;
                k += 1;
            }
            b')' => {
                if paren_depth == 0 {
                    return Some((&text[open_bracket + 1..cb], &text[url_start..k], k + 1));
                }
                paren_depth -= 1;
                k += 1;
            }
            _ => k += 1,
        }
    }
    None
}

pub(super) fn is_safe_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    (starts_with_ignore_ascii_case(trimmed, b"https://") && trimmed.len() > 8)
        || (starts_with_ignore_ascii_case(trimmed, b"http://") && trimmed.len() > 7)
        || (starts_with_ignore_ascii_case(trimmed, b"mailto:") && trimmed.len() > 7)
}

fn parse_autolink(text: &str, start: usize) -> Option<(&str, usize)> {
    let rest = &text[start..];
    if !(starts_with_ignore_ascii_case(rest, b"https://")
        || starts_with_ignore_ascii_case(rest, b"http://")
        || starts_with_ignore_ascii_case(rest, b"mailto:"))
    {
        return None;
    }
    let mut end = start;
    for (rel, ch) in rest.char_indices() {
        if ch.is_whitespace() || matches!(ch, '<' | '>' | '"' | '\'' | '`') || ch > '\u{007E}' {
            break;
        }
        end = start + rel + ch.len_utf8();
    }
    let mut candidate = &text[start..end];
    while let Some(last) = candidate.chars().next_back() {
        let strip = if last == ')' {
            let opens = candidate.bytes().filter(|&b| b == b'(').count();
            let closes = candidate.bytes().filter(|&b| b == b')').count();
            closes > opens
        } else {
            matches!(last, '.' | ',' | ';' | ':' | '!' | '?' | ']' | '}')
        };
        if strip {
            candidate = &candidate[..candidate.len() - last.len_utf8()];
        } else {
            break;
        }
    }
    if is_safe_url(candidate) {
        Some((candidate, start + candidate.len()))
    } else {
        None
    }
}

fn find_closing_delim(text: &str, start: usize, delim: u8, len: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut j = start;
    while j < bytes.len() {
        let b = bytes[j];
        if b == b'\\' && j + 1 < bytes.len() {
            j += 2;
            continue;
        }
        if b == b'`' {
            let ticks = bytes[j..].iter().take_while(|&&c| c == b'`').count();
            if let Some((_, next_j)) = find_closing_backticks(bytes, j + ticks, ticks) {
                j = next_j;
            } else {
                j += ticks;
            }
            continue;
        }
        if b == delim {
            let run = bytes[j..].iter().take_while(|&&c| c == delim).count();
            if run >= len {
                let prev_ws = text[start..j]
                    .chars()
                    .next_back()
                    .is_none_or(|c| c.is_whitespace());
                let after_alnum = text[j + run..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_alphanumeric());
                if !prev_ws && (delim != b'_' || !after_alnum) {
                    let close_start = if delim == b'*' && run == len + 1 {
                        j + 1
                    } else if run == len {
                        j
                    } else {
                        j += run;
                        continue;
                    };
                    return Some((close_start, close_start + len));
                }
            }
            j += run;
            continue;
        }
        j += 1;
    }
    None
}
