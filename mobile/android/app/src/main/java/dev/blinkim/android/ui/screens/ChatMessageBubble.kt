package dev.blinkim.android.ui.screens

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.formatHlcTime
import dev.blinkim.android.toHexPrefix
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import java.util.Locale
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiMsgType
import uniffi.blink_ffi.ffiParseMarkdown

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun MessageBubbleRow(
    msg: FfiMessageView,
    isSelf: Boolean,
    replySnippet: String?,
    onCopyText: (String) -> Unit,
    onPreview: () -> Unit,
    onTapMessage: () -> Unit,
    onLongPressMessage: () -> Unit,
    downloading: Boolean = false,
    progress: Pair<Int, Int>? = null,
    senderName: String = "",
    replySender: String? = null,
    showHeader: Boolean = true,
    isGroupEnd: Boolean = true,
    isSaved: Boolean = false,
    speedBps: Long? = null,
    replySenderId: ByteArray? = null,
    replyIsSelf: Boolean = false,
    replyImagePath: String? = null,
    mentionNames: List<String> = emptyList(),
    isGroup: Boolean = false,
    onDownload: (() -> Unit)? = null,
    onCancelDownload: (() -> Unit)? = null,
    onOpenFolder: (() -> Unit)? = null,
    onReact: ((String) -> Unit)? = null,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

    val isRecalled = msg.isRecalled
    val photo = msg.image?.takeUnless { isRecalled }
    val thumbnail = photo?.localPath?.let { rememberChatImage(it, thumbnail = true) }
    val isFile = msg.msgType == FfiMsgType.IMAGE || msg.msgType == FfiMsgType.FILE || photo != null
    val isClipboard = msg.msgType == FfiMsgType.CLIPBOARD
    val (primaryLabel, _) = splitSenderLabel(senderName, msg.senderFingerprint)
    val timeText = formatHlcTime(msg.hlcTs)
    val showInnerHeader = !isSelf && showHeader && isGroup
    val senderColor = senderNameColor(msg.senderId, palette, isGroup = isGroup, isSelfSender = isSelf)
    val bubbleShape = groupedBubbleShape(isSelf, showHeader, isGroupEnd)
    val bubbleBg = when {
        isSelf -> palette.primaryContainer
        palette.isDark -> palette.surfaceContainer
        else -> palette.surfaceHigh
    }
    val bubbleBorder = if (isSelf) palette.primary.copy(alpha = 0.16f) else palette.outlineVariant
    val bubbleFg = if (isSelf) palette.onPrimaryContainer else palette.onSurface
    val metaFg = if (isSelf) palette.onPrimaryContainer.copy(alpha = 0.68f) else palette.onSurfaceVariant
    val cardDividerColor = if (isSelf) palette.primary.copy(alpha = 0.18f) else palette.outlineVariant
    val deliveryState = msg.state
    val reactions = if (isRecalled) emptyList() else msg.reactionsSummary

    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val avatarSize = 32.dp
        val avatarGap = 8.dp
        val avatarReserve = if (isSelf) 0.dp else avatarSize + avatarGap
        val maxBubbleWidth = minOf(
            286.dp,
            maxWidth * 0.8f,
            (maxWidth - avatarReserve).coerceAtLeast(120.dp),
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.Top,
            horizontalArrangement = if (isSelf) Arrangement.End else Arrangement.spacedBy(avatarGap),
        ) {
            if (!isSelf) {
                if (showHeader) {
                    val (avBg, avFg) = avatarColors(msg.senderId, palette, isGroup = isGroup)
                    Box(
                        modifier = Modifier
                            .size(avatarSize)
                            .clip(CircleShape)
                            .background(avBg)
                            .border(0.5.dp, avFg.copy(alpha = if (palette.isDark) 0.22f else 0.14f), CircleShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = primaryLabel.take(1).uppercase(Locale.getDefault()).ifBlank { "B" },
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = avFg,
                        )
                    }
                } else {
                    Spacer(Modifier.width(avatarSize))
                }
            }

            Column(
                horizontalAlignment = if (isSelf) Alignment.End else Alignment.Start,
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                when {
                    isRecalled -> {
                        Text(
                            text = strings.msgRecalled,
                            fontSize = 12.5.sp,
                            fontStyle = FontStyle.Italic,
                            color = palette.onSurfaceVariant.copy(alpha = 0.68f),
                            modifier = Modifier.padding(vertical = 2.dp),
                        )
                    }
                    thumbnail != null -> {
                        val ratio = thumbnail.width.toFloat() / thumbnail.height
                        val maxImgW = minOf((maxBubbleWidth - 12.dp).coerceAtLeast(1.dp), 260.dp)
                        val width = minOf(maxImgW, 240.dp * ratio).coerceAtLeast(1.dp)
                        val height = (width / ratio).coerceIn(1.dp, 240.dp)
                        Column(
                            modifier = Modifier
                                .widthIn(max = maxBubbleWidth)
                                .width(IntrinsicSize.Max)
                                .clip(bubbleShape)
                                .background(bubbleBg)
                                .border(0.5.dp, bubbleBorder, bubbleShape)
                                .combinedClickable(
                                    onClick = onPreview,
                                    onLongClick = onTapMessage,
                                )
                                .padding(6.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            if (showInnerHeader) {
                                InnerSenderHeader(primaryLabel, senderColor)
                            }
                            if (!replySnippet.isNullOrBlank()) {
                                ReplyQuoteStrip(
                                    senderLabel = replySender,
                                    senderId = replySenderId,
                                    snippet = replySnippet,
                                    imagePath = replyImagePath,
                                    isSelf = isSelf,
                                    insideBubble = true,
                                    maxWidth = maxBubbleWidth - 12.dp,
                                    palette = palette,
                                    isGroup = isGroup,
                                    isSelfSender = replyIsSelf,
                                )
                            }
                            Box(
                                modifier = Modifier.size(width, height).clip(RoundedCornerShape(8.dp)),
                            ) {
                                Image(
                                    bitmap = thumbnail,
                                    contentDescription = "${strings.previewImage} · ${photo.fileName}",
                                    contentScale = ContentScale.Fit,
                                    modifier = Modifier.fillMaxSize(),
                                )
                                if (timeText.isNotEmpty() || isSelf) {
                                    Box(
                                        modifier = Modifier
                                            .align(Alignment.BottomEnd)
                                            .padding(6.dp)
                                            .clip(CircleShape)
                                            .background(Color.Black.copy(alpha = 0.50f))
                                            .padding(horizontal = 7.dp, vertical = 2.dp),
                                    ) {
                                        MessageMetaRow(timeText, isSelf, deliveryState, palette, onImage = true)
                                    }
                                }
                            }
                            if (reactions.isNotEmpty()) {
                                ReactionsRow(
                                    reactions = reactions,
                                    isSelf = isSelf,
                                    palette = palette,
                                    onReact = onReact,
                                )
                            }
                        }
                    }
                    isFile -> {
                        ChatFileBubbleCard(
                            msg = msg,
                            photo = photo,
                            isSelf = isSelf,
                            showInnerHeader = showInnerHeader,
                            primaryLabel = primaryLabel,
                            senderColor = senderColor,
                            replySnippet = replySnippet,
                            replySender = replySender,
                            replySenderId = replySenderId,
                            replyImagePath = replyImagePath,
                            replyIsSelf = replyIsSelf,
                            isGroup = isGroup,
                            maxBubbleWidth = maxBubbleWidth,
                            reactions = reactions,
                            timeText = timeText,
                            deliveryState = deliveryState,
                            bubbleShape = bubbleShape,
                            bubbleBg = bubbleBg,
                            bubbleBorder = bubbleBorder,
                            bubbleFg = bubbleFg,
                            metaFg = metaFg,
                            downloading = downloading,
                            isSaved = isSaved,
                            progress = progress,
                            speedBps = speedBps,
                            onTapMessage = onTapMessage,
                            onReact = onReact,
                            onDownload = onDownload,
                            onCancelDownload = onCancelDownload,
                            onOpenFolder = onOpenFolder,
                        )
                    }
                    isClipboard -> {
                        val raw = msg.plainText
                        val trimmed = raw.trim()
                        val (lineCount, charCount) = remember(raw) { clipTextStats(raw) }
                        val isLong = trimmed.isNotEmpty() && (lineCount > CLIP_COLLAPSE_LINES || charCount > CLIP_COLLAPSE_CHARS)
                        val msgKey = msg.msgId.toHexPrefix(16)
                        var expanded by remember(msgKey) { mutableStateOf(false) }
                        val metaLabel = remember(raw, strings.clipMetaLines, strings.clipMetaChars) {
                            formatClipMeta(raw, strings.clipMetaLines, strings.clipMetaChars)
                        }
                        val insetBg = when {
                            palette.isDark -> palette.background.copy(alpha = 0.55f)
                            isSelf -> Color.White.copy(alpha = 0.65f)
                            else -> palette.surfaceLow
                        }
                        Column(
                            modifier = Modifier
                                .width(maxBubbleWidth)
                                .clip(bubbleShape)
                                .background(bubbleBg)
                                .border(0.5.dp, bubbleBorder, bubbleShape)
                                .combinedClickable(
                                    enabled = true,
                                    onClick = onTapMessage,
                                    onLongClick = onLongPressMessage,
                                )
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            if (showInnerHeader) {
                                InnerSenderHeader(primaryLabel, senderColor)
                            }
                            if (!replySnippet.isNullOrBlank()) {
                                ReplyQuoteStrip(
                                    senderLabel = replySender,
                                    senderId = replySenderId,
                                    snippet = replySnippet,
                                    imagePath = replyImagePath,
                                    isSelf = isSelf,
                                    insideBubble = true,
                                    maxWidth = maxBubbleWidth - 24.dp,
                                    palette = palette,
                                    isGroup = isGroup,
                                    isSelfSender = replyIsSelf,
                                )
                            }
                            // Unified card header: 36dp icon tile + 2-line clean typography (matches file card)
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                StructuredCardIconTile(
                                    icon = BlinkIcons.Clipboard,
                                    isSelf = isSelf,
                                    palette = palette,
                                )
                                Column(
                                    modifier = Modifier.weight(1f),
                                    verticalArrangement = Arrangement.spacedBy(2.dp),
                                ) {
                                    Text(
                                        text = strings.clipSnapshot,
                                        fontSize = 13.5.sp,
                                        lineHeight = 18.5.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        color = bubbleFg,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    if (trimmed.isNotEmpty()) {
                                        Text(
                                            text = metaLabel,
                                            fontSize = 11.5.sp,
                                            lineHeight = 16.sp,
                                            style = TextStyle(fontFeatureSettings = "tnum"),
                                            color = metaFg,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                            }
                            // Preview body: balanced padding & comfortable 20sp line height
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(9.dp))
                                    .background(insetBg)
                                    .border(0.5.dp, palette.outlineVariant, RoundedCornerShape(9.dp))
                                    .padding(horizontal = 10.dp, vertical = 8.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                ChatClipboardMarkdownBody(
                                    trimmed = trimmed,
                                    collapsed = isLong && !expanded,
                                    maxLines = CLIP_COLLAPSE_LINES,
                                    maxChars = CLIP_COLLAPSE_CHARS,
                                    bubbleFg = bubbleFg,
                                    metaFg = metaFg,
                                    isSelf = isSelf,
                                    palette = palette,
                                    onCopyCode = onCopyText,
                                )
                                if (isLong) {
                                    Row(
                                        modifier = Modifier
                                            .clickable { expanded = !expanded }
                                            .padding(top = 2.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                                    ) {
                                        Icon(
                                            imageVector = if (expanded) BlinkIcons.ArrowUp else BlinkIcons.ArrowDown,
                                            contentDescription = null,
                                            tint = palette.primary,
                                            modifier = Modifier.size(12.dp),
                                        )
                                        Text(
                                            text = if (expanded) strings.clipCollapse else strings.clipExpand,
                                            fontSize = 11.5.sp,
                                            lineHeight = 16.sp,
                                            fontWeight = FontWeight.Medium,
                                            color = palette.primary,
                                        )
                                    }
                                }
                            }
                            // Unified footer: left Copy action + right timestamp & delivery ticks
                            StructuredCardFooter(
                                reactions = reactions,
                                timeText = timeText,
                                isSelf = isSelf,
                                deliveryState = deliveryState,
                                palette = palette,
                                onReact = onReact,
                            ) {
                                if (trimmed.isNotEmpty()) {
                                    StructuredCardActionButton(
                                        label = strings.actionWriteClipShort,
                                        icon = BlinkIcons.Copy,
                                        contentColor = palette.primary,
                                        onClick = { onCopyText(raw) },
                                    )
                                }
                            }
                        }
                    }
                    else -> {
                        Column(
                            modifier = Modifier
                                .widthIn(max = maxBubbleWidth)
                                .width(IntrinsicSize.Max)
                                .clip(bubbleShape)
                                .background(bubbleBg)
                                .border(0.5.dp, bubbleBorder, bubbleShape)
                                .combinedClickable(
                                    enabled = true,
                                    onClick = onTapMessage,
                                    onLongClick = onLongPressMessage,
                                )
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            if (showInnerHeader) {
                                InnerSenderHeader(primaryLabel, senderColor)
                            }
                            if (!replySnippet.isNullOrBlank()) {
                                ReplyQuoteStrip(
                                    senderLabel = replySender,
                                    senderId = replySenderId,
                                    snippet = replySnippet,
                                    imagePath = replyImagePath,
                                    isSelf = isSelf,
                                    insideBubble = true,
                                    maxWidth = maxBubbleWidth - 24.dp,
                                    palette = palette,
                                    isGroup = isGroup,
                                    isSelfSender = replyIsSelf,
                                )
                            }
                            val mdBlocks = remember(msg.plainText) {
                                ffiParseMarkdown(msg.plainText)
                            }
                            val isPlainMd = remember(mdBlocks) {
                                isPlainMarkdownBlocks(mdBlocks)
                            }
                            if (isPlainMd && reactions.isEmpty()) {
                                MessageTextWithMeta(
                                    text = msg.plainText,
                                    mentionNames = mentionNames,
                                    style = MaterialTheme.typography.bodyLarge,
                                    color = bubbleFg,
                                    timeText = timeText,
                                    isSelf = isSelf,
                                    deliveryState = deliveryState,
                                    palette = palette,
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            } else {
                                if (isPlainMd) {
                                    Text(
                                        text = remember(msg.plainText, mentionNames, palette.primary) {
                                            messageWithMentions(msg.plainText, mentionNames, palette.primary)
                                        },
                                        style = MaterialTheme.typography.bodyLarge,
                                        color = bubbleFg,
                                    )
                                } else {
                                    ChatMarkdownBlocks(
                                        blocks = mdBlocks,
                                        mentionNames = mentionNames,
                                        bubbleFg = bubbleFg,
                                        metaFg = metaFg,
                                        isSelf = isSelf,
                                        palette = palette,
                                        onCopyCode = onCopyText,
                                        modifier = Modifier.fillMaxWidth(),
                                    )
                                }
                                BubbleFooterRow(reactions, timeText, isSelf, deliveryState, palette, onReact)
                            }
                        }
                    }
                }
            }
        }
    }
}
