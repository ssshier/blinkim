use super::*;

fn text(s: &str) -> MdSpan {
    MdSpan::Text(s.to_string())
}

fn styled(s: &str, bold: bool, italic: bool, strike: bool) -> MdSpan {
    MdSpan::Styled {
        text: s.to_string(),
        bold,
        italic,
        strike,
    }
}

fn code(s: &str) -> MdSpan {
    MdSpan::Code(s.to_string())
}

fn link(label: &str, url: &str) -> MdSpan {
    MdSpan::Link {
        label: label.to_string(),
        url: url.to_string(),
    }
}

fn lan_url(path: &str) -> String {
    format!("https://blinkim.local{path}")
}

#[test]
fn t1_empty_plain_and_newlines() {
    assert!(parse_markdown("").is_empty());
    assert!(is_plain_markdown(&parse_markdown("")));

    let plain = parse_markdown("Hello BlinkIM 局域网消息");
    assert_eq!(plain, vec![MdBlock::Paragraph(vec![text("Hello BlinkIM 局域网消息")])]);
    assert!(is_plain_markdown(&plain));

    // CRLF and CR normalized; single newline stays inside one paragraph (IM behavior)
    let single_nl = parse_markdown("line1\r\nline2\rline3");
    assert_eq!(single_nl, vec![MdBlock::Paragraph(vec![text("line1\nline2\nline3")])]);
    assert!(is_plain_markdown(&single_nl));

    // Blank line splits into separate paragraphs
    let multi = parse_markdown("first\n\nsecond\n\n\nthird");
    assert_eq!(
        multi,
        vec![
            MdBlock::Paragraph(vec![text("first")]),
            MdBlock::Paragraph(vec![text("second")]),
            MdBlock::Paragraph(vec![text("third")]),
        ]
    );
}

#[test]
fn t2_inline_styles_nested_cjk_and_guards() {
    assert_eq!(
        parse_markdown("**bold** *italic* _under_ ***both*** ~~gone~~"),
        vec![MdBlock::Paragraph(vec![
            styled("bold", true, false, false),
            text(" "),
            styled("italic", false, true, false),
            text(" "),
            styled("under", false, true, false),
            text(" "),
            styled("both", true, true, false),
            text(" "),
            styled("gone", false, false, true),
        ])]
    );

    // Nested combinations flattened into Styled flags
    assert_eq!(
        parse_markdown("**bold ~~strike~~ end**"),
        vec![MdBlock::Paragraph(vec![
            styled("bold ", true, false, false),
            styled("strike", true, false, true),
            styled(" end", true, false, false),
        ])]
    );
    assert_eq!(
        parse_markdown("**bold *and italic***"),
        vec![MdBlock::Paragraph(vec![
            styled("bold ", true, false, false),
            styled("and italic", true, true, false),
        ])]
    );

    // CJK adjacency works without spaces
    assert_eq!(
        parse_markdown("你好**世界**！价格*100*元，~~原价~~"),
        vec![MdBlock::Paragraph(vec![
            text("你好"),
            styled("世界", true, false, false),
            text("！价格"),
            styled("100", false, true, false),
            text("元，"),
            styled("原价", false, false, true),
        ])]
    );

    // snake_case identifiers MUST NOT italicize
    let snake = parse_markdown("foo_bar_baz and my_var_name_1");
    assert_eq!(snake, vec![MdBlock::Paragraph(vec![text("foo_bar_baz and my_var_name_1")])]);
    assert!(is_plain_markdown(&snake));

    // Spaces around '*' MUST NOT italicize math expressions
    let math = parse_markdown("2 * 3 * 4 = 24");
    assert_eq!(math, vec![MdBlock::Paragraph(vec![text("2 * 3 * 4 = 24")])]);
    assert!(is_plain_markdown(&math));

    // Unclosed or empty delimiters degrade literally
    assert_eq!(
        parse_markdown("*unclosed **also ~~nope **** ~~~~"),
        vec![MdBlock::Paragraph(vec![text("*unclosed **also ~~nope **** ~~~~")])]
    );
}

#[test]
fn t3_inline_code_and_escapes() {
    // Markdown syntax inside inline code is preserved literally
    assert_eq!(
        parse_markdown("Run `cargo test -- **all**` now"),
        vec![MdBlock::Paragraph(vec![
            text("Run "),
            code("cargo test -- **all**"),
            text(" now"),
        ])]
    );

    // Double backticks allow literal single backticks inside
    assert_eq!(
        parse_markdown("Use ``a `b` c`` here"),
        vec![MdBlock::Paragraph(vec![
            text("Use "),
            code("a `b` c"),
            text(" here"),
        ])]
    );

    // Unclosed backtick degrades literally
    assert_eq!(
        parse_markdown("a `b without end"),
        vec![MdBlock::Paragraph(vec![text("a `b without end")])]
    );

    // Backslash escapes suppress markdown punctuation, non-punctuation stays literal
    let base = lan_url("");
    let escaped_in = format!(r"\*not italic\* \`not code\` \[a]({base}) \\ \n");
    assert_eq!(
        parse_markdown(&escaped_in),
        vec![MdBlock::Paragraph(vec![
            text("*not italic* `not code` [a]("),
            link(&base, &base),
            text(r") \ \n"),
        ])]
    );
    assert_eq!(
        parse_markdown(r"\[label](local-only)"),
        vec![MdBlock::Paragraph(vec![text("[label](local-only)")])]
    );
}

#[test]
fn t4_links_autolinks_security_and_no_external_images() {
    let home = lan_url("");
    let mail = "mailto:hi@blinkim.local";
    assert_eq!(
        parse_markdown(&format!("[BlinkIM]({home}) and [Mail]({mail})")),
        vec![MdBlock::Paragraph(vec![
            link("BlinkIM", &home),
            text(" and "),
            link("Mail", mail),
        ])]
    );

    let upper = "HTTPS://BLINKIM.LOCAL/Docs";
    assert_eq!(
        parse_markdown(&format!("[Up]({upper})")),
        vec![MdBlock::Paragraph(vec![link("Up", upper)])]
    );

    // Autolinks trim trailing punctuation but keep balanced parentheses
    let docs = lan_url("/docs");
    let wiki = lan_url("/wiki/Rust_(lang)");
    assert_eq!(
        parse_markdown(&format!("Visit {docs}. And {wiki}!")),
        vec![MdBlock::Paragraph(vec![
            text("Visit "),
            link(&docs, &docs),
            text(". And "),
            link(&wiki, &wiki),
            text("!"),
        ])]
    );
    assert_eq!(
        parse_markdown(&format!("打开 {home}。")),
        vec![MdBlock::Paragraph(vec![
            text("打开 "),
            link(&home, &home),
            text("。"),
        ])]
    );

    // Dangerous schemes MUST be rejected and degraded to plain text
    let bad_links = [
        "[xss](javascript:alert(1))",
        "[xss](JavaScript:alert(1))",
        "[local](file:///etc/passwd)",
        "[data](data:text/html,hi)",
        "[vb](vbscript:x)",
    ];
    for bad in bad_links {
        let blocks = parse_markdown(bad);
        assert!(
            is_plain_markdown(&blocks),
            "dangerous link must degrade to plain text: {bad} -> {blocks:?}"
        );
    }

    // External images MUST NOT be rendered as images or auto-fetched links
    let img_raw = format!("![tracker]({})", lan_url("/pixel.png"));
    assert_eq!(
        parse_markdown(&img_raw),
        vec![MdBlock::Paragraph(vec![text(&img_raw)])]
    );

    // Empty label or url degrades safely
    assert!(is_plain_markdown(&parse_markdown(&format!("[]({home}) [a]()"))));
}

#[test]
fn t5_block_elements_and_boundaries() {
    let doc = concat!(
        "# Title **One**\n",
        "## Subtitle\n",
        "#### Clamped Level\n",
        "\n",
        "> Quote line 1\n",
        "> Quote **line 2** `ok`\n",
        "\n",
        "- item one\n",
        "* item *two*\n",
        "+ item three\n",
        "1. first\n",
        "2. second\n",
        "\n",
        "```rust\n",
        "fn main() {\n",
        "    println!(\"**raw**\");\n",
        "}\n",
        "```"
    );
    let blocks = parse_markdown(doc);
    assert_eq!(
        blocks,
        vec![
            MdBlock::Heading {
                level: 1,
                spans: vec![text("Title "), styled("One", true, false, false)],
            },
            MdBlock::Heading {
                level: 2,
                spans: vec![text("Subtitle")],
            },
            MdBlock::Heading {
                level: 3,
                spans: vec![text("Clamped Level")],
            },
            MdBlock::Quote(vec![
                text("Quote line 1\nQuote "),
                styled("line 2", true, false, false),
                text(" "),
                code("ok"),
            ]),
            MdBlock::ListItem {
                ordered: false,
                index: 0,
                spans: vec![text("item one")],
            },
            MdBlock::ListItem {
                ordered: false,
                index: 0,
                spans: vec![text("item "), styled("two", false, true, false)],
            },
            MdBlock::ListItem {
                ordered: false,
                index: 0,
                spans: vec![text("item three")],
            },
            MdBlock::ListItem {
                ordered: true,
                index: 1,
                spans: vec![text("first")],
            },
            MdBlock::ListItem {
                ordered: true,
                index: 2,
                spans: vec![text("second")],
            },
            MdBlock::CodeBlock {
                lang: Some("rust".to_string()),
                code: "fn main() {\n    println!(\"**raw**\");\n}".to_string(),
            },
        ]
    );

    // Tilde fence and unclosed fence at EOF
    assert_eq!(
        parse_markdown("~~~sh\necho hi\n~~~"),
        vec![MdBlock::CodeBlock {
            lang: Some("sh".to_string()),
            code: "echo hi".to_string(),
        }]
    );
    assert_eq!(
        parse_markdown("```python\nprint(1)"),
        vec![MdBlock::CodeBlock {
            lang: Some("python".to_string()),
            code: "print(1)".to_string(),
        }]
    );

    // Non-heading / non-list guards
    for raw in ["#hashtag", "#123", "-nospace", "2026.12", "1.nospace"] {
        let b = parse_markdown(raw);
        assert_eq!(b, vec![MdBlock::Paragraph(vec![text(raw)])]);
        assert!(is_plain_markdown(&b));
    }
}

#[test]
fn t6_adversarial_perf_limits_and_unicode_emoji() {
    // Pathological repeated delimiters must remain linear and never panic
    for ch in ['*', '_', '~', '`', '['] {
        let evil: String = std::iter::repeat_n(ch, 10_000).collect();
        let blocks = parse_markdown(&evil);
        assert_eq!(blocks.len(), 1);
    }

    // Input exceeding MAX_MARKDOWN_PARSE_BYTES falls back cleanly to plain paragraph
    let huge = format!("**bold** {}", "a".repeat(MAX_MARKDOWN_PARSE_BYTES + 16));
    let huge_blocks = parse_markdown(&huge);
    assert!(is_plain_markdown(&huge_blocks));
    assert_eq!(huge_blocks.len(), 1);

    // Block count cap prevents pathological thousands-of-blocks layout explosion
    let many_lists: String = (0..(MAX_MARKDOWN_BLOCKS + 50))
        .map(|i| format!("- item {i}\n"))
        .collect();
    let capped = parse_markdown(&many_lists);
    assert!(capped.len() <= MAX_MARKDOWN_BLOCKS);

    // Adversarial unclosed spaced delimiters must stay strictly O(n)
    for pattern in ["**a ", "_a ", "~~a ", "`a ``b "] {
        let evil = pattern.repeat(10_000);
        let started = std::time::Instant::now();
        let blocks = parse_markdown(&evil);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(1),
            "pathological input took too long for pattern {pattern:?}: {:?}",
            started.elapsed()
        );
        assert_eq!(blocks.len(), 1);
    }

    // Multi-byte UTF-8 immediately after scheme prefix must not slice mid-char
    let cjk_after_scheme = parse_markdown("http://中文测试 和 mailto:测");
    assert!(!cjk_after_scheme.is_empty());

    // Multi-byte UTF-8 and ZWJ emoji never panic on slicing
    let home = lan_url("");
    let emoji = parse_markdown(&format!("👨‍👩‍👧‍👦**家庭** `🚀` [🎉]({home})"));
    assert_eq!(
        emoji,
        vec![MdBlock::Paragraph(vec![
            text("👨‍👩‍👧‍👦"),
            styled("家庭", true, false, false),
            text(" "),
            code("🚀"),
            text(" "),
            link("🎉", &home),
        ])]
    );
}
