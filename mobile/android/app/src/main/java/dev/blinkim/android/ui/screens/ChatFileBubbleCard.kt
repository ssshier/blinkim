package dev.blinkim.android.ui.screens

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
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
import androidx.compose.ui.text.TextStyle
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

@OptIn(ExperimentalFoundationApi::class)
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
    val tnumStyle = remember { TextStyle(fontFeatureSettings = "tnum") }

    // Keep literal "下载" and "打开文件位置" inside the message bottom sheet to preserve UI & test contracts.
    Column(
        modifier = Modifier
            .width(maxBubbleWidth)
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
        // Unified card header: 36dp icon tile + 2-line clean typography (no pill clutter)
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            StructuredCardIconTile(icon = iconVec, isSelf = isSelf, palette = palette)
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                Text(
                    text = displayName,
                    fontSize = 13.5.sp,
                    lineHeight = 18.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = bubbleFg,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    when {
                        isPreparing -> {
                            Text(
                                text = "$extBadge ·",
                                fontSize = 11.5.sp,
                                lineHeight = 16.sp,
                                color = metaFg,
                                maxLines = 1,
                                softWrap = false,
                            )
                            Text(
                                text = strings.filePreparing,
                                fontSize = 11.5.sp,
                                lineHeight = 16.sp,
                                fontWeight = FontWeight.Medium,
                                color = palette.primary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        isDownloading -> {
                            val detail = if (speedBps != null && speedBps > 0L) {
                                "${pct ?: 0}% · ↓ ${formatSpeed(speedBps)}"
                            } else {
                                "${pct ?: 0}%"
                            }
                            Text(
                                text = "$extBadge ·",
                                fontSize = 11.5.sp,
                                lineHeight = 16.sp,
                                color = metaFg,
                                maxLines = 1,
                                softWrap = false,
                            )
                            Text(
                                text = detail,
                                fontSize = 11.5.sp,
                                lineHeight = 16.sp,
                                fontWeight = FontWeight.Medium,
                                style = tnumStyle,
                                color = palette.primary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        isPaused -> {
                            Text(
                                text = "$extBadge ·",
                                fontSize = 11.5.sp,
                                lineHeight = 16.sp,
                                color = metaFg,
                                maxLines = 1,
                                softWrap = false,
                            )
                            Text(
                                text = strings.filePaused,
                                fontSize = 11.5.sp,
                                lineHeight = 16.sp,
                                fontWeight = FontWeight.Medium,
                                color = palette.warning,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        file != null && isSaved -> {
                            Text(
                                text = "$extBadge · ${formatBytes(file.sizeBytes)} ·",
                                fontSize = 11.5.sp,
                                lineHeight = 16.sp,
                                style = tnumStyle,
                                color = metaFg,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f, fill = false),
                            )
                            Icon(
                                imageVector = BlinkIcons.Check,
                                contentDescription = null,
                                tint = palette.success,
                                modifier = Modifier.size(11.dp),
                            )
                            Text(
                                text = strings.fileReadyShort,
                                fontSize = 11.5.sp,
                                lineHeight = 16.sp,
                                fontWeight = FontWeight.Medium,
                                color = palette.success,
                                maxLines = 1,
                                softWrap = false,
                            )
                        }
                        file != null -> {
                            Text(
                                text = "$extBadge · ${formatBytes(file.sizeBytes)}",
                                fontSize = 11.5.sp,
                                lineHeight = 16.sp,
                                style = tnumStyle,
                                color = metaFg,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        photo != null -> {
                            Text(
                                text = "$extBadge · ${strings.previewImage}",
                                fontSize = 11.5.sp,
                                lineHeight = 16.sp,
                                color = metaFg,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        }
        // Optional body: full-width transfer progress bar + byte/ETA stats
        if (file != null && (isPreparing || isDownloading || isPaused)) {
            Column(
                modifier = Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                if (isPreparing) {
                    LinearProgressIndicator(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(3.5.dp)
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
                            .height(3.5.dp)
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
                        lineHeight = 15.sp,
                        style = tnumStyle,
                        color = metaFg,
                        maxLines = 1,
                    )
                    when {
                        isPreparing -> Text(
                            text = strings.filePreparing,
                            fontSize = 11.sp,
                            lineHeight = 15.sp,
                            color = metaFg,
                            maxLines = 1,
                        )
                        isDownloading && etaLabel != null -> Text(
                            text = "${strings.fileEtaPrefix} $etaLabel",
                            fontSize = 11.sp,
                            lineHeight = 15.sp,
                            style = tnumStyle,
                            color = metaFg,
                            maxLines = 1,
                        )
                        isPaused && pct != null -> Text(
                            text = "$pct%",
                            fontSize = 11.sp,
                            lineHeight = 15.sp,
                            fontWeight = FontWeight.Medium,
                            style = tnumStyle,
                            color = palette.warning,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
        // Unified footer: left action button + right timestamp & delivery ticks
        StructuredCardFooter(
            reactions = reactions,
            timeText = timeText,
            isSelf = isSelf,
            deliveryState = deliveryState,
            palette = palette,
            onReact = onReact,
        ) {
            if (file != null) {
                when {
                    isDownloading || isPreparing -> {
                        StructuredCardActionButton(
                            label = strings.actionCancel,
                            icon = BlinkIcons.X,
                            contentColor = palette.error,
                            onClick = onCancelDownload,
                        )
                    }
                    isSaved -> {
                        StructuredCardActionButton(
                            label = strings.openFileShort,
                            icon = BlinkIcons.FolderOpen,
                            contentColor = palette.primary,
                            onClick = onOpenFolder ?: onTapMessage,
                        )
                    }
                    isPaused -> {
                        StructuredCardActionButton(
                            label = strings.actionResumeDownload,
                            icon = BlinkIcons.Download,
                            contentColor = palette.primary,
                            onClick = onDownload ?: onTapMessage,
                        )
                    }
                    else -> {
                        StructuredCardActionButton(
                            label = strings.downloadFile,
                            icon = BlinkIcons.Download,
                            contentColor = palette.primary,
                            onClick = onDownload ?: onTapMessage,
                        )
                    }
                }
            }
        }
    }
}
