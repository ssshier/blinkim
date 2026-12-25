package dev.blinkim.android.ui.screens

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.formatBytes
import dev.blinkim.android.formatSpeed
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import uniffi.blink_ffi.FfiDeliveryState
import uniffi.blink_ffi.FfiImageAttachment
import uniffi.blink_ffi.FfiMessageView

@OptIn(ExperimentalFoundationApi::class, ExperimentalLayoutApi::class)
@Composable
internal fun ChatFileBubbleCard(
    msg: FfiMessageView,
    photo: FfiImageAttachment?,
    isSelf: Boolean,
    showInnerHeader: Boolean,
    primaryLabel: String,
    senderColor: Color,
    replySnippet: String?,
    replySender: String?,
    replySenderId: ByteArray?,
    replyImagePath: String?,
    replyIsSelf: Boolean,
    isGroup: Boolean,
    maxBubbleWidth: Dp,
    reactions: List<String>,
    timeText: String,
    deliveryState: FfiDeliveryState,
    bubbleShape: RoundedCornerShape,
    bubbleBg: Color,
    bubbleBorder: Color,
    bubbleFg: Color,
    metaFg: Color,
    downloading: Boolean,
    isSaved: Boolean,
    progress: Pair<Int, Int>?,
    speedBps: Long?,
    onTapMessage: () -> Unit,
    onReact: ((String) -> Unit)?,
    onDownload: (() -> Unit)?,
    onCancelDownload: (() -> Unit)?,
    onOpenFolder: (() -> Unit)?,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val file = msg.file
    val displayName = file?.fileName ?: photo?.fileName ?: msg.plainText
    val extBadge = remember(displayName) { fileExtensionBadge(displayName) }
    val iconVec = remember(displayName) { fileTypeIcon(displayName) }
    val persistedProgress = file?.takeIf {
        it.totalChunks > 0u && it.receivedChunks > 0u && it.receivedChunks < it.totalChunks
    }?.let { it.receivedChunks.toInt() to it.totalChunks.toInt() }
    val effectiveProgress = progress ?: persistedProgress
    val totalChunks = effectiveProgress?.second ?: 0
    val recvChunks = effectiveProgress?.first?.coerceAtMost(totalChunks) ?: 0
    val hasPartial = totalChunks > 0 && recvChunks in 1 until totalChunks
    val pct = if (totalChunks > 0) (recvChunks * 100L / totalChunks).toInt().coerceIn(0, 99) else null
    val frac = if (totalChunks > 0) (recvChunks.toFloat() / totalChunks.toFloat()).coerceIn(0f, 0.99f) else null
    val recvBytes = if (file != null && totalChunks > 0) {
        ((file.sizeBytes.toLong() * recvChunks) / totalChunks).coerceIn(0L, file.sizeBytes.toLong()).toULong()
    } else 0UL
    val etaLabel = if (file != null && speedBps != null && speedBps > 0L) {
        val rem = file.sizeBytes.toLong() - recvBytes.toLong()
        if (rem > 0) formatEta((rem + speedBps - 1) / speedBps) else null
    } else null
    val isPreparing = file != null && !isSaved && downloading && !hasPartial
    val isDownloading = file != null && !isSaved && downloading && hasPartial
    val isPaused = file != null && !isSaved && !downloading && hasPartial
    val pillBg = if (palette.isDark) {
        palette.controlTrack
    } else if (isSelf) {
        Color.White.copy(alpha = 0.78f)
    } else {
        palette.controlTrack
    }
    // Keep literal "下载" and "打开文件位置" inside the message bottom sheet to preserve UI & test contracts.
    Column(
        modifier = Modifier
            .widthIn(min = minOf(280.dp, maxBubbleWidth), max = maxBubbleWidth)
            .clip(bubbleShape)
            .background(bubbleBg)
            .border(0.5.dp, bubbleBorder, bubbleShape)
            .combinedClickable(
                enabled = true,
                onClick = onTapMessage,
                onLongClick = onTapMessage,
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
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(40.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(palette.tintSoft),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = iconVec,
                    contentDescription = null,
                    tint = palette.primary,
                    modifier = Modifier.size(19.dp),
                )
            }
            Text(
                text = displayName,
                modifier = Modifier.weight(1f),
                fontSize = 13.5.sp,
                lineHeight = 18.5.sp,
                fontWeight = FontWeight.Medium,
                color = bubbleFg,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            FlowRow(
                modifier = Modifier.weight(1f),
                horizontalArrangement = Arrangement.spacedBy(5.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Box(
                    modifier = Modifier
                        .align(Alignment.CenterVertically)
                        .clip(RoundedCornerShape(5.dp))
                        .background(palette.controlTrack)
                        .padding(horizontal = 5.dp, vertical = 1.dp),
                ) {
                    Text(
                        text = extBadge,
                        fontSize = 10.5.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = metaFg,
                        maxLines = 1,
                        softWrap = false,
                    )
                }
                when {
                    isPreparing -> {
                        Text(
                            text = strings.filePreparing,
                            modifier = Modifier.align(Alignment.CenterVertically),
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Medium,
                            color = palette.primary,
                            maxLines = 1,
                            softWrap = false,
                        )
                    }
                    isDownloading -> {
                        Text(
                            text = "${pct ?: 0}%",
                            modifier = Modifier.align(Alignment.CenterVertically),
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                            color = palette.primary,
                            maxLines = 1,
                            softWrap = false,
                        )
                        if (speedBps != null && speedBps > 0L) {
                            Text(
                                text = "↓ ${formatSpeed(speedBps)}",
                                modifier = Modifier.align(Alignment.CenterVertically),
                                fontSize = 11.sp,
                                style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                                color = palette.primary,
                                maxLines = 1,
                                softWrap = false,
                            )
                        }
                    }
                    isPaused -> {
                        Box(
                            modifier = Modifier
                                .align(Alignment.CenterVertically)
                                .clip(CircleShape)
                                .background(palette.badgeBg(palette.warning))
                                .padding(horizontal = 6.dp, vertical = 1.dp),
                        ) {
                            Text(
                                text = strings.filePaused,
                                fontSize = 10.5.sp,
                                fontWeight = FontWeight.Medium,
                                color = palette.warning,
                                maxLines = 1,
                                softWrap = false,
                            )
                        }
                    }
                    file != null && isSaved -> {
                        Text(
                            text = formatBytes(file.sizeBytes),
                            modifier = Modifier.align(Alignment.CenterVertically),
                            fontSize = 11.sp,
                            style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                            color = metaFg,
                            maxLines = 1,
                            softWrap = false,
                        )
                        Row(
                            modifier = Modifier
                                .align(Alignment.CenterVertically)
                                .clip(CircleShape)
                                .background(palette.badgeBg(palette.success))
                                .padding(horizontal = 6.dp, vertical = 1.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            Icon(
                                imageVector = BlinkIcons.Check,
                                contentDescription = null,
                                tint = palette.success,
                                modifier = Modifier.size(10.dp),
                            )
                            Text(
                                text = strings.fileReadyShort,
                                fontSize = 10.5.sp,
                                fontWeight = FontWeight.Medium,
                                color = palette.success,
                                maxLines = 1,
                                softWrap = false,
                            )
                        }
                    }
                    file != null -> {
                        Text(
                            text = formatBytes(file.sizeBytes),
                            modifier = Modifier.align(Alignment.CenterVertically),
                            fontSize = 11.sp,
                            style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                            color = metaFg,
                            maxLines = 1,
                            softWrap = false,
                        )
                    }
                    photo != null -> {
                        Text(
                            text = strings.previewImage,
                            modifier = Modifier.align(Alignment.CenterVertically),
                            fontSize = 11.sp,
                            color = metaFg,
                            maxLines = 1,
                            softWrap = false,
                        )
                    }
                }
            }
            if (file != null) {
                when {
                    isDownloading || isPreparing -> {
                        CompactCardPill(
                            label = strings.actionCancel,
                            icon = BlinkIcons.X,
                            containerColor = palette.badgeBg(palette.error),
                            contentColor = palette.error,
                            onClick = onCancelDownload,
                        )
                    }
                    isSaved -> {
                        CompactCardPill(
                            label = strings.openFileShort,
                            icon = BlinkIcons.FolderOpen,
                            containerColor = pillBg,
                            contentColor = palette.primary,
                            borderColor = palette.outlineVariant,
                            onClick = onOpenFolder ?: onTapMessage,
                        )
                    }
                    isPaused -> {
                        CompactCardPill(
                            label = strings.actionResumeDownload,
                            icon = BlinkIcons.Download,
                            containerColor = palette.tintSoft,
                            contentColor = palette.primary,
                            borderColor = palette.tintBorder,
                            onClick = onDownload ?: onTapMessage,
                        )
                    }
                    else -> {
                        CompactCardPill(
                            label = strings.downloadFile,
                            icon = BlinkIcons.Download,
                            containerColor = pillBg,
                            contentColor = palette.primary,
                            borderColor = palette.outlineVariant,
                            onClick = onDownload ?: onTapMessage,
                        )
                    }
                }
            }
        }
        if (file != null && (isPreparing || isDownloading || isPaused)) {
            Column(
                modifier = Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                if (isPreparing) {
                    LinearProgressIndicator(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(4.dp)
                            .clip(CircleShape),
                        color = palette.primary,
                        trackColor = palette.controlTrack,
                        gapSize = 0.dp,
                    )
                } else {
                    LinearProgressIndicator(
                        progress = { frac ?: 0f },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(4.dp)
                            .clip(CircleShape),
                        color = if (isPaused) palette.warning else palette.primary,
                        trackColor = palette.controlTrack,
                        gapSize = 0.dp,
                        drawStopIndicator = {},
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "${formatBytes(recvBytes)} / ${formatBytes(file.sizeBytes)}",
                        fontSize = 11.sp,
                        style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                        color = metaFg,
                        maxLines = 1,
                    )
                    when {
                        isPreparing -> Text(
                            text = strings.filePreparing,
                            fontSize = 11.sp,
                            color = metaFg,
                            maxLines = 1,
                        )
                        isDownloading && etaLabel != null -> Text(
                            text = "${strings.fileEtaPrefix} $etaLabel",
                            fontSize = 11.sp,
                            style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                            color = metaFg,
                            maxLines = 1,
                        )
                        isPaused && pct != null -> Text(
                            text = "$pct%",
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Medium,
                            style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                            color = palette.warning,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
        BubbleFooterRow(reactions, timeText, isSelf, deliveryState, palette, onReact)
    }
}
