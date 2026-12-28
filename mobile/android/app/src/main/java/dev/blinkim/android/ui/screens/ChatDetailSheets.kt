package dev.blinkim.android.ui.screens

import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.formatBytes
import dev.blinkim.android.formatHlcTime
import dev.blinkim.android.toHexPrefix
import dev.blinkim.android.ui.components.GlassCircleIconButton
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import uniffi.blink_ffi.FfiMessageView

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ChatDetailSheets(
    state: BlinkUiState,
    actionSheetMessage: FfiMessageView?,
    selectCopyMessage: FfiMessageView?,
    onDismissActionSheet: () -> Unit,
    onSetSelectCopyMessage: (FfiMessageView?) -> Unit,
    onReact: (ByteArray, String) -> Unit,
    onDownloadFile: (FfiMessageView) -> Unit,
    onOpenLocation: (Uri) -> Unit,
    onCopyText: (String) -> Unit,
    onReply: (FfiMessageView?) -> Unit,
    onForward: (ByteArray) -> Unit,
    onRecall: (ByteArray) -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    // Image messages expose the same actions on long press.
    actionSheetMessage?.let { selected ->
        val msg = state.messages.firstOrNull { it.msgId.contentEquals(selected.msgId) && !it.isRecalled }
        if (msg == null) {
            LaunchedEffect(selected) { onDismissActionSheet() }
            return@let
        }
        val isSelf = msg.senderId.contentEquals(state.selfDeviceId)
        val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
        ModalBottomSheet(
            onDismissRequest = { onDismissActionSheet() },
            sheetState = sheetState,
            shape = RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp),
            containerColor = palette.background,
            tonalElevation = 0.dp,
            dragHandle = {
                Box(
                    modifier = Modifier
                        .padding(top = 10.dp, bottom = 6.dp)
                        .size(width = 36.dp, height = 4.dp)
                        .clip(CircleShape)
                        .background(palette.outline),
                )
            },
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 18.dp, vertical = 6.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                // Fluent 2D Emoji Reactions Bar (6 quick + expandable Top 50 grid)
                var showAllReactions by remember(msg.msgId.contentHashCode()) { mutableStateOf(false) }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(CircleShape)
                        .background(palette.surfaceHigh)
                        .border(0.5.dp, palette.outlineVariant, CircleShape)
                        .padding(horizontal = 8.dp, vertical = 6.dp),
                    horizontalArrangement = Arrangement.SpaceEvenly,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    QUICK_REACTION_EMOJIS.forEach { emoji ->
                        Box(
                            modifier = Modifier
                                .size(38.dp)
                                .clip(CircleShape)
                                .clickable {
                                    onReact(msg.msgId, emoji)
                                    onDismissActionSheet()
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            FluentEmojiIcon(emoji = emoji, size = 24.dp, fallbackFontSize = 20.sp)
                        }
                    }
                    Box(
                        modifier = Modifier
                            .size(34.dp)
                            .clip(CircleShape)
                            .background(if (showAllReactions) palette.tintSoft else palette.controlTrack)
                            .clickable { showAllReactions = !showAllReactions },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = if (showAllReactions) BlinkIcons.X else BlinkIcons.Plus,
                            contentDescription = null,
                            tint = if (showAllReactions) palette.primary else palette.onSurfaceVariant,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
                if (showAllReactions) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(16.dp))
                            .background(palette.surfaceHigh)
                            .border(0.5.dp, palette.outlineVariant, RoundedCornerShape(16.dp))
                            .padding(horizontal = 8.dp, vertical = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        FLUENT_2D_REACTIONS.chunked(7).forEach { row ->
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceEvenly,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                row.forEach { item ->
                                    Box(
                                        modifier = Modifier
                                            .size(38.dp)
                                            .clip(RoundedCornerShape(10.dp))
                                            .clickable {
                                                onReact(msg.msgId, item.emoji)
                                                onDismissActionSheet()
                                            },
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        FluentEmojiIcon(
                                            emoji = item.emoji,
                                            size = 26.dp,
                                            contentDescription = item.labelEn,
                                            fallbackFontSize = 20.sp,
                                        )
                                    }
                                }
                                repeat(7 - row.size) { Spacer(Modifier.size(38.dp)) }
                            }
                        }
                    }
                }

                // Compact Message Preview
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(16.dp))
                        .background(palette.surfaceHigh)
                        .border(0.5.dp, palette.outlineVariant, RoundedCornerShape(16.dp))
                        .padding(horizontal = 14.dp, vertical = 11.dp),
                    verticalArrangement = Arrangement.spacedBy(3.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = formatSenderInline(
                                resolveSenderName(state, msg.senderId, isSelf),
                                msg.senderFingerprint,
                            ),
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = palette.primary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        Text(
                            text = formatHlcTime(msg.hlcTs),
                            fontSize = 11.sp,
                            style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                            color = palette.onSurfaceVariant,
                        )
                    }
                    Text(
                        text = msg.file?.let { "${it.fileName} · ${formatBytes(it.sizeBytes)}" } ?: msg.plainText,
                        style = MaterialTheme.typography.bodyMedium,
                        color = palette.onSurface,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                // Action Items Group
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(16.dp))
                        .background(palette.surfaceHigh)
                        .border(0.5.dp, palette.outlineVariant, RoundedCornerShape(16.dp)),
                ) {
                    msg.file?.let { file ->
                        val key = file.blake3Hash.toHexPrefix(32)
                        val busy = key in state.downloading
                        val folder = state.fileLocations[msg.msgId.toHexPrefix(16)]
                        BottomSheetActionRow(
                            icon = BlinkIcons.Download,
                            label = when {
                                busy -> strings.downloading
                                folder != null -> strings.downloadAgain
                                else -> strings.downloadFile
                            },
                            tint = if (busy) palette.onSurfaceVariant else palette.primary,
                            enabled = !busy,
                            onClick = {
                                onDismissActionSheet()
                                onDownloadFile(msg)
                            },
                        )
                        HorizontalDivider(color = palette.outlineVariant)
                        BottomSheetActionRow(
                            icon = BlinkIcons.FolderOpen,
                            label = strings.openFileLocation,
                            tint = if (folder == null) palette.onSurfaceVariant.copy(alpha = 0.55f) else palette.onSurface,
                            enabled = folder != null,
                            onClick = {
                                onDismissActionSheet()
                                folder?.let(onOpenLocation)
                            },
                        )
                        HorizontalDivider(color = palette.outlineVariant)
                    }
                    BottomSheetActionRow(
                        icon = BlinkIcons.Copy,
                        label = strings.actionCopyMsg,
                        tint = palette.onSurface,
                        onClick = {
                            onCopyText(msg.plainText)
                            onDismissActionSheet()
                        },
                    )
                    HorizontalDivider(color = palette.outlineVariant)
                    BottomSheetActionRow(
                        icon = BlinkIcons.TextSelect,
                        label = strings.actionSelectCopy,
                        tint = palette.onSurface,
                        onClick = {
                            onDismissActionSheet()
                            onSetSelectCopyMessage(msg)
                        },
                    )
                    HorizontalDivider(color = palette.outlineVariant)
                    BottomSheetActionRow(
                        icon = BlinkIcons.Reply,
                        label = strings.actionReply,
                        tint = palette.onSurface,
                        onClick = {
                            onReply(msg)
                            onDismissActionSheet()
                        },
                    )
                    HorizontalDivider(color = palette.outlineVariant)
                    BottomSheetActionRow(
                        icon = BlinkIcons.Forward,
                        label = strings.actionForward,
                        tint = palette.onSurface,
                        onClick = {
                            onForward(msg.msgId)
                            onDismissActionSheet()
                        },
                    )
                    if (isSelf) {
                        HorizontalDivider(color = palette.outlineVariant)
                        BottomSheetActionRow(
                            icon = BlinkIcons.Trash2,
                            label = strings.actionRecall,
                            tint = palette.error,
                            onClick = {
                                onRecall(msg.msgId)
                                onDismissActionSheet()
                            },
                        )
                    }
                }

                Spacer(Modifier.height(6.dp))
            }
        }
    }

    // Free Text Selection & Copy Bottom Sheet (supports dragging native selection handles)
    selectCopyMessage?.let { msg ->
        val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
        ModalBottomSheet(
            onDismissRequest = { onSetSelectCopyMessage(null) },
            sheetState = sheetState,
            shape = RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp),
            containerColor = palette.background,
            tonalElevation = 0.dp,
            dragHandle = {
                Box(
                    modifier = Modifier
                        .padding(top = 10.dp, bottom = 6.dp)
                        .size(width = 36.dp, height = 4.dp)
                        .clip(CircleShape)
                        .background(palette.outline),
                )
            },
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .padding(horizontal = 20.dp, vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = strings.selectCopyTitle,
                        fontSize = 17.sp,
                        fontWeight = FontWeight.Bold,
                        color = palette.onSurface,
                    )
                    GlassCircleIconButton(
                        onClick = { onSetSelectCopyMessage(null) },
                        icon = BlinkIcons.X,
                        contentDescription = strings.actionClose,
                        size = 36.dp,
                        iconSize = 18.dp,
                        containerColor = palette.controlTrack,
                        contentColor = palette.onSurfaceVariant,
                        borderColor = Color.Transparent,
                    )
                }

                Text(
                    text = strings.selectCopyHint,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.onSurfaceVariant,
                )

                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f, fill = false)
                        .clip(RoundedCornerShape(16.dp))
                        .background(palette.surfaceHigh)
                        .border(0.5.dp, palette.outlineVariant, RoundedCornerShape(16.dp))
                        .padding(14.dp)
                        .verticalScroll(rememberScrollState()),
                ) {
                    SelectionContainer {
                        Text(
                            text = msg.plainText,
                            style = MaterialTheme.typography.bodyLarge.copy(lineHeight = 24.sp),
                            color = palette.onSurface,
                        )
                    }
                }

                Button(
                    onClick = {
                        onCopyText(msg.plainText)
                        onSetSelectCopyMessage(null)
                    },
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.primary,
                        contentColor = palette.onPrimary,
                    ),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Icon(
                        imageVector = BlinkIcons.Copy,
                        contentDescription = null,
                        modifier = Modifier.size(18.dp),
                    )
                    Spacer(Modifier.width(6.dp))
                    Text(strings.actionCopyAll)
                }

                Spacer(Modifier.height(6.dp))
            }
        }
    }
}
