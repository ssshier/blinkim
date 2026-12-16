package dev.blinkim.android.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.Reply
import androidx.compose.material.icons.rounded.ArrowDownward
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.AttachFile
import androidx.compose.material.icons.rounded.Bookmark
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Code
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.ContentPaste
import androidx.compose.material.icons.rounded.ContentPasteGo
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.Done
import androidx.compose.material.icons.rounded.DoneAll
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.FolderZip
import androidx.compose.material.icons.rounded.Groups
import androidx.compose.material.icons.rounded.Image
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.MoreHoriz
import androidx.compose.material.icons.rounded.Schedule
import androidx.compose.material.icons.rounded.SelectAll
import androidx.compose.material.icons.rounded.VerifiedUser
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.ConversationType
import dev.blinkim.android.formatBytes
import dev.blinkim.android.formatHlcTime
import dev.blinkim.android.toHexPrefix
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.StatusBadgePill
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

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChatDetailScreen(
    state: BlinkUiState,
    onBack: () -> Unit,
    onDeleteConversation: (FfiConversationSummary) -> Unit,
    onSendText: (String) -> Unit,
    onSendFile: (Uri) -> Unit,
    onDownloadFile: (FfiMessageView) -> Unit,
    onOpenLocation: (Uri) -> Unit,
    onPushClipboard: () -> Unit,
    onCopyText: (String) -> Unit,
    onReply: (FfiMessageView?) -> Unit,
    onReact: (ByteArray, String) -> Unit,
    onRecall: (ByteArray) -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val conv = state.activeConversation
    val listState = rememberLazyListState()
    var inputText by remember { mutableStateOf("") }
    val scope = rememberCoroutineScope()
    var showActions by remember(state.activeConvId) { mutableStateOf(false) }
    var showSecuritySheet by remember { mutableStateOf(false) }
    var previewId by remember(state.activeConvId) { mutableStateOf<ByteArray?>(null) }
    var actionSheetMessage by remember { mutableStateOf<FfiMessageView?>(null) }
    var selectCopyMessage by remember { mutableStateOf<FfiMessageView?>(null) }

    val filePicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.GetContent(),
    ) { uri ->
        if (uri != null) onSendFile(uri)
    }

    // A decoded thumbnail can be taller than the initial file card. Keep the newest
    // message visible until the user starts scrolling back through the conversation.
    LaunchedEffect(state.messages.size) {
        val last = state.messages.size // the sync header occupies index 0
        if (last == 0) return@LaunchedEffect
        listState.scrollToItem(last)
        var follow = true
        snapshotFlow { listState.canScrollForward to listState.isScrollInProgress }
            .collect { (moreBelow, scrolling) ->
                if (scrolling || !moreBelow) follow = !moreBelow
                if (follow && moreBelow && !scrolling) {
                    listState.scrollToItem(last)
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
        isSelfCluster -> "${state.selfFingerprint} · ${strings.badgeSelfCluster}"
        isGroup -> "Epoch ${conv?.currentEpoch ?: 1u} · ${strings.badgeGroupEpoch}"
        else -> strings.e2eeSession
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .imePadding(),
    ) {
        // Contextual Frosted Glass Top Bar
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(palette.glassBarBrush())
                .statusBarsPadding(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 10.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                IconButton(
                    onClick = onBack,
                    modifier = Modifier.size(36.dp),
                ) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Rounded.ArrowBack,
                        contentDescription = null,
                        tint = palette.onSurface,
                        modifier = Modifier.size(22.dp),
                    )
                }

                // 36dp peer avatar with online indicator
                Box(modifier = Modifier.size(36.dp)) {
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .clip(CircleShape)
                            .background(
                                if (isGroup) palette.purple.copy(alpha = 0.18f) else palette.primaryContainer
                            )
                            .border(0.5.dp, palette.glassBorder, CircleShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        when {
                            isSelfCluster -> Icon(
                                imageVector = Icons.Rounded.Bookmark,
                                contentDescription = null,
                                tint = palette.primary,
                                modifier = Modifier.size(18.dp),
                            )
                            isGroup -> Icon(
                                imageVector = Icons.Rounded.Groups,
                                contentDescription = null,
                                tint = palette.purple,
                                modifier = Modifier.size(18.dp),
                            )
                            else -> Text(
                                text = (conv?.title ?: "B").take(1).uppercase(),
                                color = palette.onPrimaryContainer,
                                fontWeight = FontWeight.SemiBold,
                                fontSize = 14.sp,
                            )
                        }
                    }
                    if (conv != null && state.isPeerOnline(conv.convId)) {
                        Box(
                            modifier = Modifier
                                .align(Alignment.BottomEnd)
                                .offset(x = 1.dp, y = 1.dp)
                                .size(10.dp)
                                .clip(CircleShape)
                                .background(palette.glassTop)
                                .padding(1.5.dp)
                                .clip(CircleShape)
                                .background(palette.success),
                        )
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
                        )
                        Icon(
                            imageVector = Icons.Rounded.VerifiedUser,
                            contentDescription = null,
                            tint = palette.success,
                            modifier = Modifier.size(14.dp),
                        )
                    }
                    Text(
                        text = subtitleMeta,
                        fontSize = 11.sp,
                        fontFamily = FontFamily.Monospace,
                        color = palette.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                Box {
                    IconButton(
                        onClick = { showActions = true },
                        modifier = Modifier.size(36.dp)
                            .background(palette.surfaceContainer.copy(alpha = 0.85f), CircleShape)
                            .border(0.5.dp, palette.glassBorder, CircleShape),
                    ) {
                        Icon(Icons.Rounded.MoreHoriz, strings.conversationActions, tint = palette.primary)
                    }
                    DropdownMenu(
                        expanded = showActions,
                        onDismissRequest = { showActions = false },
                        shape = RoundedCornerShape(16.dp),
                        containerColor = palette.surfaceHigh,
                    ) {
                        DropdownMenuItem(
                            text = { Text(strings.securitySheetTitle) },
                            leadingIcon = { Icon(Icons.Rounded.Lock, null, tint = palette.primary) },
                            onClick = {
                                showActions = false
                                showSecuritySheet = true
                            },
                        )
                        if (state.messages.isNotEmpty()) {
                            DropdownMenuItem(
                                text = { Text(strings.jumpToLatest) },
                                leadingIcon = { Icon(Icons.Rounded.ArrowDownward, null, tint = palette.primary) },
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
                                leadingIcon = { Icon(Icons.Rounded.DeleteOutline, null, tint = palette.error) },
                                onClick = {
                                    showActions = false
                                    onDeleteConversation(conv)
                                },
                            )
                        }
                    }
                }
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(0.5.dp)
                    .background(palette.outlineVariant),
            )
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
                if (state.messages.isEmpty() || firstDayKey == null || firstDayKey == todayKey) {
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
                } else {
                    Spacer(Modifier.height(0.dp))
                }
            }

            if (state.messages.isEmpty()) {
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
                    val isSaved = msg.msgId.toHexPrefix(16) in state.fileLocations
                    val timeText = formatHlcTime(msg.hlcTs)
                    val prevTimeText = prev?.let { formatHlcTime(it.hlcTs) }.orEmpty()
                    val showContinuationTime =
                        groupedWithPrev && timeText.isNotEmpty() && timeText != prevTimeText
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
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(top = if (index == 0 || dateDivider != null) 4.dp else 10.dp, bottom = 2.dp),
                                contentAlignment = Alignment.Center,
                            ) {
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
                        } else {
                            Box(modifier = Modifier.fillMaxWidth().padding(top = topSpacing)) {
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
                                    showContinuationTime = showContinuationTime,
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
                    .border(1.dp, palette.glassBorder, RoundedCornerShape(12.dp))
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
                        imageVector = Icons.Rounded.Close,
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
                    .border(1.dp, palette.glassBorder, CircleShape)
                    .padding(horizontal = 8.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                IconButton(
                    onClick = { filePicker.launch("*/*") },
                    modifier = Modifier.size(36.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.AttachFile,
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
                        imageVector = Icons.Rounded.ContentPasteGo,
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
                        onValueChange = { inputText = it },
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
                            if (canSend) palette.primary else palette.surfaceContainer
                        )
                        .clickable(enabled = canSend) {
                            onSendText(inputText)
                            inputText = ""
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.ArrowUpward,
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
            containerColor = palette.surfaceHigh,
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
                        .background(palette.surfaceContainer)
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
                        .clip(RoundedCornerShape(14.dp))
                        .background(palette.surfaceLow)
                        .border(0.5.dp, palette.outlineVariant, RoundedCornerShape(14.dp))
                        .padding(horizontal = 12.dp, vertical = 10.dp),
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
                            fontFamily = FontFamily.Monospace,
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
                        .background(palette.surfaceLow)
                        .border(0.5.dp, palette.outlineVariant, RoundedCornerShape(16.dp)),
                ) {
                    msg.file?.let { file ->
                        val key = file.blake3Hash.toHexPrefix(32)
                        val busy = key in state.downloading
                        val folder = state.fileLocations[msg.msgId.toHexPrefix(16)]
                        BottomSheetActionRow(
                            icon = Icons.Rounded.ArrowDownward,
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
                            icon = Icons.Rounded.FolderOpen,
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
                        icon = Icons.Rounded.ContentCopy,
                        label = strings.actionCopyMsg,
                        tint = palette.onSurface,
                        onClick = {
                            onCopyText(msg.plainText)
                            actionSheetMessage = null
                        },
                    )
                    HorizontalDivider(color = palette.outlineVariant)
                    BottomSheetActionRow(
                        icon = Icons.Rounded.SelectAll,
                        label = strings.actionSelectCopy,
                        tint = palette.onSurface,
                        onClick = {
                            actionSheetMessage = null
                            selectCopyMessage = msg
                        },
                    )
                    HorizontalDivider(color = palette.outlineVariant)
                    BottomSheetActionRow(
                        icon = Icons.AutoMirrored.Rounded.Reply,
                        label = strings.actionReply,
                        tint = palette.onSurface,
                        onClick = {
                            onReply(msg)
                            actionSheetMessage = null
                        },
                    )
                    if (isSelf) {
                        HorizontalDivider(color = palette.outlineVariant)
                        BottomSheetActionRow(
                            icon = Icons.Rounded.DeleteOutline,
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
            containerColor = palette.surfaceHigh,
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
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.onSurface,
                    )
                    IconButton(
                        onClick = { selectCopyMessage = null },
                        modifier = Modifier.size(30.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Close,
                            contentDescription = null,
                            tint = palette.onSurfaceVariant,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }

                Text(
                    text = strings.selectCopyHint,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.onSurfaceVariant,
                )

                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(14.dp))
                        .background(palette.surfaceContainer)
                        .border(1.dp, palette.glassBorder, RoundedCornerShape(14.dp))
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
                        imageVector = Icons.Rounded.ContentCopy,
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
            containerColor = palette.surfaceHigh,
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
                        imageVector = Icons.Rounded.VerifiedUser,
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
                        icon = Icons.Rounded.Lock,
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
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(palette.primaryContainer),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.Description,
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
                                Icon(Icons.Rounded.MoreHoriz, contentDescription = null, tint = palette.onSurfaceVariant)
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
private const val MSG_TYPE_SYSTEM: UByte = 4u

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

private fun avatarColors(isSelf: Boolean, senderId: ByteArray, palette: DshPalette): Pair<Color, Color> {
    if (isSelf) return palette.primary to palette.onPrimary
    val bucket = ((senderId.firstOrNull()?.toInt() ?: 0) and 0xFF) % 5
    return when (bucket) {
        0 -> palette.surfaceHighest to palette.onSurface
        1 -> palette.purple.copy(alpha = 0.18f) to palette.purple
        2 -> palette.success.copy(alpha = 0.18f) to palette.success
        3 -> palette.warning.copy(alpha = 0.20f) to palette.warning
        else -> palette.primary.copy(alpha = 0.16f) to palette.primary
    }
}

private fun fileTypeIcon(fileName: String, isImage: Boolean): ImageVector {
    if (isImage) return Icons.Rounded.Image
    val ext = fileName.substringAfterLast('.', "").lowercase(Locale.US)
    return when (ext) {
        "png", "jpg", "jpeg", "gif", "webp", "bmp", "heic", "heif", "avif", "svg", "tiff" -> Icons.Rounded.Image
        "zip", "tar", "gz", "tgz", "7z", "rar", "bz2", "xz", "dmg" -> Icons.Rounded.FolderZip
        "rs", "kt", "java", "swift", "ts", "tsx", "js", "jsx", "py", "go", "c", "cpp", "h",
        "json", "toml", "yaml", "yml", "xml", "html", "css", "sh" -> Icons.Rounded.Code
        else -> Icons.Rounded.Description
    }
}

@Composable
private fun ReplyQuoteStrip(
    senderLabel: String?,
    snippet: String,
    maxWidth: Dp,
    palette: DshPalette,
) {
    val sender = senderLabel?.trim()?.takeIf { it.isNotEmpty() }
    Row(
        modifier = Modifier
            .widthIn(max = maxWidth)
            .clip(RoundedCornerShape(6.dp))
            .background(palette.surface.copy(alpha = if (palette.isDark) 0.50f else 0.84f))
            .padding(horizontal = 8.dp, vertical = 5.dp),
        horizontalArrangement = Arrangement.spacedBy(7.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Box(
            modifier = Modifier
                .width(2.5.dp)
                .height(if (sender != null) 30.dp else 16.dp)
                .clip(CircleShape)
                .background(palette.primary),
        )
        Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
            if (sender != null) {
                Text(
                    text = sender,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Medium,
                    color = palette.primary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Text(
                text = snippet,
                style = MaterialTheme.typography.bodySmall,
                color = palette.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@OptIn(ExperimentalFoundationApi::class, ExperimentalLayoutApi::class)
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
    showContinuationTime: Boolean = false,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

    val isRecalled = msg.isRecalled
    val photo = msg.image?.takeUnless { isRecalled }
    val thumbnail = photo?.localPath?.let { rememberChatImage(it, thumbnail = true) }
    val isFile = msg.msgType.toInt() in 1..2 || photo != null
    val isClipboard = msg.msgType == 3.toUByte()
    val (primaryLabel, codeLabel) = splitSenderLabel(senderName, msg.senderFingerprint)
    val timeText = formatHlcTime(msg.hlcTs)
    val bubbleShape = RoundedCornerShape(10.dp)
    val bubbleBg = when {
        isSelf -> palette.primaryContainer
        palette.isDark -> palette.surfaceContainer
        else -> palette.surfaceHigh
    }
    val bubbleBorder = if (isSelf) palette.primary.copy(alpha = 0.16f) else palette.outlineVariant
    val bubbleFg = if (isSelf) palette.onPrimaryContainer else palette.onSurface
    val metaFg = if (isSelf) palette.userBubbleMeta else palette.onSurfaceVariant
    val stateCode = msg.state.toInt()
    val showStatusIcon = isSelf && !isRecalled && (isGroupEnd || stateCode == 0 || stateCode == 4)

    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val avatarSize = 32.dp
        val avatarGap = 8.dp
        val statusReserve = 18.dp
        val maxBubbleWidth = minOf(
            286.dp,
            maxWidth * 0.8f,
            (maxWidth - avatarSize - avatarGap - statusReserve).coerceAtLeast(120.dp),
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.Top,
            horizontalArrangement = Arrangement.spacedBy(avatarGap),
        ) {
            if (showHeader) {
                val (avBg, avFg) = avatarColors(isSelf, msg.senderId, palette)
                Box(
                    modifier = Modifier
                        .size(avatarSize)
                        .clip(CircleShape)
                        .background(avBg),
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

            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                if (showHeader) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Text(
                            text = primaryLabel,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                            color = palette.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false),
                        )
                        if (codeLabel != null) {
                            Box(
                                modifier = Modifier
                                    .width(1.dp)
                                    .height(10.dp)
                                    .background(palette.onSurfaceVariant.copy(alpha = 0.28f)),
                            )
                            Text(
                                text = codeLabel,
                                fontSize = 11.sp,
                                fontFamily = FontFamily.Monospace,
                                color = palette.onSurfaceVariant.copy(alpha = 0.70f),
                                maxLines = 1,
                            )
                        }
                        if (timeText.isNotEmpty()) {
                            Text(
                                text = timeText,
                                fontSize = 10.sp,
                                fontFamily = FontFamily.Monospace,
                                color = palette.onSurfaceVariant.copy(alpha = 0.56f),
                                maxLines = 1,
                            )
                        }
                    }
                }

                if (!isRecalled && !replySnippet.isNullOrBlank() && thumbnail != null) {
                    ReplyQuoteStrip(
                        senderLabel = replySender,
                        snippet = replySnippet,
                        maxWidth = maxBubbleWidth,
                        palette = palette,
                    )
                }

                Row(
                    verticalAlignment = Alignment.Bottom,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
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
                            val maxImgW = minOf(maxBubbleWidth, 260.dp)
                            val width = minOf(maxImgW, 240.dp * ratio).coerceAtLeast(1.dp)
                            val height = (width / ratio).coerceIn(1.dp, 240.dp)
                            Image(
                                bitmap = thumbnail,
                                contentDescription = "${strings.previewImage} · ${photo.fileName}",
                                contentScale = ContentScale.Fit,
                                modifier = Modifier
                                    .size(width, height)
                                    .clip(RoundedCornerShape(8.dp))
                                    .combinedClickable(
                                        enabled = true,
                                        onClick = onPreview,
                                        onLongClick = onTapMessage,
                                    ),
                            )
                        }
                        isFile -> {
                            val file = msg.file
                            val displayName = file?.fileName ?: photo?.fileName ?: msg.plainText
                            val statusLine = when {
                                file != null -> {
                                    val base = fileStatus(file.sizeBytes, downloading, progress)
                                    if (isSaved && !downloading && progress == null) {
                                        "$base · ${strings.fileSaved}"
                                    } else {
                                        base
                                    }
                                }
                                photo != null -> strings.previewImage
                                else -> ""
                            }
                            // Keep download/open actions inside the message bottom sheet (no inline "下载" text).
                            Column(
                                modifier = Modifier
                                    .widthIn(min = minOf(200.dp, maxBubbleWidth), max = maxBubbleWidth)
                                    .clip(bubbleShape)
                                    .background(bubbleBg)
                                    .border(0.5.dp, bubbleBorder, bubbleShape)
                                    .combinedClickable(
                                        enabled = true,
                                        onClick = onTapMessage,
                                        onLongClick = onTapMessage,
                                    )
                                    .padding(horizontal = 10.dp, vertical = 8.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                if (!replySnippet.isNullOrBlank()) {
                                    ReplyQuoteStrip(
                                        senderLabel = replySender,
                                        snippet = replySnippet,
                                        maxWidth = maxBubbleWidth - 20.dp,
                                        palette = palette,
                                    )
                                }
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(34.dp)
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(
                                                if (isSelf) palette.primary.copy(alpha = 0.14f) else palette.surfaceContainer
                                            ),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Icon(
                                            imageVector = fileTypeIcon(displayName, photo != null),
                                            contentDescription = null,
                                            tint = palette.primary,
                                            modifier = Modifier.size(18.dp),
                                        )
                                    }
                                    Column(
                                        modifier = Modifier.weight(1f, fill = false),
                                        verticalArrangement = Arrangement.spacedBy(1.dp),
                                    ) {
                                        Text(
                                            text = displayName,
                                            fontSize = 13.5.sp,
                                            fontWeight = FontWeight.Medium,
                                            color = bubbleFg,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        if (statusLine.isNotEmpty()) {
                                            Text(
                                                text = statusLine,
                                                fontSize = 11.sp,
                                                fontFamily = FontFamily.Monospace,
                                                color = metaFg,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                    }
                                    if (file != null) {
                                        Box(
                                            modifier = Modifier
                                                .size(28.dp)
                                                .clip(CircleShape)
                                                .background(
                                                    if (isSaved) palette.surfaceContainer else palette.primary.copy(alpha = 0.14f)
                                                ),
                                            contentAlignment = Alignment.Center,
                                        ) {
                                            Icon(
                                                imageVector = if (isSaved) Icons.Rounded.FolderOpen else Icons.Rounded.ArrowDownward,
                                                contentDescription = null,
                                                tint = if (isSaved) palette.onSurfaceVariant else palette.primary,
                                                modifier = Modifier.size(15.dp),
                                            )
                                        }
                                    }
                                }
                            }
                        }
                        isClipboard -> {
                            val raw = msg.plainText
                            val trimmed = raw.trim()
                            Column(
                                modifier = Modifier
                                    .widthIn(max = maxBubbleWidth)
                                    .clip(bubbleShape)
                                    .background(bubbleBg)
                                    .border(0.5.dp, bubbleBorder, bubbleShape)
                                    .combinedClickable(
                                        enabled = true,
                                        onClick = onTapMessage,
                                        onLongClick = onLongPressMessage,
                                    )
                                    .padding(horizontal = 10.dp, vertical = 8.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                if (!replySnippet.isNullOrBlank()) {
                                    ReplyQuoteStrip(
                                        senderLabel = replySender,
                                        snippet = replySnippet,
                                        maxWidth = maxBubbleWidth - 20.dp,
                                        palette = palette,
                                    )
                                }
                                Row(
                                    verticalAlignment = Alignment.Top,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.ContentPaste,
                                        contentDescription = null,
                                        tint = palette.primary,
                                        modifier = Modifier.padding(top = 2.dp).size(14.dp),
                                    )
                                    Text(
                                        text = trimmed.ifEmpty { "—" },
                                        fontSize = 12.5.sp,
                                        lineHeight = 18.sp,
                                        fontFamily = FontFamily.Monospace,
                                        color = if (trimmed.isEmpty()) metaFg else bubbleFg,
                                        maxLines = 6,
                                        overflow = TextOverflow.Ellipsis,
                                        modifier = Modifier.weight(1f, fill = false),
                                    )
                                    Box(
                                        modifier = Modifier
                                            .size(26.dp)
                                            .clip(CircleShape)
                                            .clickable { onCopyText(raw) },
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.ContentCopy,
                                            contentDescription = strings.actionWriteClipShort,
                                            tint = palette.onSurfaceVariant,
                                            modifier = Modifier.size(14.dp),
                                        )
                                    }
                                }
                            }
                        }
                        else -> {
                            Column(
                                modifier = Modifier
                                    .widthIn(max = maxBubbleWidth)
                                    .clip(bubbleShape)
                                    .background(bubbleBg)
                                    .border(0.5.dp, bubbleBorder, bubbleShape)
                                    .combinedClickable(
                                        enabled = true,
                                        onClick = onTapMessage,
                                        onLongClick = onLongPressMessage,
                                    )
                                    .padding(horizontal = 12.dp, vertical = 8.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                if (!replySnippet.isNullOrBlank()) {
                                    ReplyQuoteStrip(
                                        senderLabel = replySender,
                                        snippet = replySnippet,
                                        maxWidth = maxBubbleWidth - 24.dp,
                                        palette = palette,
                                    )
                                }
                                Text(
                                    text = msg.plainText,
                                    style = MaterialTheme.typography.bodyLarge,
                                    color = bubbleFg,
                                )
                            }
                        }
                    }

                    if (showStatusIcon) {
                        val (icon, tint) = when (stateCode) {
                            0 -> Icons.Rounded.Schedule to palette.onSurfaceVariant.copy(alpha = 0.65f)
                            1 -> Icons.Rounded.Done to palette.onSurfaceVariant.copy(alpha = 0.65f)
                            2, 3 -> Icons.Rounded.DoneAll to palette.primary.copy(alpha = 0.85f)
                            else -> Icons.Rounded.ErrorOutline to palette.error
                        }
                        Icon(
                            imageVector = icon,
                            contentDescription = null,
                            tint = tint,
                            modifier = Modifier.padding(bottom = 2.dp).size(12.dp),
                        )
                    }
                }

                if (showContinuationTime && !isRecalled) {
                    Text(
                        text = timeText,
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace,
                        color = palette.onSurfaceVariant.copy(alpha = 0.55f),
                    )
                }

                if (!isRecalled && msg.reactionsSummary.isNotEmpty()) {
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        msg.reactionsSummary.forEach { reaction ->
                            Box(
                                modifier = Modifier
                                    .clip(CircleShape)
                                    .background(palette.surfaceContainer)
                                    .border(0.5.dp, palette.outlineVariant, CircleShape)
                                    .padding(horizontal = 6.dp, vertical = 1.5.dp),
                            ) {
                                Text(
                                    text = reaction,
                                    fontSize = 11.sp,
                                    color = palette.onSurface,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
