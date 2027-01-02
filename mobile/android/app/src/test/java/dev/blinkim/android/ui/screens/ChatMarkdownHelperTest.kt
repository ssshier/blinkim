package dev.blinkim.android.ui.screens

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.blink_ffi.FfiMdBlock
import uniffi.blink_ffi.FfiMdSpan

class ChatMarkdownHelperTest {

    @Test
    fun plainDetectionMatchesOnlyEmptyOrSinglePlainTextParagraph() {
        assertTrue(isPlainMarkdownBlocks(emptyList()))
        assertTrue(
            isPlainMarkdownBlocks(
                listOf(FfiMdBlock.Paragraph(listOf(FfiMdSpan.Text("hello")))),
            ),
        )
        assertFalse(
            isPlainMarkdownBlocks(
                listOf(
                    FfiMdBlock.Paragraph(
                        listOf(
                            FfiMdSpan.Styled(
                                text = "bold",
                                bold = true,
                                italic = false,
                                strike = false,
                            ),
                        ),
                    ),
                ),
            ),
        )
        assertFalse(
            isPlainMarkdownBlocks(
                listOf(
                    FfiMdBlock.Paragraph(listOf(FfiMdSpan.Text("p1"))),
                    FfiMdBlock.Paragraph(listOf(FfiMdSpan.Text("p2"))),
                ),
            ),
        )
        assertFalse(
            isPlainMarkdownBlocks(
                listOf(FfiMdBlock.CodeBlock(lang = "kt", code = "val x = 1")),
            ),
        )
    }

    @Test
    fun buildMarkdownAnnotatedStringMapsAllSpanStylesLinksAndMentions() {
        val accent = Color(0xFF2563EB)
        val codeBg = Color(0x22000000)
        val spans = listOf(
            FfiMdSpan.Text("Hi @Alice "),
            FfiMdSpan.Styled(text = "bold", bold = true, italic = false, strike = false),
            FfiMdSpan.Text(" "),
            FfiMdSpan.Styled(text = "bi", bold = true, italic = true, strike = false),
            FfiMdSpan.Text(" "),
            FfiMdSpan.Styled(text = "del", bold = false, italic = false, strike = true),
            FfiMdSpan.Text(" "),
            FfiMdSpan.Code("cargo test"),
            FfiMdSpan.Text(" "),
            FfiMdSpan.Link(label = "docs", url = "https://blinkim.local/docs"),
        )

        val annotated = buildMarkdownAnnotatedString(
            spans = spans,
            mentionNames = listOf("Alice"),
            accentColor = accent,
            codeBg = codeBg,
        )

        assertEquals("Hi @Alice bold bi del  cargo test  docs", annotated.text)
        assertTrue(annotated.spanStyles.any { it.item.color == accent && it.item.fontWeight == FontWeight.SemiBold })
        assertTrue(annotated.spanStyles.any { it.item.fontWeight == FontWeight.Bold })
        assertTrue(annotated.spanStyles.any { it.item.fontWeight == FontWeight.Bold && it.item.fontStyle == FontStyle.Italic })
        assertTrue(annotated.spanStyles.any { it.item.textDecoration == TextDecoration.LineThrough })
        assertTrue(annotated.spanStyles.any { it.item.fontFamily == FontFamily.Monospace && it.item.background == codeBg })

        val links = annotated.getLinkAnnotations(0, annotated.length)
        assertEquals(1, links.size)
        val url = (links[0].item as LinkAnnotation.Url).url
        assertEquals("https://blinkim.local/docs", url)
    }

    @Test
    fun headingBaseBoldAppliesSemiboldToPlainTextAndPreservesExplicitBold() {
        val annotated = buildMarkdownAnnotatedString(
            spans = listOf(
                FfiMdSpan.Text("Title "),
                FfiMdSpan.Styled(text = "Strong", bold = true, italic = false, strike = false),
            ),
            mentionNames = emptyList(),
            accentColor = Color(0xFF2563EB),
            codeBg = Color(0x22000000),
            baseBold = true,
        )
        assertEquals("Title Strong", annotated.text)
        assertTrue(annotated.spanStyles.any { it.item.fontWeight == FontWeight.SemiBold })
        assertTrue(annotated.spanStyles.any { it.item.fontWeight == FontWeight.Bold })
    }

    @Test
    fun clipMarkdownPreviewTruncatesByLinesAndCharsSafely() {
        assertEquals("a\nb", clipMarkdownPreview("a\nb\nc\nd", maxLines = 2, maxChars = 100))
        assertEquals("hello", clipMarkdownPreview("hello world", maxLines = 6, maxChars = 5))
        assertEquals("short", clipMarkdownPreview("short", maxLines = 6, maxChars = 100))
        // Surrogate-pair emoji must never be split in half
        assertEquals("a🚀", clipMarkdownPreview("a🚀b", maxLines = 6, maxChars = 2))
        assertEquals("🚀🎉", clipMarkdownPreview("🚀🎉🔥", maxLines = 6, maxChars = 2))
    }

    @Test
    fun resolveAndroidRichPasteSkipsBlankHtmlAndDelegatesRichHtml() {
        assertEquals("plain text", resolveAndroidRichPaste(null, "plain text") { _, _ -> "unused" })
        assertEquals("plain text", resolveAndroidRichPaste("   ", "plain text") { _, _ -> "unused" })
        val converted = resolveAndroidRichPaste("<b>Bold</b>", "Bold") { html, plain ->
            assertEquals("<b>Bold</b>", html)
            assertEquals("Bold", plain)
            "**Bold**"
        }
        assertEquals("**Bold**", converted)
    }
}
