package dev.blinkim.android.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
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
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.IntrinsicMeasurable
import androidx.compose.ui.layout.IntrinsicMeasureScope
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.MeasurePolicy
import androidx.compose.ui.layout.MeasureResult
import androidx.compose.ui.layout.MeasureScope
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.ConversationType
import dev.blinkim.android.findMatchingMessageIndices
import dev.blinkim.android.formatBytes
import dev.blinkim.android.formatHlcTime
import dev.blinkim.android.formatSpeed
import dev.blinkim.android.toHexPrefix
import kotlin.math.ceil
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.GlassCircleIconButton
import dev.blinkim.android.ui.components.PresenceDot
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.components.subtleBorder
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.DshPalette
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import kotlinx.coroutines.launch
import uniffi.blink_ffi.FfiConversationSummary
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiDeliveryState
import uniffi.blink_ffi.FfiMsgType

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChatDetailScreen(
    state: BlinkUiState,
    onBack: () -> Unit,
    onInviteDevices: () -> Unit,
    onDeleteConversation: (FfiConversationSummary) -> Unit,
    onSendText: (String) -> Unit,
    onSendFile: (Uri) -> Unit,
    onDownloadFile: (FfiMessageView) -> Unit,
    onCancelDownload: (ByteArray) -> Unit = {},
    onOpenLocation: (Uri) -> Unit,
    onPushClipboard: () -> Unit,
    onCopyText: (String) -> Unit,
    onReply: (FfiMessageView?) -> Unit,
    onReact: (ByteArray, String) -> Unit,
    onRecall: (ByteArray) -> Unit,
    onDraftChange: (String) -> Unit = {},
    onForward: (ByteArray) -> Unit = {},
    onTogglePin: (FfiConversationSummary, Boolean) -> Unit = { _, _ -> },
    onOpenGroupMembers: () -> Unit = {},
    onTypingChange: (Boolean) -> Unit = {},
    onLoadOlder: () -> Unit = {},
    onSyncKeys: () -> Unit = {},
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val conv = state.activeConversation
    val mentionNames = remember(state.devices, state.deviceName, conv?.title) {
        (state.devices.map { it.nickname } + listOf(state.deviceName, conv?.title.orEmpty()))
            .map { it.trim() }.filter { it.isNotEmpty() }.distinct()
    }
    val convKey = state.activeConvId?.toHexPrefix(state.activeConvId.size).orEmpty()
    val listState = key(convKey) {
        rememberLazyListState(
            initialFirstVisibleItemIndex = state.messages.size,
            initialFirstVisibleItemScrollOffset = 0,
        )
    }
    var inputText by remember(convKey) { mutableStateOf(state.drafts[convKey].orEmpty()) }
    val scope = rememberCoroutineScope()
    var showActions by remember(state.activeConvId) { mutableStateOf(false) }
    var showSecuritySheet by remember { mutableStateOf(false) }
    var previewId by remember(state.activeConvId) { mutableStateOf<ByteArray?>(null) }
    var actionSheetMessage by remember { mutableStateOf<FfiMessageView?>(null) }
    var selectCopyMessage by remember { mutableStateOf<FfiMessageView?>(null) }
    var searchOpen by remember(convKey) { mutableStateOf(false) }
    var searchQuery by remember(convKey) { mutableStateOf("") }
    var matchCursor by remember(convKey) { mutableIntStateOf(0) }
    val matchIndices = remember(state.messages, searchQuery, searchOpen) {
        if (!searchOpen) emptyList()
        else findMatchingMessageIndices(
            state.messages.map { if (it.isRecalled) "" else it.plainText },
            searchQuery,
        )
    }
    val matchSet = remember(matchIndices) { matchIndices.toHashSet() }

    LaunchedEffect(matchIndices) {
        matchCursor = if (matchIndices.isEmpty()) 0 else matchIndices.lastIndex
    }
    LaunchedEffect(searchOpen, matchIndices, matchCursor) {
        if (searchOpen && matchIndices.isNotEmpty()) {
            val idx = matchCursor.coerceIn(0, matchIndices.lastIndex)
            listState.animateScrollToItem(matchIndices[idx] + 1)
        }
    }

    val filePicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.GetContent(),
    ) { uri ->
        if (uri != null) onSendFile(uri)
    }

    // Follow the newest message until the user scrolls up, and keep the viewport anchored
    // when an older page is prepended at index 1 (index 0 stays the hlc_pill header).
    var prevConvKey by remember { mutableStateOf<String?>(null) }
    var prevFirstKey by remember { mutableStateOf<String?>(null) }
    var prevLastKey by remember { mutableStateOf<String?>(null) }
    var prevSize by remember { mutableStateOf(0) }
    var followBottom by remember(convKey) { mutableStateOf(true) }

    val firstMsgKey = state.messages.firstOrNull()?.msgId?.toHexPrefix(16)
    val lastMsgKey = state.messages.lastOrNull()?.msgId?.toHexPrefix(16)
    val lastMsgHlc = state.messages.lastOrNull()?.hlcTs
    LaunchedEffect(convKey, state.messages.size, firstMsgKey, lastMsgKey, lastMsgHlc) {
        val count = state.messages.size
        val isPrepend = convKey == prevConvKey &&
            prevSize > 0 &&
            count > prevSize &&
            lastMsgKey == prevLastKey &&
            firstMsgKey != prevFirstKey
        val isConvSwitch = convKey != prevConvKey || prevSize == 0
        val isAppended = convKey == prevConvKey && count > 0 && lastMsgKey != prevLastKey

        if (!searchOpen && count > 0) {
            if (isPrepend) {
                val added = count - prevSize
                val anchorIndex = (listState.firstVisibleItemIndex + added).coerceAtMost(count)
                listState.scrollToItem(anchorIndex, listState.firstVisibleItemScrollOffset)
                followBottom = false
            } else if (isConvSwitch || (isAppended && followBottom)) {
                if (listState.firstVisibleItemIndex < count || listState.canScrollForward) {
                    listState.scrollToItem(count)
                }
                followBottom = true
            }
        }
        prevConvKey = convKey
        prevFirstKey = firstMsgKey
        prevLastKey = lastMsgKey
        prevSize = count
    }

    LaunchedEffect(convKey, searchOpen) {
        snapshotFlow { Triple(listState.canScrollForward, listState.isScrollInProgress, state.messages.size) }
            .collect { (moreBelow, scrolling, count) ->
                if (searchOpen) {
                    followBottom = false
                } else {
                    if (scrolling || !moreBelow) followBottom = !moreBelow
                    if (followBottom && moreBelow && !scrolling && count > 0) {
                        listState.scrollToItem(count)
                    }
                }
            }
    }

    previewId?.let { id ->
        val image = state.messages.firstOrNull { it.msgId.contentEquals(id) && !it.isRecalled }?.image
        if (image?.localPath != null) {
            key(id) { ChatImagePreview(image, onClose = { previewId = null }) }
            return
        } else {
            LaunchedEffect(id) { previewId = null }
        }
    }

    val isSelfCluster = conv?.convType == ConversationType.SELF_CLUSTER
    val isGroup = conv?.convType == ConversationType.GROUP
    val subtitleMeta = when {
        state.isConversationTyping(conv?.convId) -> strings.statusTyping
        isSelfCluster -> "${state.selfFingerprint} · ${strings.badgeSelfCluster}"
        isGroup -> "Epoch ${conv?.currentEpoch ?: 1u} · ${strings.badgeGroupEpoch}"
        else -> strings.e2eeSession
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .imePadding(),
    ) {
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
                        searchOpen = !searchOpen
                        if (!searchOpen) searchQuery = ""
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
                        onClick = { showActions = true },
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
                        onDismissRequest = { showActions = false },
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
                                    showActions = false
                                    onInviteDevices()
                                },
                            )
                            DropdownMenuItem(
                                text = { Text(strings.dialogGroupMembersTitle) },
                                leadingIcon = { Icon(BlinkIcons.Users, null, tint = palette.primary) },
                                onClick = {
                                    showActions = false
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
                                    showActions = false
                                    onTogglePin(conv, !conv.pinned)
                                },
                            )
                        }
                        DropdownMenuItem(
                            text = { Text(strings.securitySheetTitle) },
                            leadingIcon = { Icon(BlinkIcons.Lock, null, tint = palette.primary) },
                            onClick = {
                                showActions = false
                                showSecuritySheet = true
                            },
                        )
                        if (state.messages.isNotEmpty()) {
                            DropdownMenuItem(
                                text = { Text(strings.jumpToLatest) },
                                leadingIcon = { Icon(BlinkIcons.ArrowDown, null, tint = palette.primary) },
                                onClick = {
                                    showActions = false
                                    scope.launch { listState.animateScrollToItem(state.messages.size) }
                                },
                            )
                        }
                        if (conv != null && !isSelfCluster) {
                            HorizontalDivider(color = palette.outlineVariant)
                            DropdownMenuItem(
                                text = { Text(strings.actionDeleteConversation, color = palette.error) },
                                leadingIcon = { Icon(BlinkIcons.Trash2, null, tint = palette.error) },
                                onClick = {
                                    showActions = false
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
                            onValueChange = { searchQuery = it },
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
                            onClick = {
                                if (hasMatches) {
                                    matchCursor = if (matchCursor > 0) matchCursor - 1 else matchIndices.lastIndex
                                }
                            },
                            icon = BlinkIcons.ArrowUp,
                            contentDescription = null,
                            enabled = hasMatches,
                            size = 28.dp,
                            iconSize = 15.dp,
                            containerColor = Color.Transparent,
                            contentColor = if (hasMatches) palette.onSurface else palette.onSurfaceVariant.copy(alpha = 0.4f),
                            borderColor = Color.Transparent,
                        )
                        GlassCircleIconButton(
                            onClick = {
                                if (hasMatches) {
                                    matchCursor = if (matchCursor < matchIndices.lastIndex) matchCursor + 1 else 0
                                }
                            },
                            icon = BlinkIcons.ArrowDown,
                            contentDescription = null,
                            enabled = hasMatches,
                            size = 28.dp,
                            iconSize = 15.dp,
                            containerColor = Color.Transparent,
                            contentColor = if (hasMatches) palette.onSurface else palette.onSurfaceVariant.copy(alpha = 0.4f),
                            borderColor = Color.Transparent,
                        )
                        GlassCircleIconButton(
                            onClick = {
                                searchOpen = false
                                searchQuery = ""
                            },
                            icon = BlinkIcons.X,
                            contentDescription = null,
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

        val todayKey = remember(state.messages.lastOrNull()?.hlcTs) {
            localDayKey(System.currentTimeMillis())
        }
        val firstDayKey = state.messages.firstOrNull()?.let { localDayKey(hlcMillis(it.hlcTs)) }
        val dateDividers = remember(state.messages, todayKey) {
            val labels = arrayOfNulls<String>(state.messages.size)
            var lastDay: Int? = null
            state.messages.forEachIndexed { idx, item ->
                val ms = hlcMillis(item.hlcTs)
                val day = localDayKey(ms)
                if (day != null) {
                    val show = if (lastDay == null) day != todayKey else day != lastDay
                    if (show) labels[idx] = formatHlcDateLabel(ms)
                    lastDay = day
                }
            }
            labels.toList()
        }

        // Message Stream (keep index 0 as hlc_pill so scrollToItem(state.messages.size) stays exact)
        LazyColumn(
            state = listState,
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth(),
            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(0.dp),
        ) {
            item(key = "hlc_pill") {
                val showLoadOlder = state.hasMoreMessages && !state.isLoadingMessages && state.messages.isNotEmpty()
                val showTodayPill = !state.isLoadingMessages && (state.messages.isEmpty() || firstDayKey == null || firstDayKey == todayKey)
                if (showLoadOlder || showTodayPill) {
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        if (showLoadOlder) {
                            Box(
                                modifier = Modifier
                                    .padding(top = 2.dp, bottom = 8.dp)
                                    .clip(CircleShape)
                                    .background(palette.surface.copy(alpha = 0.85f))
                                    .border(0.5.dp, palette.subtleBorder(), CircleShape)
                                    .clickable(enabled = !state.isLoadingOlderMessages, onClick = onLoadOlder)
                                    .padding(horizontal = 12.dp, vertical = 5.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                if (state.isLoadingOlderMessages) {
                                    CircularProgressIndicator(
                                        modifier = Modifier.size(14.dp),
                                        strokeWidth = 1.8.dp,
                                        color = palette.primary,
                                    )
                                } else {
                                    Text(
                                        text = strings.loadOlderMessages,
                                        fontSize = 11.5.sp,
                                        color = palette.primary,
                                    )
                                }
                            }
                        }
                        if (showTodayPill) {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(top = 2.dp, bottom = 6.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Box(
                                    modifier = Modifier
                                        .clip(CircleShape)
                                        .background(palette.surface.copy(alpha = 0.78f))
                                        .padding(horizontal = 10.dp, vertical = 3.dp),
                                ) {
                                    Text(
                                        text = strings.hlcDivider,
                                        fontSize = 10.5.sp,
                                        fontFamily = FontFamily.Monospace,
                                        color = palette.onSurfaceVariant,
                                    )
                                }
                            }
                        }
                    }
                } else {
                    Spacer(Modifier.height(0.dp))
                }
            }

            if (state.messages.isEmpty() && !state.isLoadingMessages) {
                item(key = "empty_chat") {
                    GlassCard(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 12.dp),
                        contentPadding = 18.dp,
                    ) {
                        Text(
                            text = strings.emptyChat,
                            style = MaterialTheme.typography.bodyMedium,
                            color = palette.onSurfaceVariant,
                        )
                    }
                }
            } else {
                itemsIndexed(state.messages, key = { _, it -> it.msgId.toHexPrefix(16) }) { index, msg ->
                    val prev = state.messages.getOrNull(index - 1)
                    val next = state.messages.getOrNull(index + 1)
                    val groupedWithPrev = prev != null && shouldGroupMessages(prev, msg)
                    val groupedWithNext = next != null && shouldGroupMessages(msg, next)
                    val dateDivider = dateDividers.getOrNull(index)
                    val isSelf = msg.senderId.contentEquals(state.selfDeviceId)
                    val senderName = resolveSenderName(state, msg.senderId, isSelf)
                    val replyMsg = remember(msg.replyToId, state.messages) {
                        msg.replyToId?.let { targetId ->
                            state.messages.firstOrNull { it.msgId.contentEquals(targetId) }
                        }
                    }
                    val replySender = replyMsg?.let { target ->
                        val targetIsSelf = target.senderId.contentEquals(state.selfDeviceId)
                        splitSenderLabel(
                            resolveSenderName(state, target.senderId, targetIsSelf),
                            target.senderFingerprint,
                        ).first
                    }
                    val fileKey = msg.file?.blake3Hash?.toHexPrefix(32)
                    val fileFolder = state.fileLocations[msg.msgId.toHexPrefix(16)]
                    val isSaved = fileFolder != null
                    val topSpacing = when {
                        dateDivider != null || index == 0 -> 4.dp
                        groupedWithPrev -> 3.dp
                        else -> 14.dp
                    }

                    Column(modifier = Modifier.fillMaxWidth()) {
                        if (!dateDivider.isNullOrEmpty()) {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(top = if (index == 0) 2.dp else 14.dp, bottom = 4.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Box(
                                    modifier = Modifier
                                        .clip(CircleShape)
                                        .background(palette.onSurfaceVariant.copy(alpha = 0.14f))
                                        .padding(horizontal = 10.dp, vertical = 2.dp),
                                ) {
                                    Text(
                                        text = dateDivider,
                                        fontSize = 11.sp,
                                        color = palette.onSurfaceVariant,
                                    )
                                }
                            }
                        }

                        if (msg.msgType == MSG_TYPE_SYSTEM && !msg.isRecalled) {
                            val isDecryptFailed = msg.plainText == "[Message could not be decrypted]"
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(top = if (index == 0 || dateDivider != null) 4.dp else 10.dp, bottom = 2.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                if (isDecryptFailed) {
                                    Row(
                                        modifier = Modifier
                                            .clip(CircleShape)
                                            .background(palette.badgeBg(palette.warning))
                                            .border(0.5.dp, palette.warning.copy(alpha = 0.28f), CircleShape)
                                            .padding(horizontal = 12.dp, vertical = 6.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        Icon(
                                            imageVector = BlinkIcons.Shield,
                                            contentDescription = null,
                                            tint = palette.warning,
                                            modifier = Modifier.size(13.dp),
                                        )
                                        Text(
                                            text = strings.msgDecryptFailed,
                                            fontSize = 11.sp,
                                            color = palette.warning,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.weight(1f, fill = false),
                                        )
                                        Row(
                                            modifier = Modifier
                                                .clip(CircleShape)
                                                .background(palette.surfaceHigh.copy(alpha = if (palette.isDark) 0.85f else 0.92f))
                                                .clickable(onClick = onSyncKeys)
                                                .padding(horizontal = 8.dp, vertical = 3.dp),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                                        ) {
                                            Icon(
                                                imageVector = BlinkIcons.RefreshCw,
                                                contentDescription = null,
                                                tint = palette.primary,
                                                modifier = Modifier.size(11.dp),
                                            )
                                            Text(
                                                text = strings.actionSyncKeys,
                                                fontSize = 11.sp,
                                                fontWeight = FontWeight.Medium,
                                                color = palette.primary,
                                                maxLines = 1,
                                                softWrap = false,
                                            )
                                        }
                                    }
                                } else {
                                    Box(
                                        modifier = Modifier
                                            .clip(CircleShape)
                                            .background(palette.surfaceContainer.copy(alpha = 0.72f))
                                            .padding(horizontal = 10.dp, vertical = 3.dp),
                                    ) {
                                        Text(
                                            text = msg.plainText,
                                            fontSize = 11.sp,
                                            color = palette.onSurfaceVariant,
                                        )
                                    }
                                }
                            }
                        } else {
                            val isMatch = index in matchSet
                            val isCurrentMatch = isMatch && matchIndices.getOrNull(matchCursor) == index
                            val highlightModifier = if (isMatch) {
                                Modifier
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(palette.primary.copy(alpha = if (isCurrentMatch) 0.22f else 0.10f))
                            } else {
                                Modifier
                            }
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(top = topSpacing)
                                    .then(highlightModifier),
                            ) {
                                MessageBubbleRow(
                                    msg = msg,
                                    isSelf = isSelf,
                                    replySnippet = replyMsg?.plainText,
                                    onCopyText = onCopyText,
                                    onPreview = { previewId = msg.msgId },
                                    onTapMessage = { actionSheetMessage = msg },
                                    onLongPressMessage = { selectCopyMessage = msg },
                                    downloading = fileKey != null && fileKey in state.downloading,
                                    progress = fileKey?.let { state.transferProgress[it] },
                                    senderName = senderName,
                                    replySender = replySender,
                                    showHeader = !groupedWithPrev,
                                    isGroupEnd = !groupedWithNext,
                                    isSaved = isSaved,
                                    speedBps = fileKey?.let { state.transferSpeed[it] },
                                    replySenderId = replyMsg?.senderId,
                                    replyIsSelf = replyMsg?.senderId?.contentEquals(state.selfDeviceId) == true,
                                    replyImagePath = replyMsg?.takeUnless { it.isRecalled }?.image?.localPath,
                                    mentionNames = mentionNames,
                                    isGroup = isGroup,
                                    onDownload = { onDownloadFile(msg) },
                                    onCancelDownload = msg.file?.blake3Hash?.let { hash -> { onCancelDownload(hash) } },
                                    onOpenFolder = fileFolder?.let { folder -> { onOpenLocation(folder) } },
                                    onReact = { emoji -> onReact(msg.msgId, emoji) },
                                )
                            }
                        }
                    }
                }
            }
        }

        // Reply Banner (if active)
        state.replyTarget?.let { target ->
            val targetLabel = formatSenderInline(
                resolveSenderName(state, target.senderId, target.senderId.contentEquals(state.selfDeviceId)),
                target.senderFingerprint,
            )
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 4.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(palette.glassBrush())
                    .border(0.5.dp, palette.glassBorder, RoundedCornerShape(12.dp))
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Box(
                    modifier = Modifier
                        .width(3.dp)
                        .height(24.dp)
                        .clip(CircleShape)
                        .background(palette.primary),
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "${strings.replyPrefix}$targetLabel",
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = palette.primary,
                    )
                    Text(
                        text = target.plainText,
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                IconButton(
                    onClick = { onReply(null) },
                    modifier = Modifier.size(24.dp),
                ) {
                    Icon(
                        imageVector = BlinkIcons.X,
                        contentDescription = null,
                        tint = palette.onSurfaceVariant,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }
        }

        // Floating Glass Pill Composer
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = 12.dp, vertical = 10.dp),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .shadow(
                        elevation = if (palette.isDark) 12.dp else 8.dp,
                        shape = CircleShape,
                        ambientColor = palette.glassShadow,
                        spotColor = palette.glassShadow,
                    )
                    .clip(CircleShape)
                    .background(palette.glassBarBrush())
                    .border(0.5.dp, palette.glassBorder, CircleShape)
                    .padding(horizontal = 8.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                IconButton(
                    onClick = { filePicker.launch("*/*") },
                    modifier = Modifier.size(36.dp),
                ) {
                    Icon(
                        imageVector = BlinkIcons.Paperclip,
                        contentDescription = null,
                        tint = palette.onSurfaceVariant,
                        modifier = Modifier.size(20.dp),
                    )
                }

                IconButton(
                    onClick = onPushClipboard,
                    modifier = Modifier.size(36.dp),
                ) {
                    Icon(
                        imageVector = BlinkIcons.ClipboardPaste,
                        contentDescription = strings.actionPushClip,
                        tint = palette.onSurfaceVariant,
                        modifier = Modifier.size(20.dp),
                    )
                }

                Box(
                    modifier = Modifier
                        .weight(1f)
                        .padding(horizontal = 4.dp),
                ) {
                    if (inputText.isEmpty()) {
                        Text(
                            text = strings.composerPlaceholder,
                            style = MaterialTheme.typography.bodyMedium,
                            color = palette.onSurfaceVariant.copy(alpha = 0.72f),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    BasicTextField(
                        value = inputText,
                        onValueChange = {
                            inputText = it
                            onDraftChange(it)
                            onTypingChange(it.isNotBlank())
                        },
                        textStyle = MaterialTheme.typography.bodyLarge.copy(color = palette.onSurface),
                        cursorBrush = SolidColor(palette.primary),
                        maxLines = 4,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                val canSend = inputText.isNotBlank()
                Box(
                    modifier = Modifier
                        .size(36.dp)
                        .clip(CircleShape)
                        .background(
                            if (canSend) palette.primary else palette.controlTrack
                        )
                        .clickable(enabled = canSend) {
                            onSendText(inputText)
                            inputText = ""
                            onDraftChange("")
                            onTypingChange(false)
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = BlinkIcons.ArrowUp,
                        contentDescription = null,
                        tint = if (canSend) palette.onPrimary else palette.onSurfaceVariant,
                        modifier = Modifier.size(19.dp),
                    )
                }
            }
        }
    }

    // Image messages expose the same actions on long press.
    actionSheetMessage?.let { selected ->
        val msg = state.messages.firstOrNull { it.msgId.contentEquals(selected.msgId) && !it.isRecalled }
        if (msg == null) {
            LaunchedEffect(selected) { actionSheetMessage = null }
            return@let
        }
        val isSelf = msg.senderId.contentEquals(state.selfDeviceId)
        val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
        ModalBottomSheet(
            onDismissRequest = { actionSheetMessage = null },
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
                // Quick Emoji Reactions Bar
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
                    listOf("👍", "❤️", "😂", "🔥", "🎉", "👏").forEach { emoji ->
                        Box(
                            modifier = Modifier
                                .size(40.dp)
                                .clip(CircleShape)
                                .clickable {
                                    onReact(msg.msgId, emoji)
                                    actionSheetMessage = null
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(text = emoji, fontSize = 20.sp)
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
                                actionSheetMessage = null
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
                                actionSheetMessage = null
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
                            actionSheetMessage = null
                        },
                    )
                    HorizontalDivider(color = palette.outlineVariant)
                    BottomSheetActionRow(
                        icon = BlinkIcons.TextSelect,
                        label = strings.actionSelectCopy,
                        tint = palette.onSurface,
                        onClick = {
                            actionSheetMessage = null
                            selectCopyMessage = msg
                        },
                    )
                    HorizontalDivider(color = palette.outlineVariant)
                    BottomSheetActionRow(
                        icon = BlinkIcons.Reply,
                        label = strings.actionReply,
                        tint = palette.onSurface,
                        onClick = {
                            onReply(msg)
                            actionSheetMessage = null
                        },
                    )
                    HorizontalDivider(color = palette.outlineVariant)
                    BottomSheetActionRow(
                        icon = BlinkIcons.Forward,
                        label = strings.actionForward,
                        tint = palette.onSurface,
                        onClick = {
                            onForward(msg.msgId)
                            actionSheetMessage = null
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
                                actionSheetMessage = null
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
            onDismissRequest = { selectCopyMessage = null },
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
                        onClick = { selectCopyMessage = null },
                        icon = BlinkIcons.X,
                        contentDescription = strings.actionClose,
                        size = 30.dp,
                        iconSize = 15.dp,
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
                        selectCopyMessage = null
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
                        modifier = Modifier.size(16.dp),
                    )
                    Spacer(Modifier.width(6.dp))
                    Text(strings.actionCopyAll)
                }

                Spacer(Modifier.height(6.dp))
            }
        }
    }

    // Security & Shared Files Bottom Sheet
    if (showSecuritySheet) {
        // Keep the originating message so identical names and files shared in
        // multiple chats always use the correct sender and attachment key.
        val files = remember(state.messages) {
            state.messages.asReversed().filter { !it.isRecalled && it.file != null }
        }
        ModalBottomSheet(
            onDismissRequest = { showSecuritySheet = false },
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
                    .padding(horizontal = 20.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = BlinkIcons.ShieldCheck,
                        contentDescription = null,
                        tint = palette.success,
                        modifier = Modifier.size(20.dp),
                    )
                    Text(
                        text = strings.securitySheetTitle,
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.onSurface,
                    )
                }

                GlassCard(cornerRadius = 14.dp, contentPadding = 12.dp) {
                    StatusBadgePill(
                        text = subtitleMeta,
                        containerColor = palette.success.copy(alpha = 0.14f),
                        contentColor = palette.success,
                        icon = BlinkIcons.Lock,
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = strings.e2eeChannelDesc,
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.onSurfaceVariant,
                    )
                }

                Text(
                    text = "${strings.recentFiles} (${files.size})",
                    style = MaterialTheme.typography.titleSmall,
                    color = palette.onSurface,
                )

                if (files.isEmpty()) {
                    Text(
                        text = strings.emptyFiles,
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.onSurfaceVariant,
                        modifier = Modifier.padding(bottom = 16.dp),
                    )
                } else {
                    Column(
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                        modifier = Modifier.padding(bottom = 16.dp),
                    ) {
                        files.take(6).forEach { message ->
                            val blob = message.file ?: return@forEach
                            val key = blob.blake3Hash.toHexPrefix(32)
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(palette.surfaceContainer)
                                    .clickable {
                                        showSecuritySheet = false
                                        actionSheetMessage = message
                                    }
                                    .padding(10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(34.dp)
                                        .clip(RoundedCornerShape(12.dp))
                                        .background(palette.tintSoft),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        imageVector = BlinkIcons.FileText,
                                        contentDescription = null,
                                        tint = palette.primary,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = blob.fileName,
                                        style = MaterialTheme.typography.titleSmall,
                                        color = palette.onSurface,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = fileStatus(blob.sizeBytes, key in state.downloading, state.transferProgress[key]),
                                        fontSize = 11.sp,
                                        fontFamily = FontFamily.Monospace,
                                        color = palette.onSurfaceVariant,
                                    )
                                }
                                Icon(BlinkIcons.Ellipsis, contentDescription = null, tint = palette.onSurfaceVariant)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun fileStatus(size: ULong, downloading: Boolean, progress: Pair<Int, Int>?): String {
    val label = formatBytes(size)
    return when {
        progress != null && progress.second > 0 -> "$label · ${progress.first * 100L / progress.second}%"
        downloading -> "$label · ${LocalBlinkStrings.current.downloading}"
        else -> label
    }
}

@Composable
private fun BottomSheetActionRow(
    icon: ImageVector,
    label: String,
    tint: Color,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(20.dp),
        )
        Text(
            text = label,
            style = MaterialTheme.typography.bodyLarge,
            fontWeight = FontWeight.Medium,
            color = tint,
        )
    }
}

private const val MESSAGE_GROUP_WINDOW_MS = 5L * 60L * 1000L
private val MSG_TYPE_SYSTEM = FfiMsgType.SYSTEM

private fun hlcMillis(hlcTs: ULong): Long {
    if (hlcTs == 0uL) return 0L
    return (hlcTs shr 16).toLong().coerceAtLeast(0L)
}

private fun localDayKey(millis: Long): Int? {
    if (millis <= 0L) return null
    val cal = Calendar.getInstance().apply { timeInMillis = millis }
    return cal.get(Calendar.YEAR) * 1000 + cal.get(Calendar.DAY_OF_YEAR)
}

private fun formatHlcDateLabel(millis: Long): String {
    if (millis <= 0L) return ""
    val now = Calendar.getInstance()
    val target = Calendar.getInstance().apply { timeInMillis = millis }
    val locale = Locale.getDefault()
    val sameYear = now.get(Calendar.YEAR) == target.get(Calendar.YEAR)
    val pattern = when (locale.language) {
        "zh", "ja" -> if (sameYear) "M月d日" else "yyyy年M月d日"
        "ko" -> if (sameYear) "M월 d일" else "yyyy년 M월 d일"
        else -> if (sameYear) "MMM d" else "MMM d, yyyy"
    }
    return SimpleDateFormat(pattern, locale).format(Date(millis))
}

internal fun shouldGroupMessages(prev: FfiMessageView, curr: FfiMessageView): Boolean {
    if (prev.msgType == MSG_TYPE_SYSTEM || curr.msgType == MSG_TYPE_SYSTEM) return false
    if (!prev.senderId.contentEquals(curr.senderId)) return false
    val prevMs = hlcMillis(prev.hlcTs)
    val currMs = hlcMillis(curr.hlcTs)
    if (localDayKey(prevMs) != localDayKey(currMs)) return false
    return kotlin.math.abs(currMs - prevMs) <= MESSAGE_GROUP_WINDOW_MS
}

private fun resolveSenderName(state: BlinkUiState, senderId: ByteArray, isSelf: Boolean): String {
    if (isSelf) return state.deviceName.trim()
    val fromDevice = state.devices
        .firstOrNull { it.deviceId.contentEquals(senderId) }
        ?.nickname
        ?.trim()
        .orEmpty()
    if (fromDevice.isNotEmpty()) return fromDevice
    val conv = state.activeConversation
    if (conv?.convType == ConversationType.CHAT) return conv.title.trim()
    return ""
}

internal fun splitSenderLabel(name: String, fingerprint: String): Pair<String, String?> {
    val cleanName = name.trim()
    val fp = fingerprint.trim()
    return when {
        cleanName.isEmpty() || cleanName.equals(fp, ignoreCase = true) -> fp to null
        fp.isEmpty() -> cleanName to null
        else -> cleanName to fp
    }
}

private fun formatSenderInline(name: String, fingerprint: String): String {
    val (primary, code) = splitSenderLabel(name, fingerprint)
    return if (code != null) "$primary | $code" else primary
}

private fun senderNameColor(
    senderId: ByteArray?,
    palette: DshPalette,
    isGroup: Boolean,
    isSelfSender: Boolean = false,
): Color {
    if (!isGroup || isSelfSender || senderId == null) return palette.primary
    return when ((senderId.firstOrNull()?.toInt()?.and(0xFF) ?: 0) % 6) {
        0 -> palette.primary
        1 -> palette.purple
        2 -> palette.success
        3 -> palette.warning
        4 -> lerp(palette.primary, palette.success, 0.50f)
        else -> lerp(palette.error, palette.purple, 0.35f)
    }
}

private fun avatarColors(
    senderId: ByteArray,
    palette: DshPalette,
    isGroup: Boolean,
): Pair<Color, Color> {
    if (!isGroup) return palette.tintSoft to palette.primary
    val accent = senderNameColor(senderId, palette, isGroup = true)
    return accent.copy(alpha = if (palette.isDark) 0.24f else 0.15f) to accent
}

private fun groupedBubbleShape(isSelf: Boolean, isGroupStart: Boolean, isGroupEnd: Boolean): RoundedCornerShape {
    val r = 12.dp
    val s = 4.dp
    return RoundedCornerShape(
        topStart = if (!isSelf && !isGroupStart) s else r,
        topEnd = if (isSelf && !isGroupStart) s else r,
        bottomEnd = if (isSelf && !isGroupEnd) s else r,
        bottomStart = if (!isSelf && !isGroupEnd) s else r,
    )
}

internal fun fileExtensionBadge(fileName: String): String {
    val ext = fileName.substringAfterLast('.', "").trim()
    return if (ext.length in 1..4 && ext.all { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' }) {
        ext.uppercase(Locale.US)
    } else "?"
}

@Composable
private fun InnerSenderHeader(
    primaryLabel: String,
    senderColor: Color,
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Text(
            text = primaryLabel,
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold,
            color = senderColor,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false),
        )
    }
}

private fun messageWithMentions(text: String, names: List<String>, color: Color): AnnotatedString {
    val choices = (names + listOf("所有人", "全体成员", "everyone", "all"))
        .filter { it.isNotBlank() }.distinct().sortedByDescending { it.length }
        .joinToString("|") { Regex.escape(it) }
    val pattern = Regex("(?<![\\p{L}\\p{N}_])@(?:$choices|[\\p{L}\\p{N}_-]+)(?![\\p{L}\\p{N}_-])")
    return buildAnnotatedString {
        var cursor = 0
        pattern.findAll(text).forEach { match ->
            append(text.substring(cursor, match.range.first))
            withStyle(SpanStyle(color = color, fontWeight = FontWeight.SemiBold)) { append(match.value) }
            cursor = match.range.last + 1
        }
        append(text.substring(cursor))
    }
}

@Composable
private fun MessageMetaRow(
    timeText: String,
    isSelf: Boolean,
    deliveryState: FfiDeliveryState,
    palette: DshPalette,
    onImage: Boolean,
) {
    if (timeText.isEmpty() && !isSelf) return
    val textTint = when {
        onImage -> Color.White
        isSelf -> palette.primary.copy(alpha = if (palette.isDark) 0.82f else 0.78f)
        else -> palette.onSurfaceVariant.copy(alpha = 0.68f)
    }
    val iconTint = when {
        deliveryState == FfiDeliveryState.FAILED -> if (onImage) Color(0xFFFFB4AB) else palette.error
        else -> textTint
    }
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(2.5.dp),
    ) {
        if (timeText.isNotEmpty()) {
            Text(
                text = timeText,
                fontSize = 10.sp,
                lineHeight = 12.sp,
                color = textTint,
                maxLines = 1,
            )
        }
        if (isSelf) {
            val icon = when (deliveryState) {
                FfiDeliveryState.SENDING -> BlinkIcons.Clock
                FfiDeliveryState.SENT -> BlinkIcons.Check
                FfiDeliveryState.DELIVERED, FfiDeliveryState.READ -> BlinkIcons.CheckCheck
                FfiDeliveryState.FAILED -> BlinkIcons.CircleAlert
            }
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = iconTint,
                modifier = Modifier.size(12.dp),
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ReactionsRow(
    reactions: List<String>,
    isSelf: Boolean,
    palette: DshPalette,
    onReact: ((String) -> Unit)?,
    modifier: Modifier = Modifier,
) {
    FlowRow(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        reactions.forEach { reaction ->
            val emoji = reaction.substringBefore(' ')
            val pillBg = if (isSelf) {
                palette.primary.copy(alpha = 0.14f)
            } else {
                palette.onSurface.copy(alpha = if (palette.isDark) 0.08f else 0.06f)
            }
            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(pillBg)
                    .then(
                        if (onReact != null && emoji.isNotEmpty()) Modifier.clickable { onReact(emoji) }
                        else Modifier
                    )
                    .padding(horizontal = 7.dp, vertical = 2.dp),
            ) {
                Text(
                    text = reaction,
                    fontSize = 11.5.sp,
                    color = if (isSelf) palette.onPrimaryContainer else palette.onSurface,
                    maxLines = 1,
                )
            }
        }
    }
}

@Composable
private fun BubbleFooterRow(
    reactions: List<String>,
    timeText: String,
    isSelf: Boolean,
    deliveryState: FfiDeliveryState,
    palette: DshPalette,
    onReact: ((String) -> Unit)?,
) {
    if (reactions.isEmpty()) {
        if (timeText.isNotEmpty() || isSelf) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End,
            ) {
                MessageMetaRow(timeText, isSelf, deliveryState, palette, onImage = false)
            }
        }
    } else {
        Row(
            modifier = Modifier.fillMaxWidth().padding(top = 2.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.Bottom,
        ) {
            ReactionsRow(
                reactions = reactions,
                isSelf = isSelf,
                palette = palette,
                onReact = onReact,
                modifier = Modifier.weight(1f, fill = false).padding(end = 8.dp),
            )
            Box(modifier = Modifier.padding(bottom = 2.dp)) {
                MessageMetaRow(timeText, isSelf, deliveryState, palette, onImage = false)
            }
        }
    }
}

@Composable
private fun MessageTextWithMeta(
    text: String,
    mentionNames: List<String>,
    style: TextStyle,
    color: Color,
    timeText: String,
    isSelf: Boolean,
    deliveryState: FfiDeliveryState,
    palette: DshPalette,
    modifier: Modifier = Modifier,
) {
    val styledText = remember(text, mentionNames, palette.primary) {
        messageWithMentions(text, mentionNames, palette.primary)
    }
    val textMeasurer = rememberTextMeasurer()
    val density = LocalDensity.current
    val gapPx = with(density) { 8.dp.roundToPx() }
    val vGapPx = with(density) { 2.dp.roundToPx() }
    val measurePolicy = remember(text, styledText, style, gapPx, vGapPx, textMeasurer) {
        object : MeasurePolicy {
            override fun MeasureScope.measure(
                measurables: List<Measurable>,
                constraints: Constraints,
            ): MeasureResult {
                val maxW = if (constraints.hasBoundedWidth) constraints.maxWidth.coerceAtLeast(1) else Int.MAX_VALUE
                val loose = Constraints(minWidth = 0, maxWidth = if (maxW == Int.MAX_VALUE) Constraints.Infinity else maxW)
                val textPlaceable = measurables[0].measure(loose)
                val metaPlaceable = measurables[1].measure(loose)
                if (metaPlaceable.width == 0 && metaPlaceable.height == 0) {
                    val w = textPlaceable.width.coerceAtLeast(constraints.minWidth)
                    return layout(w, textPlaceable.height) { textPlaceable.placeRelative(0, 0) }
                }
                val layoutResult = textMeasurer.measure(
                    text = styledText,
                    style = style,
                    constraints = Constraints(maxWidth = if (maxW == Int.MAX_VALUE) Constraints.Infinity else maxW),
                )
                val lastLine = (layoutResult.lineCount - 1).coerceAtLeast(0)
                val lastLineW = ceil(layoutResult.getLineRight(lastLine) - layoutResult.getLineLeft(lastLine)).toInt()
                val fitsInline = maxW == Int.MAX_VALUE || lastLineW + gapPx + metaPlaceable.width <= maxW
                return if (fitsInline) {
                    val contentW = maxOf(textPlaceable.width, lastLineW + gapPx + metaPlaceable.width)
                    val w = if (maxW == Int.MAX_VALUE) maxOf(contentW, constraints.minWidth) else contentW.coerceIn(constraints.minWidth, maxW)
                    val h = maxOf(textPlaceable.height, metaPlaceable.height)
                    layout(w, h) {
                        textPlaceable.placeRelative(0, 0)
                        metaPlaceable.placeRelative(w - metaPlaceable.width, (h - metaPlaceable.height).coerceAtLeast(0))
                    }
                } else {
                    val contentW = maxOf(textPlaceable.width, metaPlaceable.width)
                    val w = contentW.coerceIn(constraints.minWidth, maxW)
                    val h = textPlaceable.height + vGapPx + metaPlaceable.height
                    layout(w, h) {
                        textPlaceable.placeRelative(0, 0)
                        metaPlaceable.placeRelative(w - metaPlaceable.width, textPlaceable.height + vGapPx)
                    }
                }
            }

            override fun IntrinsicMeasureScope.minIntrinsicWidth(
                measurables: List<IntrinsicMeasurable>,
                height: Int,
            ): Int = maxOf(measurables[0].minIntrinsicWidth(height), measurables[1].minIntrinsicWidth(height))

            override fun IntrinsicMeasureScope.maxIntrinsicWidth(
                measurables: List<IntrinsicMeasurable>,
                height: Int,
            ): Int {
                val m = measurables[1].maxIntrinsicWidth(height)
                val t = measurables[0].maxIntrinsicWidth(height)
                if (m == 0) return t
                if (!text.contains('\n')) return t + gapPx + m
                val lr = textMeasurer.measure(text = styledText, style = style)
                val last = ceil(lr.getLineRight((lr.lineCount - 1).coerceAtLeast(0))).toInt()
                return maxOf(t, last + gapPx + m)
            }
        }
    }
    Layout(
        modifier = modifier,
        content = {
            Text(text = styledText, style = style, color = color)
            Box(modifier = Modifier.padding(bottom = 1.dp)) {
                MessageMetaRow(timeText, isSelf, deliveryState, palette, onImage = false)
            }
        },
        measurePolicy = measurePolicy,
    )
}

internal const val CLIP_COLLAPSE_LINES = 8
internal const val CLIP_COLLAPSE_CHARS = 260

internal fun clipTextStats(text: String): Pair<Int, Int> {
    val chars = text.length
    val lines = if (text.isEmpty()) 0 else text.count { it == '\n' } + 1
    return lines to chars
}

internal fun formatClipMeta(text: String, linesUnit: String, charsUnit: String): String {
    val (lines, chars) = clipTextStats(text)
    return if (lines > 1) "$lines $linesUnit · $chars $charsUnit" else "$chars $charsUnit"
}

internal fun formatEta(remainingSecs: Long): String = when {
    remainingSecs >= 3600 -> "${remainingSecs / 3600}h ${(remainingSecs % 3600) / 60}m"
    remainingSecs >= 60 -> "${remainingSecs / 60}m ${(remainingSecs % 60).toString().padStart(2, '0')}s"
    else -> "${remainingSecs.coerceAtLeast(1)}s"
}

internal fun fileTypeIcon(fileName: String): ImageVector {
    val ext = fileName.substringAfterLast('.', "").lowercase()
    return when (ext) {
        "zip", "tar", "gz", "tgz", "bz2", "xz", "7z", "rar", "dmg", "iso", "apk" -> BlinkIcons.FileArchive
        "rs", "js", "mjs", "ts", "tsx", "jsx", "py", "go", "java", "kt", "swift",
        "c", "cc", "cpp", "h", "hpp", "json", "toml", "yaml", "yml", "xml",
        "html", "css", "sql", "sh", "zsh" -> BlinkIcons.FileCode
        "txt", "md", "pdf", "doc", "docx", "csv", "log", "rtf", "ftl" -> BlinkIcons.FileText
        else -> BlinkIcons.File
    }
}

@Composable
private fun CompactCardPill(
    label: String,
    icon: ImageVector,
    containerColor: Color,
    contentColor: Color,
    borderColor: Color? = null,
    onClick: (() -> Unit)? = null,
) {
    val shape = CircleShape
    Row(
        modifier = Modifier
            .clip(shape)
            .background(containerColor)
            .then(if (borderColor != null) Modifier.border(0.5.dp, borderColor, shape) else Modifier)
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = 9.dp, vertical = 4.5.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = contentColor,
            modifier = Modifier.size(12.dp),
        )
        Text(
            text = label,
            fontSize = 11.sp,
            fontWeight = FontWeight.Medium,
            color = contentColor,
            maxLines = 1,
            softWrap = false,
        )
    }
}

@Composable
private fun ReplyQuoteStrip(
    senderLabel: String?,
    senderId: ByteArray?,
    snippet: String,
    imagePath: String?,
    isSelf: Boolean,
    insideBubble: Boolean,
    maxWidth: Dp,
    palette: DshPalette,
    isGroup: Boolean = false,
    isSelfSender: Boolean = false,
) {
    val sender = senderLabel?.trim()?.takeIf { it.isNotEmpty() }
    val accent = senderNameColor(senderId, palette, isGroup = isGroup, isSelfSender = isSelfSender)
    val thumb = imagePath?.let { rememberChatImage(it, thumbnail = true) }
    val quoteBg = when {
        palette.isDark && isSelf && insideBubble -> palette.surface.copy(alpha = 0.55f)
        palette.isDark -> palette.surfaceHigh.copy(alpha = 0.68f)
        isSelf && insideBubble -> palette.surfaceHigh.copy(alpha = 0.76f)
        insideBubble -> lerp(palette.bgTop, palette.surfaceHigh, 0.35f)
        else -> palette.surfaceHigh.copy(alpha = 0.92f)
    }
    Row(
        modifier = Modifier
            .then(if (insideBubble) Modifier.fillMaxWidth() else Modifier.widthIn(max = maxWidth))
            .clip(RoundedCornerShape(6.dp))
            .background(quoteBg)
            .padding(horizontal = 8.dp, vertical = 5.dp),
        horizontalArrangement = Arrangement.spacedBy(7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .width(2.5.dp)
                .height(if (sender != null) 30.dp else 16.dp)
                .clip(CircleShape)
                .background(accent),
        )
        if (thumb != null) {
            Image(
                bitmap = thumb,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.size(28.dp).clip(RoundedCornerShape(4.dp)),
            )
        }
        Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
            if (sender != null) {
                Text(
                    text = sender,
                    fontSize = 11.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = accent,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Text(
                text = snippet,
                style = MaterialTheme.typography.bodySmall,
                color = palette.onSurface.copy(alpha = 0.84f),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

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
                                Column(
                                    modifier = Modifier.weight(1f),
                                    verticalArrangement = Arrangement.spacedBy(4.dp),
                                ) {
                                    Text(
                                        text = displayName,
                                        fontSize = 13.sp,
                                        lineHeight = 18.sp,
                                        fontWeight = FontWeight.Medium,
                                        color = bubbleFg,
                                        maxLines = 2,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                                    ) {
                                        Box(
                                            modifier = Modifier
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
                                            )
                                        }
                                        when {
                                            isPreparing -> {
                                                Text(
                                                    text = strings.filePreparing,
                                                    fontSize = 11.sp,
                                                    fontWeight = FontWeight.Medium,
                                                    color = palette.primary,
                                                    maxLines = 1,
                                                )
                                            }
                                            isDownloading -> {
                                                Text(
                                                    text = "${pct ?: 0}%",
                                                    fontSize = 11.sp,
                                                    fontWeight = FontWeight.SemiBold,
                                                    style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                                                    color = palette.primary,
                                                    maxLines = 1,
                                                )
                                                if (speedBps != null && speedBps > 0L) {
                                                    Text(
                                                        text = "↓ ${formatSpeed(speedBps)}",
                                                        fontSize = 11.sp,
                                                        style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                                                        color = palette.primary,
                                                        maxLines = 1,
                                                    )
                                                }
                                            }
                                            isPaused -> {
                                                Box(
                                                    modifier = Modifier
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
                                                    )
                                                }
                                            }
                                            file != null && isSaved -> {
                                                Text(
                                                    text = formatBytes(file.sizeBytes),
                                                    fontSize = 11.sp,
                                                    style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                                                    color = metaFg,
                                                    maxLines = 1,
                                                )
                                                Row(
                                                    modifier = Modifier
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
                                                    fontSize = 11.sp,
                                                    style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                                                    color = metaFg,
                                                    maxLines = 1,
                                                )
                                            }
                                            photo != null -> {
                                                Text(
                                                    text = strings.previewImage,
                                                    fontSize = 11.sp,
                                                    color = metaFg,
                                                    maxLines = 1,
                                                )
                                            }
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
                    isClipboard -> {
                        val raw = msg.plainText
                        val trimmed = raw.trim()
                        val (lineCount, charCount) = remember(raw) { clipTextStats(raw) }
                        val isLong = trimmed.isNotEmpty() && (lineCount > CLIP_COLLAPSE_LINES || charCount > CLIP_COLLAPSE_CHARS)
                        var expanded by remember(msg.msgId) { mutableStateOf(false) }
                        val metaLabel = remember(raw, strings.clipMetaLines, strings.clipMetaChars) {
                            formatClipMeta(raw, strings.clipMetaLines, strings.clipMetaChars)
                        }
                        val insetBg = when {
                            palette.isDark -> palette.background.copy(alpha = 0.55f)
                            isSelf -> Color.White.copy(alpha = 0.72f)
                            else -> palette.surfaceLow
                        }
                        val copyPillBg = when {
                            palette.isDark -> palette.controlTrack
                            isSelf -> Color.White.copy(alpha = 0.78f)
                            else -> palette.controlTrack
                        }
                        Column(
                            modifier = Modifier
                                .widthIn(min = minOf(280.dp, maxBubbleWidth), max = maxBubbleWidth)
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
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(7.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(24.dp)
                                        .clip(RoundedCornerShape(7.dp))
                                        .background(palette.tintSoft),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        imageVector = BlinkIcons.Clipboard,
                                        contentDescription = null,
                                        tint = palette.primary,
                                        modifier = Modifier.size(13.5.dp),
                                    )
                                }
                                Text(
                                    text = strings.clipSnapshot,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    color = bubbleFg,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                if (trimmed.isNotEmpty()) {
                                    Box(
                                        modifier = Modifier
                                            .clip(CircleShape)
                                            .background(palette.controlTrack)
                                            .padding(horizontal = 6.dp, vertical = 1.5.dp),
                                    ) {
                                        Text(
                                            text = metaLabel,
                                            fontSize = 10.5.sp,
                                            style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                                            color = metaFg,
                                            maxLines = 1,
                                        )
                                    }
                                }
                                Spacer(Modifier.weight(1f))
                                if (trimmed.isNotEmpty()) {
                                    CompactCardPill(
                                        label = strings.actionWriteClipShort,
                                        icon = BlinkIcons.Copy,
                                        containerColor = copyPillBg,
                                        contentColor = palette.primary,
                                        borderColor = palette.outlineVariant,
                                        onClick = { onCopyText(raw) },
                                    )
                                }
                            }
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(insetBg)
                                    .border(0.5.dp, palette.outlineVariant, RoundedCornerShape(10.dp))
                                    .padding(horizontal = 11.dp, vertical = 8.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Text(
                                    text = trimmed.ifEmpty { "—" },
                                    fontSize = 13.sp,
                                    lineHeight = 20.sp,
                                    color = if (trimmed.isEmpty()) metaFg else bubbleFg,
                                    maxLines = if (isLong && !expanded) CLIP_COLLAPSE_LINES else Int.MAX_VALUE,
                                    overflow = TextOverflow.Ellipsis,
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
                            BubbleFooterRow(reactions, timeText, isSelf, deliveryState, palette, onReact)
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
                            if (reactions.isEmpty()) {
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
                                Text(
                                    text = remember(msg.plainText, mentionNames, palette.primary) {
                                        messageWithMentions(msg.plainText, mentionNames, palette.primary)
                                    },
                                    style = MaterialTheme.typography.bodyLarge,
                                    color = bubbleFg,
                                )
                                BubbleFooterRow(reactions, timeText, isSelf, deliveryState, palette, onReact)
                            }
                        }
                    }
                }
            }
        }
    }
}
