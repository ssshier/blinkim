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
import androidx.compose.foundation.lazy.items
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
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.ContentPaste
import androidx.compose.material.icons.rounded.ContentPasteGo
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.DoneAll
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.Groups
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.MoreHoriz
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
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
import dev.blinkim.android.ui.theme.LocalBlinkPalette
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

        // Message Stream
        LazyColumn(
            state = listState,
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth(),
            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            // Centered HLC Causal Sync Pill
            item(key = "hlc_pill") {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 4.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(palette.glassBrush(alpha = 0.78f))
                            .border(0.5.dp, palette.glassBorder, CircleShape)
                            .padding(horizontal = 12.dp, vertical = 4.dp),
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
                items(state.messages, key = { it.msgId.toHexPrefix(16) }) { msg ->
                    val isSelf = msg.senderId.contentEquals(state.selfDeviceId)
                    val replySnippet = remember(msg.replyToId, state.messages) {
                        msg.replyToId?.let { targetId ->
                            state.messages.firstOrNull { it.msgId.contentEquals(targetId) }?.plainText
                        }
                    }
                    val fileKey = msg.file?.blake3Hash?.toHexPrefix(32)
                    MessageBubbleRow(
                        msg = msg,
                        isSelf = isSelf,
                        downloading = fileKey != null && fileKey in state.downloading,
                        progress = fileKey?.let { state.transferProgress[it] },
                        replySnippet = replySnippet,
                        onCopyText = onCopyText,
                        onPreview = { previewId = msg.msgId },
                        onTapMessage = { actionSheetMessage = msg },
                        onLongPressMessage = { selectCopyMessage = msg },
                    )
                }
            }
        }

        // Reply Banner (if active)
        state.replyTarget?.let { target ->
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
                        text = "${strings.replyPrefix}${target.senderFingerprint}",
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
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            text = msg.senderFingerprint,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.SemiBold,
                            color = palette.primary,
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
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

    val isRecalled = msg.isRecalled
    val photo = msg.image?.takeUnless { isRecalled }
    val thumbnail = photo?.localPath?.let { rememberChatImage(it, thumbnail = true) }
    val isFile = msg.msgType.toInt() in 1..2 || photo != null
    val isClipboard = msg.msgType == 3.toUByte()
    val bubbleShape = if (isSelf) {
        RoundedCornerShape(topStart = 16.dp, topEnd = 16.dp, bottomStart = 16.dp, bottomEnd = 4.dp)
    } else {
        RoundedCornerShape(topStart = 16.dp, topEnd = 16.dp, bottomStart = 4.dp, bottomEnd = 16.dp)
    }

    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val maxBubbleWidth = minOf(286.dp, maxWidth * 0.8f)
        if (!isSelf) {
            Box(
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .size(28.dp)
                    .clip(CircleShape)
                    .background(palette.primaryContainer)
                    .border(0.5.dp, palette.glassBorder, CircleShape),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = msg.senderFingerprint.take(1).uppercase().ifBlank { "P" },
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = palette.onPrimaryContainer,
                )
            }
        }

        Column(
            modifier = Modifier
                .align(if (isSelf) Alignment.BottomEnd else Alignment.BottomStart)
                .padding(start = if (isSelf) 0.dp else 36.dp)
                .widthIn(max = maxBubbleWidth)
                .shadow(
                    elevation = if (palette.isDark) 6.dp else 3.dp,
                    shape = bubbleShape,
                    ambientColor = palette.glassShadow,
                    spotColor = palette.glassShadow,
                )
                .clip(bubbleShape)
                .background(if (isSelf) palette.userBubbleBrush() else palette.peerBubbleBrush())
                .border(
                    width = 1.dp,
                    color = if (isSelf) palette.outlineVariant else palette.glassBorder,
                    shape = bubbleShape,
                )
                .combinedClickable(
                    enabled = !isRecalled,
                    onClick = if (thumbnail != null) onPreview else onTapMessage,
                    onLongClick = if (thumbnail != null) onTapMessage else onLongPressMessage,
                )
                .padding(horizontal = 12.dp, vertical = 9.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            if (!isSelf) {
                Text(
                    text = msg.senderFingerprint,
                    fontSize = 10.5.sp,
                    fontFamily = FontFamily.Monospace,
                    fontWeight = FontWeight.SemiBold,
                    color = palette.primary,
                )
            }

            // Reply quote bar
            if (!replySnippet.isNullOrBlank()) {
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .background(palette.surfaceHigh.copy(alpha = if (palette.isDark) 0.45f else 0.65f))
                        .padding(horizontal = 8.dp, vertical = 5.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        modifier = Modifier
                            .width(2.5.dp)
                            .height(16.dp)
                            .clip(CircleShape)
                            .background(palette.primary),
                    )
                    Text(
                        text = replySnippet,
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }

            // Main Content: Recalled / Rich File Card / Rich Clipboard Card / Plain Text
            when {
                isRecalled -> {
                    Text(
                        text = strings.msgRecalled,
                        style = MaterialTheme.typography.bodyMedium,
                        fontStyle = FontStyle.Italic,
                        color = if (isSelf) palette.userBubbleMeta else palette.onSurfaceVariant,
                    )
                }
                thumbnail != null -> {
                    val ratio = thumbnail.width.toFloat() / thumbnail.height
                    val width = minOf(maxBubbleWidth - 24.dp, 220.dp * ratio).coerceAtLeast(1.dp)
                    Image(
                        bitmap = thumbnail,
                        contentDescription = "${strings.previewImage} · ${photo.fileName}",
                        modifier = Modifier
                            .size(width, (width / ratio).coerceIn(1.dp, 220.dp))
                            .clip(RoundedCornerShape(10.dp)),
                    )
                }
                isFile -> {
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(12.dp))
                            .background(palette.surfaceHigh.copy(alpha = if (palette.isDark) 0.72f else 0.90f))
                            .border(0.5.dp, palette.outlineVariant, RoundedCornerShape(12.dp))
                            .padding(10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(38.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .background(palette.primaryContainer),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Description,
                                contentDescription = null,
                                tint = palette.primary,
                                modifier = Modifier.size(20.dp),
                            )
                        }
                        Column {
                            Text(
                                text = msg.file?.fileName ?: msg.plainText,
                                style = MaterialTheme.typography.titleSmall,
                                color = palette.onSurface,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                text = msg.file?.let { fileStatus(it.sizeBytes, downloading, progress) } ?: strings.fileDedupTag,
                                fontSize = 10.sp,
                                fontFamily = FontFamily.Monospace,
                                color = palette.success,
                            )
                        }
                    }
                }
                isClipboard -> {
                    Column(
                        modifier = Modifier
                            .clip(RoundedCornerShape(12.dp))
                            .background(palette.surfaceHigh.copy(alpha = if (palette.isDark) 0.72f else 0.90f))
                            .border(0.5.dp, palette.outlineVariant, RoundedCornerShape(12.dp))
                            .padding(10.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.ContentPaste,
                                contentDescription = null,
                                tint = palette.primary,
                                modifier = Modifier.size(14.dp),
                            )
                            Text(
                                text = strings.clipSnapshot,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.SemiBold,
                                color = palette.primary,
                            )
                        }
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .background(palette.surfaceContainer)
                                .padding(8.dp),
                        ) {
                            Text(
                                text = msg.plainText,
                                fontSize = 12.sp,
                                fontFamily = FontFamily.Monospace,
                                color = palette.onSurface,
                                maxLines = 6,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Row(
                            modifier = Modifier
                                .clip(CircleShape)
                                .background(palette.primaryContainer)
                                .clickable { onCopyText(msg.plainText) }
                                .padding(horizontal = 10.dp, vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.ContentCopy,
                                contentDescription = null,
                                tint = palette.onPrimaryContainer,
                                modifier = Modifier.size(12.dp),
                            )
                            Text(
                                text = strings.actionWriteClip,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.Medium,
                                color = palette.onPrimaryContainer,
                            )
                        }
                    }
                }
                else -> {
                    Text(
                        text = msg.plainText,
                        style = MaterialTheme.typography.bodyLarge,
                        color = if (isSelf) palette.userBubbleFg else palette.onSurface,
                    )
                }
            }

            if (msg.reactionsSummary.isNotEmpty()) {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    msg.reactionsSummary.forEach { reaction ->
                        Box(
                            modifier = Modifier
                                .clip(CircleShape)
                                .background(palette.surfaceHigh.copy(alpha = 0.78f))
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

            // Metadata follows the content width without forcing short bubbles to expand.
            Row(
                modifier = Modifier.align(Alignment.End),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(3.dp),
            ) {
                val timeText = formatHlcTime(msg.hlcTs)
                if (timeText.isNotEmpty()) {
                    Text(
                        text = timeText,
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace,
                        color = if (isSelf) palette.userBubbleMeta else palette.onSurfaceVariant,
                    )
                }
                if (isSelf && !isRecalled && msg.state.toInt() in 2..3) {
                    Icon(
                        imageVector = Icons.Rounded.DoneAll,
                        contentDescription = null,
                        tint = palette.primary,
                        modifier = Modifier.size(13.dp),
                    )
                }
            }
        }
    }
}
