package dev.blinkim.android.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.ConversationType
import dev.blinkim.android.findMatchingMessageIndices
import dev.blinkim.android.toHexPrefix
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.subtleBorder
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import kotlinx.coroutines.launch
import uniffi.blink_ffi.FfiConversationSummary
import uniffi.blink_ffi.FfiMessageView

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
    var unreadBelowCount by remember(convKey) { mutableIntStateOf(0) }

    val firstMsgKey = state.messages.firstOrNull()?.msgId?.toHexPrefix(16)
    val lastMsgKey = state.messages.lastOrNull()?.msgId?.toHexPrefix(16)
    val lastMsgHlc = state.messages.lastOrNull()?.hlcTs
    LaunchedEffect(convKey, state.messages.size, firstMsgKey, lastMsgKey, lastMsgHlc) {
        val count = state.messages.size
        val isPrepend = convKey == prevConvKey && prevSize > 0 && count > prevSize && lastMsgKey == prevLastKey && firstMsgKey != prevFirstKey
        val isConvSwitch = convKey != prevConvKey || prevSize == 0
        val isAppended = convKey == prevConvKey && count > 0 && lastMsgKey != prevLastKey
        if (!searchOpen && count > 0) {
            if (isPrepend) {
                val added = count - prevSize
                listState.scrollToItem((listState.firstVisibleItemIndex + added).coerceAtMost(count), listState.firstVisibleItemScrollOffset)
                followBottom = false
            } else if (isConvSwitch || (isAppended && followBottom)) {
                if (listState.firstVisibleItemIndex < count || listState.canScrollForward) listState.scrollToItem(count)
                followBottom = true
                unreadBelowCount = 0
            } else if (isAppended && !followBottom) {
                val added = (count - prevSize).coerceAtLeast(1)
                unreadBelowCount += state.messages.takeLast(added).count {
                    !it.senderId.contentEquals(state.selfDeviceId) && it.msgType != MSG_TYPE_SYSTEM && !it.isRecalled
                }
            }
        }
        prevConvKey = convKey; prevFirstKey = firstMsgKey; prevLastKey = lastMsgKey; prevSize = count
    }

    LaunchedEffect(convKey, searchOpen) {
        snapshotFlow { Triple(listState.canScrollForward, listState.isScrollInProgress, state.messages.size) }
            .collect { (moreBelow, scrolling, count) ->
                if (searchOpen) {
                    followBottom = false
                } else {
                    if (scrolling || !moreBelow) followBottom = !moreBelow
                    if (!moreBelow) unreadBelowCount = 0
                    if (followBottom && moreBelow && !scrolling && count > 0) listState.scrollToItem(count)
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
        ChatDetailTopBar(
            state = state,
            conv = conv,
            isSelfCluster = isSelfCluster,
            isGroup = isGroup,
            subtitleMeta = subtitleMeta,
            showActions = showActions,
            onShowActionsChange = { showActions = it },
            searchOpen = searchOpen,
            searchQuery = searchQuery,
            matchIndices = matchIndices,
            matchCursor = matchCursor,
            onBack = onBack,
            onToggleSearch = {
                searchOpen = !searchOpen
                if (!searchOpen) searchQuery = ""
            },
            onCloseSearch = {
                searchOpen = false
                searchQuery = ""
            },
            onSearchQueryChange = { searchQuery = it },
            onPrevMatch = {
                if (matchIndices.isNotEmpty()) {
                    matchCursor = (matchCursor - 1 + matchIndices.size) % matchIndices.size
                }
            },
            onNextMatch = {
                if (matchIndices.isNotEmpty()) {
                    matchCursor = (matchCursor + 1) % matchIndices.size
                }
            },
            onInviteDevices = onInviteDevices,
            onOpenGroupMembers = onOpenGroupMembers,
            onTogglePin = onTogglePin,
            onOpenSecuritySheet = { showSecuritySheet = true },
            onJumpToLatest = {
                scope.launch { listState.animateScrollToItem(state.messages.size) }
            },
            onDeleteConversation = onDeleteConversation,
        )


        val todayKey = remember(state.messages.lastOrNull()?.hlcTs) {
            localDayKey(System.currentTimeMillis())
        }
        val firstDayKey = state.messages.firstOrNull()?.let { localDayKey(hlcMillis(it.hlcTs)) }
        val dateDividers = remember(state.messages, todayKey, state.locale) {
            val labels = arrayOfNulls<String>(state.messages.size)
            var lastDay: Int? = null
            state.messages.forEachIndexed { idx, item ->
                val ms = hlcMillis(item.hlcTs)
                val day = localDayKey(ms)
                if (day != null) {
                    val show = if (lastDay == null) day != todayKey else day != lastDay
                    if (show) labels[idx] = formatHlcDateLabel(ms, state.locale)
                    lastDay = day
                }
            }
            labels.toList()
        }

        // Message Stream (keep index 0 as hlc_pill so scrollToItem(state.messages.size) stays exact)
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize(),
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
                            SystemMessagePillRow(msg, index, dateDivider, onSyncKeys)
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

            ChatJumpToBottomPill(
                visible = !followBottom && !searchOpen && state.messages.isNotEmpty(),
                unreadCount = unreadBelowCount,
                onClick = {
                    unreadBelowCount = 0; followBottom = true
                    scope.launch { listState.animateScrollToItem(state.messages.size) }
                },
                modifier = Modifier.align(Alignment.BottomEnd).padding(end = 14.dp, bottom = 12.dp),
            )
        }

        ChatComposerBar(
            state = state,
            inputText = inputText,
            onInputTextChange = { inputText = it },
            onDraftChange = onDraftChange,
            onTypingChange = onTypingChange,
            onReply = onReply,
            onPickFile = { filePicker.launch("*/*") },
            onPushClipboard = onPushClipboard,
            onSendText = onSendText,
        )
    }

    ChatDetailSheets(
        state = state,
        actionSheetMessage = actionSheetMessage,
        selectCopyMessage = selectCopyMessage,
        onDismissActionSheet = { actionSheetMessage = null },
        onSetSelectCopyMessage = { selectCopyMessage = it },
        onReact = onReact,
        onDownloadFile = onDownloadFile,
        onOpenLocation = onOpenLocation,
        onCopyText = onCopyText,
        onReply = onReply,
        onForward = onForward,
        onRecall = onRecall,
    )

    ChatSecuritySheet(
        state = state,
        subtitleMeta = subtitleMeta,
        showSecuritySheet = showSecuritySheet,
        onDismissSecuritySheet = { showSecuritySheet = false },
        onSelectFileMessage = { actionSheetMessage = it },
    )
}
