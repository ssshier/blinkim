package dev.blinkim.android.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.ClipboardFilter
import dev.blinkim.android.formatTimestamp
import dev.blinkim.android.toHexPrefix
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.GlassCircleIconButton
import dev.blinkim.android.ui.components.GlassFilterChip
import dev.blinkim.android.ui.components.GlassSearchBar
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import uniffi.blink_ffi.FfiClipboardItemRecord
import uniffi.blink_ffi.FfiClipboardContentType

@Composable
fun ClipboardScreen(
    state: BlinkUiState,
    onBack: () -> Unit,
    onSearchQueryChange: (String) -> Unit,
    onFilterChange: (ClipboardFilter) -> Unit,
    onToggleAutoSync: (Boolean) -> Unit,
    onPushClipboard: () -> Unit,
    onCopyItem: (ByteArray?, String) -> Unit,
    onForwardToChat: (String) -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

    val filteredItems = remember(state.clipboardItems, state.clipFilter, state.clipSearchQuery) {
        val q = state.clipSearchQuery.trim().lowercase()
        state.clipboardItems.filter { item ->
            val isFileRef = item.contentType == FfiClipboardContentType.FILE_REF
            val matchesFilter = when (state.clipFilter) {
                ClipboardFilter.ALL -> true
                ClipboardFilter.TEXT -> !isFileRef
                ClipboardFilter.FILES -> isFileRef
            }
            val matchesQuery = q.isEmpty() ||
                item.previewText.lowercase().contains(q) ||
                item.sourceFingerprint.lowercase().contains(q)
            matchesFilter && matchesQuery
        }
    }

    val navBottomPadding = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()

    Column(modifier = Modifier.fillMaxSize()) {
        ToolboxDetailHeader(
            title = strings.clipTitle,
            badgeText = strings.clipClusterBadge,
            onBack = onBack,
            actions = {
                GlassCircleIconButton(
                    onClick = onPushClipboard,
                    icon = BlinkIcons.ClipboardPaste,
                    contentDescription = strings.actionPushClip,
                    size = 36.dp,
                    iconSize = 18.dp,
                    containerColor = palette.tintSoft,
                    contentColor = palette.primary,
                    borderColor = Color.Transparent,
                )
            },
        )

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 16.dp,
                end = 16.dp,
                top = 12.dp,
                bottom = navBottomPadding + 24.dp,
            ),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            item(key = "clip_search") {
                GlassSearchBar(
                    query = state.clipSearchQuery,
                    onQueryChange = onSearchQueryChange,
                    placeholder = strings.clipSearchPlaceholder,
                )
            }

            item(key = "clip_filters") {
                LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    item {
                        GlassFilterChip(
                            label = strings.clipFilterAll,
                            selected = state.clipFilter == ClipboardFilter.ALL,
                            onClick = { onFilterChange(ClipboardFilter.ALL) },
                        )
                    }
                    item {
                        GlassFilterChip(
                            label = strings.clipFilterText,
                            selected = state.clipFilter == ClipboardFilter.TEXT,
                            onClick = { onFilterChange(ClipboardFilter.TEXT) },
                        )
                    }
                    item {
                        GlassFilterChip(
                            label = strings.clipFilterFiles,
                            selected = state.clipFilter == ClipboardFilter.FILES,
                            onClick = { onFilterChange(ClipboardFilter.FILES) },
                        )
                    }
                }
            }

            // Foreground Auto-Sync Toggle Banner (matching reference _2)
            item(key = "clip_auto_sync_banner") {
                GlassCard(
                    modifier = Modifier.fillMaxWidth(),
                    cornerRadius = 16.dp,
                    contentPadding = 14.dp,
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(38.dp)
                                .clip(RoundedCornerShape(11.dp))
                                .background(palette.tintSoft),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = BlinkIcons.RefreshCw,
                                contentDescription = null,
                                tint = palette.primary,
                                modifier = Modifier.size(20.dp),
                            )
                        }
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = strings.clipAutoTitle,
                                style = MaterialTheme.typography.titleSmall,
                                color = palette.onSurface,
                            )
                            Text(
                                text = strings.clipAutoDesc,
                                style = MaterialTheme.typography.bodySmall,
                                color = palette.onSurfaceVariant,
                            )
                        }
                        Switch(
                            checked = state.autoClipboardSync,
                            onCheckedChange = onToggleAutoSync,
                            colors = SwitchDefaults.colors(
                                checkedThumbColor = palette.onPrimary,
                                checkedTrackColor = palette.primary,
                            ),
                        )
                    }
                }
            }

            if (filteredItems.isEmpty()) {
                item(key = "clip_empty") {
                    GlassCard(
                        modifier = Modifier.fillMaxWidth(),
                        contentPadding = 22.dp,
                    ) {
                        Text(
                            text = strings.clipEmptyTitle,
                            style = MaterialTheme.typography.titleMedium,
                            color = palette.onSurface,
                        )
                        Spacer(Modifier.height(6.dp))
                        Text(
                            text = strings.clipEmptyDesc,
                            style = MaterialTheme.typography.bodyMedium,
                            color = palette.onSurfaceVariant,
                        )
                    }
                }
            } else {
                items(filteredItems, key = { it.itemId.toHexPrefix(8) }) { item ->
                    val sourceName = remember(item.sourceFingerprint, state.devices, state.selfFingerprint, state.deviceName) {
                        if (item.sourceFingerprint == state.selfFingerprint) {
                            state.deviceName.ifBlank { item.sourceFingerprint }
                        } else {
                            state.devices.firstOrNull { it.shortFingerprint == item.sourceFingerprint }?.nickname
                                ?.takeIf { it.isNotBlank() }
                                ?: item.sourceFingerprint
                        }
                    }
                    ClipboardSnapshotCard(
                        item = item,
                        sourceLabel = sourceName,
                        onCopy = { onCopyItem(item.blake3Hash, item.previewText) },
                        onForward = { onForwardToChat(item.previewText) },
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ClipboardSnapshotCard(
    item: FfiClipboardItemRecord,
    sourceLabel: String,
    onCopy: () -> Unit,
    onForward: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val isFileRef = item.contentType == FfiClipboardContentType.FILE_REF
    val timeLabel = formatTimestamp(item.createdAt)

    GlassCard(
        modifier = Modifier.fillMaxWidth(),
        cornerRadius = 16.dp,
        contentPadding = 12.dp,
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(26.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(palette.tintSoft),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = if (isFileRef) BlinkIcons.FileText else BlinkIcons.Code,
                    contentDescription = null,
                    tint = palette.primary,
                    modifier = Modifier.size(14.dp),
                )
            }
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = sourceLabel,
                    fontSize = 12.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = palette.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    if (timeLabel.isNotEmpty()) {
                        Text(
                            text = timeLabel,
                            fontSize = 10.5.sp,
                            style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                            color = palette.onSurfaceVariant,
                            modifier = Modifier.align(Alignment.CenterVertically),
                        )
                    }
                    if (!isFileRef && item.previewText.isNotBlank()) {
                        val meta = remember(item.previewText, strings.clipMetaLines, strings.clipMetaChars) {
                            formatClipMeta(item.previewText, strings.clipMetaLines, strings.clipMetaChars)
                        }
                        Text(
                            text = meta,
                            fontSize = 10.5.sp,
                            style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                            color = palette.onSurfaceVariant,
                            modifier = Modifier.align(Alignment.CenterVertically),
                        )
                    }
                    if (!isFileRef && item.previewText.toByteArray(Charsets.UTF_8).size >= 64 * 1024 - 4) {
                        Box(
                            modifier = Modifier
                                .align(Alignment.CenterVertically)
                                .clip(CircleShape)
                                .background(palette.badgeBg(palette.success))
                                .padding(horizontal = 6.dp, vertical = 1.dp),
                        ) {
                            Text(
                                text = strings.clipFullBlob,
                                fontSize = 10.5.sp,
                                fontWeight = FontWeight.Medium,
                                color = palette.success,
                                maxLines = 1,
                            )
                        }
                    }
                }
            }
            GlassCircleIconButton(
                onClick = onCopy,
                icon = BlinkIcons.Copy,
                contentDescription = strings.actionWriteClip,
                size = 32.dp,
                iconSize = 15.dp,
            )
            GlassCircleIconButton(
                onClick = onForward,
                icon = BlinkIcons.Forward,
                contentDescription = strings.actionForwardChat,
                size = 32.dp,
                iconSize = 15.dp,
            )
        }

        Spacer(Modifier.height(8.dp))

        val (lineCount, charCount) = remember(item.previewText) { clipTextStats(item.previewText) }
        val isLong = !isFileRef && (lineCount > CLIP_COLLAPSE_LINES || charCount > CLIP_COLLAPSE_CHARS)
        val itemKey = item.itemId.toHexPrefix(16)
        var expanded by remember(itemKey) { mutableStateOf(false) }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(12.dp))
                .background(palette.controlTrack)
                .border(0.5.dp, palette.outlineVariant, RoundedCornerShape(12.dp))
                .padding(horizontal = 10.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(
                text = item.previewText,
                fontSize = 12.5.sp,
                lineHeight = 19.sp,
                fontFamily = FontFamily.Monospace,
                color = palette.onSurface,
                maxLines = if (isLong && !expanded) CLIP_COLLAPSE_LINES else Int.MAX_VALUE,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(onClick = onCopy),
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
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Medium,
                        color = palette.primary,
                    )
                }
            }
        }
    }
}
