package dev.blinkim.android.ui.screens

import android.content.ClipData
import android.content.Context
import uniffi.blink_ffi.ffiHtmlToMarkdown

/**
 * Resolves optional clipboard HTML into BlinkIM's basic Markdown subset via Rust FFI,
 * returning [plain] unchanged when no semantic rich formatting is present.
 */
internal fun resolveAndroidRichPaste(
    html: String?,
    plain: String,
    converter: (String, String) -> String = ::ffiHtmlToMarkdown,
): String {
    if (html.isNullOrBlank()) return plain
    return converter(html, plain)
}

/**
 * Inspects [ClipData] from a Compose `contentReceiver` paste event and returns converted Markdown
 * only when `htmlText` yields a richer result than plain text; returns `null` so plain pastes
 * flow through the text field's default handler untouched.
 */
internal fun resolveClipDataToMarkdown(
    clipData: ClipData,
    context: Context,
    converter: (String, String) -> String = ::ffiHtmlToMarkdown,
): String? {
    if (clipData.itemCount <= 0) return null
    val item = clipData.getItemAt(0) ?: return null
    val html = item.htmlText
    if (html.isNullOrBlank()) return null
    val plain = item.coerceToText(context)?.toString().orEmpty()
    val converted = resolveAndroidRichPaste(html, plain, converter)
    return converted.takeIf { it.isNotEmpty() && it != plain }
}
