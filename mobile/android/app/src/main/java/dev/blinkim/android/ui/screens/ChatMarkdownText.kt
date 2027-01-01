package dev.blinkim.android.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.LinkInteractionListener
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextOverflow
import uniffi.blink_ffi.ffiParseMarkdown
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.DshPalette
import uniffi.blink_ffi.FfiMdBlock
import uniffi.blink_ffi.FfiMdSpan

internal fun isPlainMarkdownBlocks(blocks: List<FfiMdBlock>): Boolean {
    if (blocks.isEmpty()) return true
    if (blocks.size != 1) return false
    val first = blocks[0] as? FfiMdBlock.Paragraph ?: return false
    return first.spans.all { it is FfiMdSpan.Text }
}

internal fun buildMarkdownAnnotatedString(
    spans: List<FfiMdSpan>,
    mentionNames: List<String>,
    accentColor: Color,
    codeBg: Color,
    baseBold: Boolean = false,
    onOpenUrl: ((String) -> Unit)? = null,
): AnnotatedString = buildAnnotatedString {
    val baseWeight = if (baseBold) FontWeight.SemiBold else null
    for (span in spans) {
        when (span) {
            is FfiMdSpan.Text -> {
                val mentioned = messageWithMentions(span.text, mentionNames, accentColor)
                if (baseWeight != null) {
                    withStyle(SpanStyle(fontWeight = baseWeight)) {
                        append(mentioned)
                    }
                } else {
                    append(mentioned)
                }
            }
            is FfiMdSpan.Styled -> {
                val weight = when {
                    span.bold -> FontWeight.Bold
                    baseWeight != null -> baseWeight
                    else -> null
                }
                val style = SpanStyle(
                    fontWeight = weight,
                    fontStyle = if (span.italic) FontStyle.Italic else null,
                    textDecoration = if (span.strike) TextDecoration.LineThrough else null,
                )
                withStyle(style) {
                    append(span.text)
                }
            }
            is FfiMdSpan.Code -> {
                withStyle(
                    SpanStyle(
                        fontFamily = FontFamily.Monospace,
                        background = codeBg,
                        fontWeight = baseWeight,
                    ),
                ) {
                    append(" ${span.code} ")
                }
            }
            is FfiMdSpan.Link -> {
                val linkStyles = TextLinkStyles(
                    style = SpanStyle(
                        color = accentColor,
                        textDecoration = TextDecoration.Underline,
                        fontWeight = baseWeight,
                    ),
                )
                val listener = onOpenUrl?.let { open ->
                    LinkInteractionListener { open(span.url) }
                }
                withLink(
                    LinkAnnotation.Url(
                        url = span.url,
                        styles = linkStyles,
                        linkInteractionListener = listener,
                    ),
                ) {
                    append(span.label)
                }
            }
        }
    }
}

@Composable
internal fun ChatMarkdownBlocks(
    blocks: List<FfiMdBlock>,
    mentionNames: List<String>,
    bubbleFg: Color,
    metaFg: Color,
    isSelf: Boolean,
    palette: DshPalette,
    onCopyCode: (String) -> Unit,
    modifier: Modifier = Modifier,
    bodyStyle: TextStyle = MaterialTheme.typography.bodyLarge,
) {
    val strings = LocalBlinkStrings.current
    val uriHandler = LocalUriHandler.current
    val safeOpenUrl: (String) -> Unit = remember(uriHandler) {
        { url ->
            try {
                uriHandler.openUri(url)
            } catch (_: Throwable) {
                // Ignore devices without a handler for mailto/http intents
            }
        }
    }
    val inlineCodeBg = when {
        palette.isDark -> palette.onSurface.copy(alpha = 0.14f)
        isSelf -> Color.White.copy(alpha = 0.55f)
        else -> palette.onSurface.copy(alpha = 0.08f)
    }
    val codeBlockBg = when {
        palette.isDark -> palette.background.copy(alpha = 0.58f)
        isSelf -> Color.White.copy(alpha = 0.68f)
        else -> palette.surfaceLow
    }

    Column(
        modifier = modifier,
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        for (block in blocks) {
            when (block) {
                is FfiMdBlock.Paragraph -> {
                    val text = remember(block.spans, mentionNames, palette.primary, inlineCodeBg, safeOpenUrl) {
                        buildMarkdownAnnotatedString(
                            spans = block.spans,
                            mentionNames = mentionNames,
                            accentColor = palette.primary,
                            codeBg = inlineCodeBg,
                            onOpenUrl = safeOpenUrl,
                        )
                    }
                    Text(text = text, style = bodyStyle, color = bubbleFg)
                }
                is FfiMdBlock.Heading -> {
                    val text = remember(block.spans, mentionNames, palette.primary, inlineCodeBg, safeOpenUrl) {
                        buildMarkdownAnnotatedString(
                            spans = block.spans,
                            mentionNames = mentionNames,
                            accentColor = palette.primary,
                            codeBg = inlineCodeBg,
                            baseBold = true,
                            onOpenUrl = safeOpenUrl,
                        )
                    }
                    val baseSize = if (bodyStyle.fontSize.isSp) bodyStyle.fontSize.value else 15f
                    val baseLh = if (bodyStyle.lineHeight.isSp) bodyStyle.lineHeight.value else baseSize + 6f
                    val (fontSize, lineHeight) = when (block.level.toInt()) {
                        1 -> (baseSize + 3f).sp to (baseLh + 4f).sp
                        2 -> (baseSize + 1.5f).sp to (baseLh + 2f).sp
                        else -> (baseSize + 0.5f).sp to (baseLh + 1f).sp
                    }
                    Text(
                        text = text,
                        style = bodyStyle.copy(
                            fontSize = fontSize,
                            lineHeight = lineHeight,
                            fontWeight = FontWeight.SemiBold,
                        ),
                        color = bubbleFg,
                    )
                }
                is FfiMdBlock.Quote -> {
                    val text = remember(block.spans, mentionNames, palette.primary, inlineCodeBg, safeOpenUrl) {
                        buildMarkdownAnnotatedString(
                            spans = block.spans,
                            mentionNames = mentionNames,
                            accentColor = palette.primary,
                            codeBg = inlineCodeBg,
                            onOpenUrl = safeOpenUrl,
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth().height(IntrinsicSize.Min),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .width(3.dp)
                                .fillMaxHeight()
                                .clip(RoundedCornerShape(2.dp))
                                .background(palette.primary.copy(alpha = 0.55f)),
                        )
                        Text(
                            text = text,
                            style = bodyStyle,
                            color = metaFg,
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
                is FfiMdBlock.ListItem -> {
                    val text = remember(block.spans, mentionNames, palette.primary, inlineCodeBg, safeOpenUrl) {
                        buildMarkdownAnnotatedString(
                            spans = block.spans,
                            mentionNames = mentionNames,
                            accentColor = palette.primary,
                            codeBg = inlineCodeBg,
                            onOpenUrl = safeOpenUrl,
                        )
                    }
                    val marker = if (block.ordered) "${block.index}." else "•"
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.Top,
                    ) {
                        Text(text = marker, style = bodyStyle, color = metaFg)
                        Text(
                            text = text,
                            style = bodyStyle,
                            color = bubbleFg,
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
                is FfiMdBlock.CodeBlock -> {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(8.dp))
                            .background(codeBlockBg)
                            .border(0.5.dp, palette.outlineVariant, RoundedCornerShape(8.dp))
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(
                                text = block.lang ?: "code",
                                fontSize = 11.sp,
                                lineHeight = 14.sp,
                                fontWeight = FontWeight.Medium,
                                color = metaFg,
                            )
                            Row(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(6.dp))
                                    .clickable { onCopyCode(block.code) }
                                    .padding(horizontal = 6.dp, vertical = 2.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Icon(
                                    imageVector = BlinkIcons.Copy,
                                    contentDescription = strings.actionWriteClipShort,
                                    tint = palette.primary,
                                    modifier = Modifier.size(12.dp),
                                )
                                Text(
                                    text = strings.actionWriteClipShort,
                                    fontSize = 11.sp,
                                    lineHeight = 14.sp,
                                    fontWeight = FontWeight.Medium,
                                    color = palette.primary,
                                )
                            }
                        }
                        Text(
                            text = block.code.ifEmpty { " " },
                            fontFamily = FontFamily.Monospace,
                            fontSize = 12.5.sp,
                            lineHeight = 18.sp,
                            color = bubbleFg,
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(rememberScrollState()),
                        )
                    }
                }
            }
        }
    }
}

internal fun clipMarkdownPreview(text: String, maxLines: Int, maxChars: Int): String {
    var lines = 1
    var chars = 0
    var i = 0
    while (i < text.length) {
        if (chars >= maxChars) return text.substring(0, i)
        val cp = text.codePointAt(i)
        if (cp == '\n'.code) {
            if (lines >= maxLines) return text.substring(0, i)
            lines += 1
        }
        chars += 1
        i += Character.charCount(cp)
    }
    return text
}

@Composable
internal fun ChatClipboardMarkdownBody(
    trimmed: String,
    collapsed: Boolean,
    maxLines: Int,
    maxChars: Int,
    bubbleFg: Color,
    metaFg: Color,
    isSelf: Boolean,
    palette: DshPalette,
    onCopyCode: (String) -> Unit,
) {
    if (trimmed.isEmpty()) {
        Text(text = "—", fontSize = 13.sp, lineHeight = 20.sp, color = metaFg)
        return
    }
    val preview = remember(trimmed, collapsed, maxLines, maxChars) {
        if (collapsed) clipMarkdownPreview(trimmed, maxLines, maxChars) else trimmed
    }
    val blocks = remember(preview) { ffiParseMarkdown(preview) }
    val isPlain = remember(blocks) { isPlainMarkdownBlocks(blocks) }
    if (isPlain) {
        Text(
            text = trimmed,
            fontSize = 13.sp,
            lineHeight = 20.sp,
            color = bubbleFg,
            maxLines = if (collapsed) maxLines else Int.MAX_VALUE,
            overflow = TextOverflow.Ellipsis,
        )
    } else {
        ChatMarkdownBlocks(
            blocks = blocks,
            mentionNames = emptyList(),
            bubbleFg = bubbleFg,
            metaFg = metaFg,
            isSelf = isSelf,
            palette = palette,
            onCopyCode = onCopyCode,
            modifier = Modifier.fillMaxWidth(),
            bodyStyle = MaterialTheme.typography.bodyMedium.copy(
                fontSize = 13.sp,
                lineHeight = 20.sp,
            ),
        )
    }
}
