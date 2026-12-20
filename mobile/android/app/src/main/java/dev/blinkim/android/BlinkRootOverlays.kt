package dev.blinkim.android

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.provider.DocumentsContract
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Text
import androidx.compose.foundation.background
import androidx.compose.runtime.Composable
import dev.blinkim.android.ui.components.CountBadge
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.shape.CircleShape
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.components.GlassCard
import androidx.compose.ui.unit.dp
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.Alignment
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.IconButton
import androidx.compose.material3.Icon
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.slideInVertically
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.invisibleToUser
import androidx.compose.ui.unit.sp
import dev.blinkim.android.ui.components.MistGlassBackdrop
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.screens.ChatDetailScreen
import dev.blinkim.android.ui.screens.ChatListScreen
import dev.blinkim.android.ui.screens.ToolboxDetailScreen
import dev.blinkim.android.ui.screens.TotpScannerOverlay
import uniffi.blink_ffi.FfiConversationSummary

import androidx.compose.foundation.layout.BoxScope
@Composable
internal fun BoxScope.BlinkRootOverlays(
    vm: BlinkViewModel,
    state: BlinkUiState,
    renderedToolboxTool: ToolboxTool?,
    renderedDetailState: BlinkUiState?,
    scannerMode: ScannerMode?,
    onScannerModeChange: (ScannerMode?) -> Unit,
    showTotpManualAdd: Boolean,
    onShowTotpManualAddChange: (Boolean) -> Unit,
    onShowGroupInviteChange: (Boolean) -> Unit,
    onShowGroupMembersChange: (Boolean) -> Unit,
    onDeletionTargetChange: (FfiConversationSummary?) -> Unit,
    onSelectChatsTab: () -> Unit,
) {
    val context = LocalContext.current
    val strings = LocalBlinkStrings.current
// Registered after the tab host so it intercepts Back when a toolbox tool detail is open.
BackHandler(enabled = state.activeToolboxTool != null && state.activeConvId == null) {
    vm.closeToolboxTool()
}

AnimatedVisibility(
    visible = state.activeToolboxTool != null,
    enter = slideInHorizontally(
        animationSpec = tween(durationMillis = 230, easing = FastOutSlowInEasing),
        initialOffsetX = { fullWidth -> fullWidth / 3 },
    ) + fadeIn(animationSpec = tween(durationMillis = 160)),
    exit = slideOutHorizontally(
        animationSpec = tween(durationMillis = 200, easing = FastOutSlowInEasing),
        targetOffsetX = { fullWidth -> fullWidth / 3 },
    ) + fadeOut(animationSpec = tween(durationMillis = 150)),
) {
    val activeTool = state.activeToolboxTool ?: renderedToolboxTool
    if (activeTool != null) {
        val toolboxOccluded = state.activeConvId != null || scannerMode != null
        MistGlassBackdrop(
            modifier = Modifier
                .fillMaxSize()
                .pointerInput(Unit) {}
                .then(
                    if (toolboxOccluded) {
                        Modifier.clearAndSetSemantics { invisibleToUser() }
                    } else {
                        Modifier
                    },
                ),
        ) {
            ToolboxDetailScreen(
                tool = activeTool,
                state = state,
                isTotpVisible = state.activeToolboxTool == ToolboxTool.TOTP && state.activeConvId == null && scannerMode == null,
                onBack = { vm.closeToolboxTool() },
                onOpenScanner = { onScannerModeChange(ScannerMode.TOTP) },
                onRequestManualAdd = { onShowTotpManualAddChange(true) },
                showManualAddDialog = showTotpManualAdd,
                onDismissManualAdd = { onShowTotpManualAddChange(false) },
                onTotpSearchChange = { vm.updateTotpSearchQuery(it) },
                onToggleTotpMask = { vm.toggleTotpMask() },
                onRefreshTotpCodes = { vm.refreshTotpCodes() },
                onCopyTotpCode = { _, code -> vm.copyTotpCode(code) },
                onTogglePinTotp = { id, pinned -> vm.togglePinTotp(id, pinned) },
                onAddTotpManual = { issuer, account, secretOrUri, algorithm, digits, period, note ->
                    vm.addTotpManual(issuer, account, secretOrUri, algorithm, digits, period, note)
                },
                onConfirmTotpPreview = { issuer, account, note, replaceDuplicate ->
                    vm.confirmTotpPreview(issuer, account, note, replaceDuplicate)
                },
                onRefreshTotpPreview = { vm.refreshTotpPreview() },
                onDismissTotpPreview = { vm.dismissTotpPreview() },
                onUpdateTotpEntry = { id, issuer, account, note, pinned ->
                    vm.updateTotpEntry(id, issuer, account, note, pinned)
                },
                onDeleteTotpEntry = { vm.deleteTotpEntry(it) },
                onSyncTotpNow = { vm.syncTotpVaultNow() },
                onExportTotpBackupToUri = { uri, pass, incId ->
                    vm.exportTotpBackupToUri(uri, pass, incId)
                },
                onImportTotpBackupFromUri = { uri, pass ->
                    vm.importTotpBackupFromUri(uri, pass)
                },
                onImportTotpBatchText = { vm.importTotpBatchText(it) },
                onExportTotpUrisToClipboard = { vm.exportTotpUrisToClipboard() },
                onClipSearchChange = { vm.updateClipSearchQuery(it) },
                onClipFilterChange = { vm.setClipFilter(it) },
                onToggleAutoClipSync = { vm.setAutoClipboardSync(it) },
                onPushClipboard = { vm.pushClipboardToActiveChat() },
                onCopyClipText = { vm.copyToSystemClipboard(it) },
                onForwardClipToChat = { vm.forwardClipboardToChat(it) },
                onQdSelectTarget = { vm.selectQuickDropTarget(it) },
                onQdSetPolicy = { vm.setQuickDropPolicy(it) },
                onQdSendFiles = { devId, uris -> vm.sendQuickDropUris(devId, uris) },
                onQdSendFolder = { devId, tree -> vm.sendQuickDropFolder(devId, tree) },
                onQdRespondOffer = { sid, accept -> vm.respondQuickDrop(sid, accept) },
                onQdCancelSession = { sid -> vm.cancelQuickDrop(sid) },
                onQdClearHistory = { vm.clearQuickDropHistory() },
            )
        }
    }
}

// Registered after the tab host so it always intercepts Back before ChatListScreen.
BackHandler(enabled = state.activeConvId != null) {
    vm.closeConversation()
}

AnimatedVisibility(
    visible = state.activeConvId != null,
    enter = slideInHorizontally(
        animationSpec = tween(durationMillis = 230, easing = FastOutSlowInEasing),
        initialOffsetX = { fullWidth -> fullWidth / 3 },
    ) + fadeIn(animationSpec = tween(durationMillis = 160)),
    exit = slideOutHorizontally(
        animationSpec = tween(durationMillis = 200, easing = FastOutSlowInEasing),
        targetOffsetX = { fullWidth -> fullWidth / 3 },
    ) + fadeOut(animationSpec = tween(durationMillis = 150)),
) {
    val detailState = if (state.activeConvId != null) state else renderedDetailState
    if (detailState != null) {
        // Block pointer hit-testing from reaching the underlying tab layer
        // without consuming events in Main pass, which otherwise cancels
        // LazyColumn touch-slop detection and taps in Final pass.
        MistGlassBackdrop(
            modifier = Modifier
                .fillMaxSize()
                .pointerInput(Unit) {}
                .then(
                    if (scannerMode != null) {
                        Modifier.clearAndSetSemantics { invisibleToUser() }
                    } else {
                        Modifier
                    },
                ),
        ) {
            ChatDetailScreen(
                state = detailState,
                onBack = { vm.closeConversation() },
                onInviteDevices = { onShowGroupInviteChange(true) },
                onDeleteConversation = { onDeletionTargetChange(it) },
                onSendText = { vm.sendText(it) },
                onSendFile = { vm.sendPickedFile(it) },
                onDownloadFile = vm::downloadFile,
                onCancelDownload = vm::cancelDownload,
                onOpenLocation = { folder ->
                    val viewIntent = Intent(Intent.ACTION_VIEW)
                        .setDataAndType(folder, DocumentsContract.Document.MIME_TYPE_DIR)
                        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    runCatching { context.startActivity(viewIntent) }.onFailure {
                        // Some document providers do not offer a directory viewer.
                        val browse = Intent(Intent.ACTION_OPEN_DOCUMENT)
                            .addCategory(Intent.CATEGORY_OPENABLE)
                            .setType("*/*")
                            .putExtra(DocumentsContract.EXTRA_INITIAL_URI, folder)
                        runCatching { context.startActivity(browse) }
                            .onFailure { vm.locationUnavailable() }
                    }
                },
                onPushClipboard = { vm.pushClipboardToActiveChat() },
                onCopyText = { vm.copyToSystemClipboard(it) },
                onSyncKeys = { vm.syncKeysNow() },
                onReply = { vm.setReplyTarget(it) },
                onReact = { msgId, emoji -> vm.addReaction(msgId, emoji) },
                onRecall = { vm.recallMessage(it) },
                onDraftChange = { text ->
                    detailState.activeConvId?.let { id -> vm.updateDraft(id, text) }
                },
                onForward = { vm.startForwardMessage(it) },
                onTogglePin = { conv, pinned -> vm.setConversationPinned(conv.convId, pinned) },
                onOpenGroupMembers = { onShowGroupMembersChange(true) },
                onTypingChange = { hasText ->
                    detailState.activeConvId?.let { id -> vm.notifyTyping(id, hasText) }
                },
                onLoadOlder = vm::loadOlderMessages,
            )
        }
    }
}

BackHandler(enabled = scannerMode != null) {
    onScannerModeChange(null)
}

AnimatedVisibility(
    visible = scannerMode != null,
    enter = fadeIn(animationSpec = tween(durationMillis = 160)),
    exit = fadeOut(animationSpec = tween(durationMillis = 140)),
) {
    val activeMode = scannerMode ?: ScannerMode.TOTP
    TotpScannerOverlay(
        onScannedUri = { raw ->
            val err = if (activeMode == ScannerMode.PAIRING) {
                vm.pairViaScannedQrUri(raw)
            } else {
                vm.previewTotpUri(raw)
            }
            if (err == null) {
                onScannerModeChange(null)
            }
            err
        },
        onManualEntry = {
            onScannerModeChange(null)
            onShowTotpManualAddChange(true)
        },
        onDismiss = { onScannerModeChange(null) },
        title = if (activeMode == ScannerMode.PAIRING) strings.pairQrScanTitle else null,
        hint = if (activeMode == ScannerMode.PAIRING) strings.pairQrScanHint else null,
        showManualEntry = activeMode == ScannerMode.TOTP,
    )
}
}

@Composable
internal fun BoxScope.BlinkInAppAlertBanner(
    state: BlinkUiState,
    renderedAlert: InAppMessageAlert?,
    onDismiss: () -> Unit,
    onOpenConversation: (ByteArray) -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    // Foreground in-app incoming message banner when viewing another tab or conversation.
    AnimatedVisibility(
        visible = state.inAppAlert != null,
        modifier = Modifier
            .align(Alignment.TopCenter)
            .statusBarsPadding()
            .padding(horizontal = 14.dp, vertical = 8.dp),
        enter = slideInVertically(
            animationSpec = tween(durationMillis = 220, easing = FastOutSlowInEasing),
            initialOffsetY = { -it },
        ) + fadeIn(animationSpec = tween(durationMillis = 150)),
        exit = slideOutVertically(
            animationSpec = tween(durationMillis = 180, easing = FastOutSlowInEasing),
            targetOffsetY = { -it },
        ) + fadeOut(animationSpec = tween(durationMillis = 140)),
    ) {
        val alert = state.inAppAlert ?: renderedAlert
        if (alert != null) {
            GlassCard(
                modifier = Modifier.fillMaxWidth(),
                cornerRadius = 18.dp,
                contentPadding = 12.dp,
                onClick = {
                    onOpenConversation(alert.convId)
                },
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(34.dp)
                            .clip(CircleShape)
                            .background(palette.primaryContainer),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = BlinkIcons.BellRing,
                            contentDescription = null,
                            tint = palette.primary,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Text(
                                text = alert.title,
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.SemiBold,
                                color = palette.onSurface,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f, fill = false),
                            )
                            if (alert.unreadCount > 1) {
                                CountBadge(
                                    count = alert.unreadCount,
                                    containerColor = palette.primary,
                                    contentColor = palette.onPrimary,
                                    size = 18.dp,
                                    fontSize = 10.5.sp,
                                )
                            }
                        }
                        Text(
                            text = alert.preview,
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    IconButton(
                        onClick = { onDismiss() },
                        modifier = Modifier.size(28.dp),
                    ) {
                        Icon(
                            imageVector = BlinkIcons.X,
                            contentDescription = strings.actionCancel,
                            tint = palette.onSurfaceVariant,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }
        }
    }

}
