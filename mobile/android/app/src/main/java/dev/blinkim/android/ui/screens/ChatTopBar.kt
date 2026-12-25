package dev.blinkim.android.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.ui.components.GlassCircleIconButton
import dev.blinkim.android.ui.components.PresenceDot
import dev.blinkim.android.ui.components.subtleBorder
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import uniffi.blink_ffi.FfiConversationSummary

@Composable
internal fun ChatDetailTopBar(
    state: BlinkUiState,
    conv: FfiConversationSummary?,
    isSelfCluster: Boolean,
    isGroup: Boolean,
    subtitleMeta: String,
    showActions: Boolean,
    onShowActionsChange: (Boolean) -> Unit,
    searchOpen: Boolean,
    searchQuery: String,
    matchIndices: List<Int>,
    matchCursor: Int,
    onBack: () -> Unit,
    onToggleSearch: () -> Unit,
    onCloseSearch: () -> Unit,
    onSearchQueryChange: (String) -> Unit,
    onPrevMatch: () -> Unit,
    onNextMatch: () -> Unit,
    onInviteDevices: () -> Unit,
    onOpenGroupMembers: () -> Unit,
    onTogglePin: (FfiConversationSummary, Boolean) -> Unit,
    onOpenSecuritySheet: () -> Unit,
    onJumpToLatest: () -> Unit,
    onDeleteConversation: (FfiConversationSummary) -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    // Borderless Mist Glass Top Bar
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .statusBarsPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 12.dp, end = 14.dp, top = 10.dp, bottom = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            GlassCircleIconButton(
                onClick = onBack,
                icon = BlinkIcons.ArrowLeft,
                contentDescription = strings.actionBack,
                size = 36.dp,
                iconSize = 18.dp,
                containerColor = palette.controlTrack,
                contentColor = palette.onSurface,
                borderColor = Color.Transparent,
            )

            // 36dp peer avatar with online indicator
            Box(modifier = Modifier.size(36.dp)) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .clip(CircleShape)
                        .background(
                            if (isGroup) palette.controlTrack else palette.tintSoft,
                        )
                        .border(0.5.dp, palette.glassBorder, CircleShape),
                    contentAlignment = Alignment.Center,
                ) {
                    when {
                        isSelfCluster -> Icon(
                            imageVector = BlinkIcons.Bookmark,
                            contentDescription = null,
                            tint = palette.primary,
                            modifier = Modifier.size(18.dp),
                        )
                        isGroup -> Icon(
                            imageVector = BlinkIcons.Users,
                            contentDescription = null,
                            tint = palette.onSurfaceVariant,
                            modifier = Modifier.size(18.dp),
                        )
                        else -> Text(
                            text = (conv?.title ?: "B").take(1).uppercase(),
                            color = palette.primary,
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 14.sp,
                        )
                    }
                }
                if (conv != null && state.isPeerOnline(conv.convId)) {
                    PresenceDot(8.dp)
                }
            }

            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(1.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(
                        text = conv?.title ?: strings.navMessages,
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    Icon(
                        imageVector = BlinkIcons.ShieldCheck,
                        contentDescription = null,
                        tint = palette.success,
                        modifier = Modifier.size(14.dp),
                    )
                }
                Text(
                    text = subtitleMeta,
                    fontSize = 11.sp,
                    style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                    color = palette.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            GlassCircleIconButton(
                onClick = {
                    onToggleSearch()
                    if (!searchOpen) onSearchQueryChange("")
                },
                icon = BlinkIcons.Search,
                contentDescription = strings.searchInChatPlaceholder,
                size = 36.dp,
                iconSize = 18.dp,
                containerColor = if (searchOpen) palette.tintSoft else palette.controlTrack,
                contentColor = if (searchOpen) palette.primary else palette.onSurface,
                borderColor = Color.Transparent,
            )

            Box {
                GlassCircleIconButton(
                    onClick = { onShowActionsChange(true) },
                    icon = BlinkIcons.Ellipsis,
                    contentDescription = strings.conversationActions,
                    size = 36.dp,
                    iconSize = 18.dp,
                    containerColor = if (showActions) palette.tintSoft else palette.controlTrack,
                    contentColor = if (showActions) palette.primary else palette.onSurface,
                    borderColor = Color.Transparent,
                )
                DropdownMenu(
                    expanded = showActions,
                    onDismissRequest = { onShowActionsChange(false) },
                    shape = RoundedCornerShape(16.dp),
                    tonalElevation = 0.dp,
                    shadowElevation = 10.dp,
                    containerColor = palette.surfaceHigh,
                    border = BorderStroke(0.5.dp, palette.outlineVariant),
                ) {
                    if (isGroup) {
                        DropdownMenuItem(
                            text = { Text(strings.inviteDevices) },
                            leadingIcon = { Icon(BlinkIcons.UserPlus, null, tint = palette.primary) },
                            onClick = {
                                onShowActionsChange(false)
                                onInviteDevices()
                            },
                        )
                        DropdownMenuItem(
                            text = { Text(strings.dialogGroupMembersTitle) },
                            leadingIcon = { Icon(BlinkIcons.Users, null, tint = palette.primary) },
                            onClick = {
                                onShowActionsChange(false)
                                onOpenGroupMembers()
                            },
                        )
                    }
                    if (conv != null && !isSelfCluster) {
                        DropdownMenuItem(
                            text = {
                                Text(if (conv.pinned) strings.actionUnpinConversation else strings.actionPinConversation)
                            },
                            leadingIcon = { Icon(BlinkIcons.Pin, null, tint = palette.primary) },
                            onClick = {
                                onShowActionsChange(false)
                                onTogglePin(conv, !conv.pinned)
                            },
                        )
                    }
                    DropdownMenuItem(
                        text = { Text(strings.securitySheetTitle) },
                        leadingIcon = { Icon(BlinkIcons.Lock, null, tint = palette.primary) },
                        onClick = {
                            onShowActionsChange(false)
                            onOpenSecuritySheet()
                        },
                    )
                    if (state.messages.isNotEmpty()) {
                        DropdownMenuItem(
                            text = { Text(strings.jumpToLatest) },
                            leadingIcon = { Icon(BlinkIcons.ArrowDown, null, tint = palette.primary) },
                            onClick = {
                                onShowActionsChange(false)
                                onJumpToLatest()
                            },
                        )
                    }
                    if (conv != null && !isSelfCluster) {
                        HorizontalDivider(color = palette.outlineVariant)
                        DropdownMenuItem(
                            text = { Text(strings.actionDeleteConversation, color = palette.error) },
                            leadingIcon = { Icon(BlinkIcons.Trash2, null, tint = palette.error) },
                            onClick = {
                                onShowActionsChange(false)
                                onDeleteConversation(conv)
                            },
                        )
                    }
                }
            }
        }
        if (searchOpen) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 12.dp, end = 12.dp, bottom = 10.dp)
                    .height(40.dp)
                    .clip(CircleShape)
                    .background(palette.surfaceContainer.copy(alpha = 0.9f))
                    .border(0.5.dp, palette.subtleBorder(), CircleShape)
                    .padding(start = 12.dp, end = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Icon(
                    BlinkIcons.Search,
                    contentDescription = null,
                    tint = palette.onSurfaceVariant,
                    modifier = Modifier.size(16.dp),
                )
                Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                    if (searchQuery.isEmpty()) {
                        Text(
                            text = strings.searchInChatPlaceholder,
                            style = MaterialTheme.typography.bodyMedium,
                            color = palette.onSurfaceVariant.copy(alpha = 0.72f),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    BasicTextField(
                        value = searchQuery,
                        onValueChange = { onSearchQueryChange(it) },
                        singleLine = true,
                        textStyle = MaterialTheme.typography.bodyMedium.copy(color = palette.onSurface),
                        cursorBrush = SolidColor(palette.primary),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                if (searchQuery.isNotBlank()) {
                    val counterText = if (matchIndices.isEmpty()) {
                        strings.searchNoMatches
                    } else {
                        "${matchCursor.coerceIn(0, matchIndices.lastIndex) + 1}/${matchIndices.size}"
                    }
                    Text(
                        text = counterText,
                        fontSize = 11.sp,
                        style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                        color = palette.onSurfaceVariant,
                    )
                }
                val hasMatches = matchIndices.isNotEmpty()
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    GlassCircleIconButton(
                        onClick = onPrevMatch,
                        icon = BlinkIcons.ArrowUp,
                        contentDescription = strings.actionPrevMatch,
                        enabled = hasMatches,
                        size = 28.dp,
                        iconSize = 15.dp,
                        containerColor = Color.Transparent,
                        contentColor = if (hasMatches) palette.onSurface else palette.onSurfaceVariant.copy(alpha = 0.4f),
                        borderColor = Color.Transparent,
                    )
                    GlassCircleIconButton(
                        onClick = onNextMatch,
                        icon = BlinkIcons.ArrowDown,
                        contentDescription = strings.actionNextMatch,
                        enabled = hasMatches,
                        size = 28.dp,
                        iconSize = 15.dp,
                        containerColor = Color.Transparent,
                        contentColor = if (hasMatches) palette.onSurface else palette.onSurfaceVariant.copy(alpha = 0.4f),
                        borderColor = Color.Transparent,
                    )
                    GlassCircleIconButton(
                        onClick = {
                            onCloseSearch()
                            onSearchQueryChange("")
                        },
                        icon = BlinkIcons.X,
                        contentDescription = strings.actionClose,
                        size = 28.dp,
                        iconSize = 15.dp,
                        containerColor = Color.Transparent,
                        contentColor = palette.onSurfaceVariant,
                        borderColor = Color.Transparent,
                    )
                }
            }
        }
    }
}
