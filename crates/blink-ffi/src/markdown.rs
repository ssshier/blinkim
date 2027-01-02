//! UniFFI bindings for BlinkIM's unified Markdown parser (`blink_core::markdown`).

use blink_core::{html_to_markdown, parse_markdown, MdBlock, MdSpan};

#[derive(uniffi::Enum, Clone, Debug, PartialEq, Eq)]
pub enum FfiMdSpan {
    Text {
        text: String,
    },
    Styled {
        text: String,
        bold: bool,
        italic: bool,
        strike: bool,
    },
    Code {
        code: String,
    },
    Link {
        label: String,
        url: String,
    },
}

#[derive(uniffi::Enum, Clone, Debug, PartialEq, Eq)]
pub enum FfiMdBlock {
    Paragraph {
        spans: Vec<FfiMdSpan>,
    },
    Heading {
        level: u8,
        spans: Vec<FfiMdSpan>,
    },
    Quote {
        spans: Vec<FfiMdSpan>,
    },
    ListItem {
        ordered: bool,
        index: u32,
        spans: Vec<FfiMdSpan>,
    },
    CodeBlock {
        lang: Option<String>,
        code: String,
    },
}

fn map_span(span: MdSpan) -> FfiMdSpan {
    match span {
        MdSpan::Text(text) => FfiMdSpan::Text { text },
        MdSpan::Styled {
            text,
            bold,
            italic,
            strike,
        } => FfiMdSpan::Styled {
            text,
            bold,
            italic,
            strike,
        },
        MdSpan::Code(code) => FfiMdSpan::Code { code },
        MdSpan::Link { label, url } => FfiMdSpan::Link { label, url },
    }
}

fn map_spans(spans: Vec<MdSpan>) -> Vec<FfiMdSpan> {
    spans.into_iter().map(map_span).collect()
}

fn map_block(block: MdBlock) -> FfiMdBlock {
    match block {
        MdBlock::Paragraph(spans) => FfiMdBlock::Paragraph {
            spans: map_spans(spans),
        },
        MdBlock::Heading { level, spans } => FfiMdBlock::Heading {
            level,
            spans: map_spans(spans),
        },
        MdBlock::Quote(spans) => FfiMdBlock::Quote {
            spans: map_spans(spans),
        },
        MdBlock::ListItem {
            ordered,
            index,
            spans,
        } => FfiMdBlock::ListItem {
            ordered,
            index,
            spans: map_spans(spans),
        },
        MdBlock::CodeBlock { lang, code } => FfiMdBlock::CodeBlock { lang, code },
    }
}

/// Parse chat message text into unified cross-platform Markdown blocks.
#[uniffi::export]
pub fn ffi_parse_markdown(text: String) -> Vec<FfiMdBlock> {
    parse_markdown(&text).into_iter().map(map_block).collect()
}

/// Convert rich clipboard HTML into BlinkIM's basic Markdown subset, falling back to `plain_fallback`.
#[uniffi::export]
pub fn ffi_html_to_markdown(html: String, plain_fallback: String) -> String {
    html_to_markdown(&html, &plain_fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t7_ffi_markdown_roundtrip_covers_all_variants() {
        let input = concat!(
            "# Title\n",
            "Hello **bold** *it* ~~del~~ `code` [site](https://blinkim.local)\n",
            "> quote\n",
            "- bullet\n",
            "2. num\n",
            "```rust\nlet x = 1;\n```"
        );
        let blocks = ffi_parse_markdown(input.to_string());
        assert_eq!(
            blocks,
            vec![
                FfiMdBlock::Heading {
                    level: 1,
                    spans: vec![FfiMdSpan::Text {
                        text: "Title".into()
                    }],
                },
                FfiMdBlock::Paragraph {
                    spans: vec![
                        FfiMdSpan::Text {
                            text: "Hello ".into()
                        },
                        FfiMdSpan::Styled {
                            text: "bold".into(),
                            bold: true,
                            italic: false,
                            strike: false,
                        },
                        FfiMdSpan::Text { text: " ".into() },
                        FfiMdSpan::Styled {
                            text: "it".into(),
                            bold: false,
                            italic: true,
                            strike: false,
                        },
                        FfiMdSpan::Text { text: " ".into() },
                        FfiMdSpan::Styled {
                            text: "del".into(),
                            bold: false,
                            italic: false,
                            strike: true,
                        },
                        FfiMdSpan::Text { text: " ".into() },
                        FfiMdSpan::Code {
                            code: "code".into()
                        },
                        FfiMdSpan::Text { text: " ".into() },
                        FfiMdSpan::Link {
                            label: "site".into(),
                            url: "https://blinkim.local".into(),
                        },
                    ],
                },
                FfiMdBlock::Quote {
                    spans: vec![FfiMdSpan::Text {
                        text: "quote".into()
                    }],
                },
                FfiMdBlock::ListItem {
                    ordered: false,
                    index: 0,
                    spans: vec![FfiMdSpan::Text {
                        text: "bullet".into()
                    }],
                },
                FfiMdBlock::ListItem {
                    ordered: true,
                    index: 2,
                    spans: vec![FfiMdSpan::Text { text: "num".into() }],
                },
                FfiMdBlock::CodeBlock {
                    lang: Some("rust".into()),
                    code: "let x = 1;".into(),
                },
            ]
        );
    }

    #[test]
    fn t8_ffi_html_to_markdown_converts_and_guards() {
        let md = ffi_html_to_markdown(
            "<h2>Title</h2><p>See <strong>bold</strong> and <a href=\"https://blinkim.local\">docs</a></p>".into(),
            "Title\nSee bold and docs".into(),
        );
        assert_eq!(md, "## Title\n\nSee **bold** and [docs](https://blinkim.local)");
        let plain = ffi_html_to_markdown("<div>plain</div>".into(), "plain".into());
        assert_eq!(plain, "plain");
    }
}
