use crate::{html_to_markdown, parse_markdown, resolve_rich_clipboard_text, MdBlock, MdSpan};

#[test]
fn t1_converts_headings_inline_styles_lists_quotes_links_and_code() {
    let html = concat!(
        "<h1>Release Notes</h1>",
        "<p>Hello <strong>bold</strong>, <em>italic</em>, <del>old</del>, and <code>cargo test</code>.</p>",
        "<blockquote><p>Quoted <b>important</b> line</p></blockquote>",
        "<ul><li>First item</li><li>Second <i>item</i></li></ul>",
        "<ol start=\"2\"><li>Step two</li><li>See <a href=\"https://blinkim.local/docs\">BlinkIM Docs</a></li></ol>",
        "<pre><code class=\"language-rust\">fn main() {\n    println!(\"hi\");\n}</code></pre>"
    );
    let plain = "Release Notes\nHello bold, italic, old, and cargo test.";
    let md = html_to_markdown(html, plain);

    assert!(md.contains("# Release Notes"), "got:\n{md}");
    assert!(
        md.contains("Hello **bold**, *italic*, ~~old~~, and `cargo test`."),
        "got:\n{md}"
    );
    assert!(md.contains("> Quoted **important** line"), "got:\n{md}");
    assert!(md.contains("- First item"), "got:\n{md}");
    assert!(md.contains("- Second *item*"), "got:\n{md}");
    assert!(md.contains("2. Step two"), "got:\n{md}");
    assert!(
        md.contains("3. See [BlinkIM Docs](https://blinkim.local/docs)"),
        "got:\n{md}"
    );
    assert!(
        md.contains("```rust\nfn main() {\n    println!(\"hi\");\n}\n```"),
        "got:\n{md}"
    );

    // Roundtrip through BlinkIM's unified Markdown parser
    let blocks = parse_markdown(&md);
    assert!(blocks.iter().any(|b| matches!(b, MdBlock::Heading { level: 1, .. })));
    assert!(blocks.iter().any(|b| matches!(b, MdBlock::Quote(_))));
    assert!(blocks
        .iter()
        .any(|b| matches!(b, MdBlock::CodeBlock { lang: Some(l), .. } if l == "rust")));
}

#[test]
fn t1b_supports_inline_css_styles_and_cjk_spacing() {
    let html = concat!(
        "<p>你好<span style=\"font-weight: 700\">世界</span>，",
        "<span style=\"font-style: italic\">斜体</span>与",
        "<span style=\"text-decoration: line-through\">删除</span>，",
        "内联<code>a `b` c</code>。</p>"
    );
    let md = html_to_markdown(html, "你好世界，斜体与删除，内联a `b` c。");
    assert_eq!(md, "你好**世界**，*斜体*与~~删除~~，内联``a `b` c``。");

    // Combined CSS properties + non-bold weight paired with #600 color must not false-trigger bold
    let combined = concat!(
        "<p><span style=\"font-weight: 700; font-style: italic;\">both</span> ",
        "<span style=\"font-weight: 400; color: #600;\">normal</span></p>"
    );
    assert_eq!(html_to_markdown(combined, "both normal"), "***both*** normal");
}

#[test]
fn t1c_moves_boundary_whitespace_outside_emphasis_and_dedups_bare_link() {
    let html = "<p>See<b> bold </b>and <a href=\"https://example.com\">https://example.com</a></p>";
    let md = html_to_markdown(html, "See bold and https://example.com");
    assert_eq!(md, "See **bold** and https://example.com");
}

#[test]
fn t2_extracts_windows_cf_html_and_decodes_entities() {
    let cf_html = concat!(
        "Version:0.9\r\n",
        "StartHTML:00000097\r\n",
        "EndHTML:00000240\r\n",
        "StartFragment:00000131\r\n",
        "EndFragment:00000204\r\n",
        "<html><body><!--StartFragment-->",
        "<p><strong>A &amp; B</strong> &lt; <code>x &gt; 0</code> &nbsp;&#x1F680;</p>",
        "<!--EndFragment--></body></html>"
    );
    let md = html_to_markdown(cf_html, "A & B < x > 0 🚀");
    assert_eq!(md, "**A & B** < `x > 0` 🚀");
}

#[test]
fn t2b_strips_dangerous_tags_schemes_and_external_images() {
    let html = concat!(
        "<head><title>Hidden</title><style>.x{color:red}</style></head>",
        "<script>alert(1)</script>",
        "<p><a href=\"javascript:alert(1)\">XSS</a> / ",
        "<a href=\"file:///etc/passwd\">Local</a> / ",
        "<a href=\"mailto:hi@blinkim.local\">Mail</a> / ",
        "<img src=\"https://tracker.invalid/px.png\" alt=\"pic\">",
        "<b>Safe</b></p>"
    );
    let md = html_to_markdown(html, "XSS / Local / Mail / Safe");
    assert!(!md.contains("Hidden"));
    assert!(!md.contains("alert(1)"));
    assert!(!md.contains("javascript:"));
    assert!(!md.contains("file://"));
    assert!(!md.contains("tracker.invalid"));
    assert!(!md.contains("!["));
    assert!(md.contains("[Mail](mailto:hi@blinkim.local)"));
    assert!(md.contains("**Safe**"));
}

#[test]
fn t3_guards_ide_syntax_highlighted_html_and_existing_markdown() {
    // VS Code / Xcode style clipboard HTML with monospace font & bold keyword spans
    let vscode_html = concat!(
        "<meta charset='utf-8'>",
        "<div style=\"color: #d4d4d4; background-color: #1e1e1e; font-family: Menlo, Monaco, 'Courier New', monospace; font-size: 12px;\">",
        "<div><span style=\"color: #569cd6; font-weight: bold;\">fn</span> <span style=\"color: #dcdcaa;\">main</span>() {}</div>",
        "</div>"
    );
    let plain = "fn main() {}";
    assert_eq!(html_to_markdown(vscode_html, plain), plain);

    // Already Markdown source in plain_fallback must not be corrupted
    let raw_md = "**already** `markdown` [link](https://blinkim.local)";
    let rich = "<p>**already** `markdown` <a href=\"https://blinkim.local\">link</a></p>";
    assert_eq!(html_to_markdown(rich, raw_md), raw_md);

    // Plain HTML with no semantic formatting falls back verbatim to plain_fallback
    let plain_only = "<div>Line 1</div><div>Line 2</div>";
    assert_eq!(
        html_to_markdown(plain_only, "Line 1\nLine 2"),
        "Line 1\nLine 2"
    );
    assert_eq!(resolve_rich_clipboard_text(None, "hello"), "hello");
}

#[test]
fn t4_handles_oversized_and_deeply_nested_html_safely() {
    let huge = format!("<p><b>{}</b></p>", "a".repeat(300 * 1024));
    assert_eq!(html_to_markdown(&huge, "fallback"), "fallback");

    let mut nested = String::new();
    for _ in 0..200 {
        nested.push_str("<div><b>");
    }
    nested.push_str("deep");
    for _ in 0..200 {
        nested.push_str("</b></div>");
    }
    let out = html_to_markdown(&nested, "deep");
    assert!(out.contains("deep"));

    // Backticks inside fenced code block expand the fence cleanly
    let nested_fence = "<pre><code>echo ```hi```</code></pre>";
    let md = html_to_markdown(nested_fence, "echo ```hi```");
    assert!(md.starts_with("````\n") && md.ends_with("\n````"), "got:\n{md}");
    let blocks = parse_markdown(&md);
    assert_eq!(
        blocks,
        vec![MdBlock::CodeBlock {
            lang: None,
            code: "echo ```hi```".to_string(),
        }]
    );

    // Verify link inside heading roundtrips cleanly
    let h_link = "<h2>See <a href=\"https://blinkim.local\">Site</a></h2>";
    let h_md = html_to_markdown(h_link, "See Site");
    assert_eq!(h_md, "## See [Site](https://blinkim.local)");
    let h_blocks = parse_markdown(&h_md);
    assert!(matches!(
        &h_blocks[..],
        [MdBlock::Heading { level: 2, spans }] if spans.iter().any(|s| matches!(s, MdSpan::Link { .. }))
    ));
}
