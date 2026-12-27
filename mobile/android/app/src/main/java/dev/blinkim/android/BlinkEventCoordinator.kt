package dev.blinkim.android

import android.os.SystemClock
import dev.blinkim.android.ui.i18n.BlinkStrings
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.blink_ffi.FfiBlinkEvent
import uniffi.blink_ffi.FfiConversationSummary
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiQuickDropSessionView
import uniffi.blink_ffi.FfiTrustLevel
import uniffi.blink_ffi.FfiUpdateStatusSnapshot

internal class BlinkEventCoordinator(
    private val scope: CoroutineScope,
    private val uiState: MutableStateFlow<BlinkUiState>,
    private val strings: () -> BlinkStrings,
    private val isForeground: () -> Boolean,
    private val onRefreshDevices: () -> Unit,
    private val onRefreshConversations: () -> List<FfiConversationSummary>?,
    private val onRefreshMessages: (ByteArray, Boolean) -> Unit,
    private val onInvalidateMessageCache: (ByteArray) -> Unit,
    private val onRefreshClipboard: () -> Unit,
    private val onRefreshTotpCodes: () -> Unit,
    private val onRefreshQuickDrop: () -> Unit,
    private val onHandleQuickDropTerminal: (FfiQuickDropSessionView) -> Unit,
    private val onHandleTransferProgress: (FfiBlinkEvent.TransferProgress, EventRefreshBatch<FfiMessageView>?) -> Unit,
    private val onUpdateStatusChanged: (FfiUpdateStatusSnapshot) -> Unit = {},
    private val onSystemNotify: (BlinkStrings, ByteArray, String, String, Int) -> Unit,
    private val onQuickDropNotify: (BlinkStrings, ByteArray, String, Int) -> Unit = { _, _, _, _ -> },
    private val onShowToast: (String) -> Unit,
    private val elapsedRealtimeMs: () -> Long = { SystemClock.elapsedRealtime() },
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
) {
    private val eventQueue = Channel<FfiBlinkEvent>(capacity = Channel.UNLIMITED)
    private val typingLock = Any()
    private val typingExpiryJobs = mutableMapOf<String, Job>()

    fun start() {
        scope.launch(ioDispatcher) {
            var lastRefreshFlushMs = Long.MIN_VALUE
            for (first in eventQueue) {
                if (!isCoalescedRefreshEvent(first)) {
                    runSafely { processImmediateEvent(first, batch = null) }
                    continue
                }
                val batch = EventRefreshBatch<FfiMessageView>()
                runSafely { accumulateRefreshEvent(first, batch) }
                val waitMs = computeCoalesceDelayMs(elapsedRealtimeMs(), lastRefreshFlushMs)
                if (waitMs > 0L) {
                    delay(waitMs)
                }
                var drained = 1
                while (drained < MAX_EVENT_BATCH_SIZE) {
                    val next = eventQueue.tryReceive().getOrNull() ?: break
                    drained += 1
                    if (isCoalescedRefreshEvent(next)) {
                        runSafely { accumulateRefreshEvent(next, batch) }
                    } else {
                        runSafely { processImmediateEvent(next, batch) }
                    }
                }
                if (!batch.isEmpty) {
                    runSafely { flushRefreshBatch(batch) }
                    lastRefreshFlushMs = elapsedRealtimeMs()
                }
            }
        }
    }

    fun enqueue(event: FfiBlinkEvent) {
        eventQueue.trySend(event)
    }

    fun clearTypingConversation(convKey: String) {
        val prefix = "$convKey:"
        val activeKeys: Set<String>
        synchronized(typingLock) {
            val iter = typingExpiryJobs.entries.iterator()
            var changed = false
            while (iter.hasNext()) {
                val e = iter.next()
                if (e.key.startsWith(prefix)) {
                    e.value.cancel()
                    iter.remove()
                    changed = true
                }
            }
            if (!changed) return
            activeKeys = typingExpiryJobs.keys.mapTo(mutableSetOf()) { it.substringBefore(':') }
        }
        uiState.update { it.copy(typingConvKeys = activeKeys) }
    }

    private fun isCoalescedRefreshEvent(event: FfiBlinkEvent): Boolean = when (event) {
        is FfiBlinkEvent.ConversationUpdated,
        is FfiBlinkEvent.MessageReceived,
        is FfiBlinkEvent.MessageStateChanged,
        is FfiBlinkEvent.MessageRecalled,
        is FfiBlinkEvent.ReactionUpdated,
        is FfiBlinkEvent.ClipboardSynced -> true
        is FfiBlinkEvent.DeviceDiscovered,
        is FfiBlinkEvent.DeviceOffline,
        is FfiBlinkEvent.PairingRequested,
        is FfiBlinkEvent.PairingFailed,
        is FfiBlinkEvent.DeviceVerified,
        is FfiBlinkEvent.TransferProgress,
        is FfiBlinkEvent.TypingIndicator,
        is FfiBlinkEvent.TotpVaultUpdated,
        is FfiBlinkEvent.SelfUpgradeRequested,
        is FfiBlinkEvent.SelfUpgradeDeclined,
        is FfiBlinkEvent.SelfClusterAutoLinked,
        is FfiBlinkEvent.SelfClusterMemberRevoked,
        is FfiBlinkEvent.QuickDropOffered,
        is FfiBlinkEvent.QuickDropUpdated,
        is FfiBlinkEvent.AppBackupRestored,
        is FfiBlinkEvent.UpdateStatusChanged -> false
    }

    private fun accumulateRefreshEvent(event: FfiBlinkEvent, batch: EventRefreshBatch<FfiMessageView>) {
        when (event) {
            is FfiBlinkEvent.ConversationUpdated -> batch.markConversationsDirty()
            is FfiBlinkEvent.MessageReceived -> {
                val msg = event.message
                val key = cacheKey(msg.convId)
                clearTypingPeer(key, cacheKey(msg.senderId))
                batch.markConversationTouched(key, msg.convId)
                batch.markConversationsDirty()
                val isSelf = msg.senderId.contentEquals(uiState.value.selfDeviceId)
                if (!isSelf && msg.msgType != MSG_TYPE_SYSTEM && !msg.isRecalled) {
                    batch.recordIncomingMessage(key, msg)
                }
            }
            is FfiBlinkEvent.MessageStateChanged -> {
                batch.markConversationTouched(cacheKey(event.convId), event.convId)
            }
            is FfiBlinkEvent.MessageRecalled -> {
                batch.markConversationTouched(cacheKey(event.convId), event.convId)
                batch.markConversationsDirty()
            }
            is FfiBlinkEvent.ReactionUpdated -> {
                batch.markConversationTouched(cacheKey(event.convId), event.convId)
            }
            is FfiBlinkEvent.ClipboardSynced -> {
                batch.markClipboardDirty()
                batch.markConversationsDirty()
            }
            else -> Unit
        }
    }

    private fun flushRefreshBatch(batch: EventRefreshBatch<FfiMessageView>) {
        val active = uiState.value.activeConvId
        val activeKey = active?.let(::cacheKey)
        val foreground = isForeground()
        var shouldRefreshActive = batch.refreshActiveMessages
        for ((key, convId) in batch.touchedConversations) {
            if (key == activeKey) {
                shouldRefreshActive = true
            } else {
                onInvalidateMessageCache(convId)
            }
        }
        if (shouldRefreshActive && active != null) {
            onRefreshMessages(active, foreground)
        }
        if (batch.refreshClipboard) {
            onRefreshClipboard()
        }
        val conversations = if (batch.refreshConversations || batch.hasIncomingMessages) {
            onRefreshConversations()
        } else {
            null
        }
        if (!batch.hasIncomingMessages) return
        val alerts = batch.resolveAlertsToDispatch { convKey ->
            decideMessageAlert(
                isSelf = false,
                isSystem = false,
                isRecalled = false,
                isForeground = foreground,
                isActiveConversation = convKey == activeKey,
            )
        }
        for (alert in alerts) {
            val conv = conversations?.firstOrNull { it.convId.contentEquals(alert.message.convId) }
            dispatchMessageAlert(alert.action, alert.message, conv)
        }
    }

    private fun processImmediateEvent(event: FfiBlinkEvent, batch: EventRefreshBatch<FfiMessageView>?) {
        when (event) {
            is FfiBlinkEvent.DeviceDiscovered -> {
                onRefreshDevices()
                val peer = event.device
                if (uiState.value.conversations.any {
                        it.convId.contentEquals(peer.directChatId) && it.title != peer.nickname
                    }
                ) ignoreResult(onRefreshConversations())
            }
            is FfiBlinkEvent.DeviceOffline -> onRefreshDevices()
            is FfiBlinkEvent.PairingRequested -> {
                val peerName = uiState.value.devices
                    .firstOrNull { it.deviceId.contentEquals(event.deviceId) }
                    ?.nickname ?: event.shortFingerprint
                uiState.update {
                    it.copy(
                        incomingPairing = IncomingPairingPrompt(
                            deviceId = event.deviceId,
                            shortFingerprint = event.shortFingerprint,
                            nickname = peerName,
                        ),
                    )
                }
            }
            is FfiBlinkEvent.PairingFailed -> {
                uiState.update { state ->
                    state.copy(
                        incomingPairing = state.incomingPairing?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        outgoingPairing = state.outgoingPairing?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        toastMessage = strings().toastPairFailed,
                    )
                }
            }
            is FfiBlinkEvent.SelfUpgradeRequested -> {
                onRefreshDevices()
                val peerName = uiState.value.devices
                    .firstOrNull { it.deviceId.contentEquals(event.deviceId) }
                    ?.nickname?.ifBlank { null } ?: event.shortFingerprint
                uiState.update {
                    it.copy(
                        incomingSelfUpgrade = SelfUpgradePrompt(
                            deviceId = event.deviceId,
                            shortFingerprint = event.shortFingerprint,
                            nickname = peerName,
                        ),
                        toastMessage = strings().toastSelfUpgradeRequested,
                    )
                }
            }
            is FfiBlinkEvent.SelfUpgradeDeclined -> {
                onRefreshDevices()
                uiState.update { state ->
                    val hadMatch = state.incomingSelfUpgrade?.deviceId?.contentEquals(event.deviceId) == true ||
                        state.outgoingSelfUpgrade?.deviceId?.contentEquals(event.deviceId) == true
                    state.copy(
                        incomingSelfUpgrade = state.incomingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        outgoingSelfUpgrade = state.outgoingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        toastMessage = if (hadMatch) strings().toastSelfUpgradeDeclined else state.toastMessage,
                    )
                }
            }
            is FfiBlinkEvent.SelfClusterAutoLinked -> {
                onRefreshDevices()
                ignoreResult(onRefreshConversations())
                onRefreshTotpCodes()
                val toast = strings().toastSelfClusterAutoLinked
                    .replace("{voucher}", event.viaDeviceName)
                    .replace("{device}", event.deviceName)
                uiState.update { state ->
                    state.copy(
                        incomingPairing = state.incomingPairing?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        outgoingPairing = state.outgoingPairing?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        incomingSelfUpgrade = state.incomingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        outgoingSelfUpgrade = state.outgoingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        toastMessage = toast,
                    )
                }
            }
            is FfiBlinkEvent.SelfClusterMemberRevoked -> {
                onRefreshDevices()
                ignoreResult(onRefreshConversations())
                val toast = strings().toastSelfClusterRevoked
                    .replace("{voucher}", event.viaDeviceName)
                    .replace("{device}", event.deviceName)
                uiState.update { state ->
                    state.copy(
                        incomingPairing = state.incomingPairing?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        outgoingPairing = state.outgoingPairing?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        incomingSelfUpgrade = state.incomingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        outgoingSelfUpgrade = state.outgoingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        toastMessage = toast,
                    )
                }
            }
            is FfiBlinkEvent.DeviceVerified -> {
                onRefreshDevices()
                ignoreResult(onRefreshConversations())
                if (event.trustLevel == FfiTrustLevel.SELF_CLUSTER) {
                    onRefreshTotpCodes()
                }
                uiState.update { state ->
                    val wasSelfUpgrade = state.incomingSelfUpgrade?.deviceId?.contentEquals(event.deviceId) == true ||
                        state.outgoingSelfUpgrade?.deviceId?.contentEquals(event.deviceId) == true
                    val toast = if (wasSelfUpgrade && event.trustLevel == FfiTrustLevel.SELF_CLUSTER) {
                        strings().toastSelfUpgradeSuccess
                    } else {
                        strings().toastPairVerified
                    }
                    state.copy(
                        incomingPairing = state.incomingPairing?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        outgoingPairing = state.outgoingPairing?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        incomingSelfUpgrade = state.incomingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        outgoingSelfUpgrade = state.outgoingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        pairingQrUri = null,
                        toastMessage = toast,
                    )
                }
            }
            is FfiBlinkEvent.TransferProgress -> onHandleTransferProgress(event, batch)
            is FfiBlinkEvent.TypingIndicator -> {
                if (!event.senderId.contentEquals(uiState.value.selfDeviceId)) {
                    updateTypingPeer(
                        convKey = cacheKey(event.convId),
                        senderKey = cacheKey(event.senderId),
                        isTyping = event.isTyping,
                    )
                }
            }
            is FfiBlinkEvent.TotpVaultUpdated -> onRefreshTotpCodes()
            is FfiBlinkEvent.QuickDropOffered -> {
                onRefreshQuickDrop()
                if (isForeground()) {
                    onShowToast(strings().qdReceivedToast(event.session.peerName))
                } else {
                    onQuickDropNotify(
                        strings(),
                        event.session.sessionId,
                        event.session.peerName,
                        event.session.files.size.coerceAtLeast(1),
                    )
                }
            }
            is FfiBlinkEvent.QuickDropUpdated -> {
                onRefreshQuickDrop()
                onHandleQuickDropTerminal(event.session)
            }
            is FfiBlinkEvent.AppBackupRestored -> {
                if (event.report.restartRequired) {
                    uiState.update { it.copy(appBackupRestartRequired = true) }
                    onShowToast(strings().appBackupRestartNotice)
                } else {
                    onRefreshDevices()
                    ignoreResult(onRefreshConversations())
                    onRefreshClipboard()
                    onRefreshTotpCodes()
                    uiState.value.activeConvId?.let { onRefreshMessages(it, isForeground()) }
                    onShowToast(strings().appBackupMergeSuccess)
                }
            }
            is FfiBlinkEvent.UpdateStatusChanged -> onUpdateStatusChanged(event.status)
            else -> Unit
        }
    }

    private fun updateTypingPeer(convKey: String, senderKey: String, isTyping: Boolean) {
        val entryKey = "$convKey:$senderKey"
        val activeKeys: Set<String>
        synchronized(typingLock) {
            typingExpiryJobs.remove(entryKey)?.cancel()
            if (isTyping) {
                typingExpiryJobs[entryKey] = scope.launch {
                    delay(TYPING_EXPIRY_MS)
                    clearTypingPeer(convKey, senderKey)
                }
            }
            activeKeys = typingExpiryJobs.keys.mapTo(mutableSetOf()) { it.substringBefore(':') }
        }
        uiState.update { if (it.typingConvKeys == activeKeys) it else it.copy(typingConvKeys = activeKeys) }
    }

    private fun clearTypingPeer(convKey: String, senderKey: String) {
        updateTypingPeer(convKey, senderKey, isTyping = false)
    }

    private fun dispatchMessageAlert(
        action: MessageAlertAction,
        msg: FfiMessageView,
        conv: FfiConversationSummary?,
    ) {
        val s = strings()
        val senderName = uiState.value.devices
            .firstOrNull { it.deviceId.contentEquals(msg.senderId) }
            ?.nickname?.takeIf { it.isNotBlank() }
            ?: msg.senderFingerprint.takeIf { it.isNotBlank() }
        val title = conv?.title?.takeIf { it.isNotBlank() } ?: senderName ?: s.navMessages
        val fileName = msg.file?.fileName ?: msg.image?.fileName
        val basePreview = formatNotificationPreview(
            plainText = msg.plainText,
            msgType = msg.msgType,
            fileName = fileName,
            imageLabel = s.notifPreviewImage,
            fileLabel = s.notifPreviewFile,
            clipboardLabel = s.notifPreviewClipboard,
            fallbackLabel = s.notifPreviewFallback,
        )
        val body = if (conv?.convType == ConversationType.GROUP && senderName != null) {
            "$senderName: $basePreview"
        } else {
            basePreview
        }
        val unreadCount = conv?.unreadCount?.toInt()?.coerceAtLeast(1) ?: 1
        when (action) {
            MessageAlertAction.SYSTEM_NOTIFICATION -> {
                onSystemNotify(s, msg.convId, title, body, unreadCount)
            }
            MessageAlertAction.IN_APP_BANNER -> {
                uiState.update {
                    it.copy(
                        inAppAlert = InAppMessageAlert(
                            convId = msg.convId,
                            title = title,
                            preview = body,
                            unreadCount = unreadCount,
                            timestampMs = elapsedRealtimeMs(),
                        ),
                    )
                }
            }
            else -> Unit
        }
    }
}
