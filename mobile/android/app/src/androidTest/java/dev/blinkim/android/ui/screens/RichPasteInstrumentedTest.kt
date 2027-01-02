package dev.blinkim.android.ui.screens

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.test.platform.app.InstrumentationRegistry
import dev.blinkim.android.BlinkAndroidAdapters
import dev.blinkim.android.BlinkUiState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

class RichPasteInstrumentedTest {
    @get:Rule val compose = createComposeRule()

    private val sampleHtml =
        "<h2>富文本粘贴实测</h2>" +
            "<p>包含 <strong>粗体</strong>、<code>cargo test</code> 与 " +
            "<a href=\"https://blinkim.local\">BlinkIM</a>。</p>" +
            "<ul><li>条目一</li><li>条目二</li></ul>"
    private val samplePlain = "富文本粘贴实测\n包含 粗体、cargo test 与 BlinkIM。\n条目一\n条目二"

    @Test
    fun androidAdaptersReadClipboardConvertsRealHtmlClipDataViaJni() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        compose.runOnUiThread {
            cm.setPrimaryClip(ClipData.newHtmlText("BlinkIM", samplePlain, sampleHtml))
        }

        val adapters = BlinkAndroidAdapters(context)
        val result = adapters.readClipboardText()
        assertTrue("expected heading in: $result", result.contains("## 富文本粘贴实测"))
        assertTrue("expected bold in: $result", result.contains("**粗体**"))
        assertTrue("expected code in: $result", result.contains("`cargo test`"))
        assertTrue("expected link in: $result", result.contains("[BlinkIM](https://blinkim.local)"))
        assertTrue("expected list item in: $result", result.contains("- 条目一"))
        assertTrue("expected list item 2 in: $result", result.contains("- 条目二"))
    }

    @Test
    fun androidAdaptersReadClipboardPreservesPlainTextClipData() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        val plain = "Plain text without formatting 123"
        compose.runOnUiThread {
            cm.setPrimaryClip(ClipData.newPlainText("BlinkIM", plain))
        }

        val adapters = BlinkAndroidAdapters(context)
        assertEquals(plain, adapters.readClipboardText())
    }

    @Test
    fun resolveClipDataToMarkdownReturnsMarkdownForHtmlAndNullForPlain() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val richClip = ClipData.newHtmlText("BlinkIM", samplePlain, sampleHtml)
        val converted = resolveClipDataToMarkdown(richClip, context)
        assertTrue("expected converted markdown: $converted", converted != null && converted.contains("**粗体**"))

        val plainClip = ClipData.newPlainText("BlinkIM", "just plain text")
        assertNull(resolveClipDataToMarkdown(plainClip, context))
    }

    @Test
    fun chatComposerBarPastesHtmlClipDataAsMarkdownAndSends() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        var inputText by mutableStateOf("")
        val sent = mutableListOf<String>()

        compose.setContent {
            ChatComposerBar(
                state = BlinkUiState(),
                inputText = inputText,
                onInputTextChange = { inputText = it },
                onDraftChange = {},
                onTypingChange = {},
                onReply = {},
                onPickFile = {},
                onPushClipboard = {},
                onSendText = { sent.add(it) },
            )
        }

        compose.runOnUiThread {
            cm.setPrimaryClip(ClipData.newHtmlText("BlinkIM", samplePlain, sampleHtml))
        }
        compose.onNode(hasSetTextAction()).performClick()
        compose.onNode(hasSetTextAction()).performSemanticsAction(SemanticsActions.PasteText)
        compose.waitForIdle()

        assertTrue("composer text should contain markdown bold: $inputText", inputText.contains("**粗体**"))
        assertTrue("composer text should contain markdown heading: $inputText", inputText.contains("## 富文本粘贴实测"))
        assertTrue("composer text should contain markdown link: $inputText", inputText.contains("[BlinkIM](https://blinkim.local)"))

        compose.onNodeWithContentDescription("发送").performClick()
        compose.waitForIdle()

        assertEquals(1, sent.size)
        assertTrue("sent message should preserve markdown: ${sent.single()}", sent.single().contains("**粗体**"))
        assertTrue("sent message should preserve code: ${sent.single()}", sent.single().contains("`cargo test`"))
        assertEquals("", inputText)
    }
}
