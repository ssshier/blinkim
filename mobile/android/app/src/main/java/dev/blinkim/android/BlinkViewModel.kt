package dev.blinkim.android

import android.app.Application
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.SystemClock
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.provider.Settings
import android.webkit.MimeTypeMap
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.i18n.blinkStringsFor
import dev.blinkim.android.ui.theme.DshAccent
import dev.blinkim.android.ui.theme.ThemeMode
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.blink_ffi.FfiAppLifecycleState
import uniffi.blink_ffi.FfiBlinkClient
import uniffi.blink_ffi.FfiBlinkConfig
import uniffi.blink_ffi.FfiBlinkEvent
import uniffi.blink_ffi.FfiBlinkEventListener
import uniffi.blink_ffi.FfiBlobStorageStats
import uniffi.blink_ffi.FfiClipboardItemRecord
import uniffi.blink_ffi.FfiConversationSummary
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiQuickDropSessionView
import uniffi.blink_ffi.FfiSearchHit
import uniffi.blink_ffi.FfiTotpCodeView
import uniffi.blink_ffi.FfiTotpParsedPreview
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.LinkedHashMap
import java.util.Locale
import java.util.concurrent.atomic.AtomicLong
import uniffi.blink_ffi.FfiConversationType
import uniffi.blink_ffi.FfiMsgType
import uniffi.blink_ffi.FfiQuickDropDirection
import uniffi.blink_ffi.FfiQuickDropReceivePolicy
import uniffi.blink_ffi.FfiQuickDropStatus
import uniffi.blink_ffi.FfiTotpAlgorithm
import uniffi.blink_ffi.FfiTrustLevel

// Raw values exported by blink_core::ConversationType via UniFFI.
internal object ConversationType {
    val CHAT = FfiConversationType.CHAT
    val GROUP = FfiConversationType.GROUP
    val SELF_CLUSTER = FfiConversationType.SELF_CLUSTER
}

enum class ChatFilter { ALL, UNREAD, GROUPS, SELF_DEVICES }
enum class ClipboardFilter { ALL, TEXT, FILES }
enum class ToolboxTool { QUICK_DROP, TOTP, CLIPBOARD }

data class PendingTotpPreview(
    val uri: String,
    val preview: FfiTotpParsedPreview,
    val fetchedAtSec: Long,
)

data class IncomingPairingPrompt(
    val deviceId: ByteArray,
    val shortFingerprint: String,
    val nickname: String,
)

data class OutgoingPairingState(
    val deviceId: ByteArray,
    val nickname: String,
    val pin: String,
)

data class SelfUpgradePrompt(
    val deviceId: ByteArray,
    val shortFingerprint: String,
    val nickname: String,
)

data class ReadyFile(val key: String, val messageId: String, val name: String, val source: File)

data class InAppMessageAlert(
    val convId: ByteArray,
    val title: String,
    val preview: String,
    val unreadCount: Int,
    val timestampMs: Long,
)

data class PendingShare(
    val text: String? = null,
    val uris: List<Uri> = emptyList(),
) {
    val isEmpty: Boolean get() = text.isNullOrBlank() && uris.isEmpty()
}

data class BlinkUiState(
    val isReady: Boolean = false,
    val initError: String? = null,
    val toastMessage: String? = null,
    val inAppAlert: InAppMessageAlert? = null,
    val selfDeviceId: ByteArray = ByteArray(0),
    val selfFingerprint: String = "----",
    val localPort: Int = 0,
    val deviceName: String = "",
    val conversations: List<FfiConversationSummary> = emptyList(),
    val activeConvId: ByteArray? = null,
    val messages: List<FfiMessageView> = emptyList(),
    val isLoadingMessages: Boolean = false,
    val hasMoreMessages: Boolean = false,
    val isLoadingOlderMessages: Boolean = false,
    val replyTarget: FfiMessageView? = null,
    val drafts: Map<String, String> = emptyMap(),
    val searchQuery: String = "",
    val searchHits: List<FfiSearchHit> = emptyList(),
    val chatFilter: ChatFilter = ChatFilter.ALL,
    val devices: List<FfiDeviceInfo> = emptyList(),
    val deviceSearchQuery: String = "",
    val incomingPairing: IncomingPairingPrompt? = null,
    val outgoingPairing: OutgoingPairingState? = null,
    val incomingSelfUpgrade: SelfUpgradePrompt? = null,
    val outgoingSelfUpgrade: SelfUpgradePrompt? = null,
    val pairingQrUri: String? = null,
    val pairingQrAllowSelf: Boolean = true,
    val isProcessingBackup: Boolean = false,
    val activeToolboxTool: ToolboxTool? = null,
    val quickDropSessions: List<FfiQuickDropSessionView> = emptyList(),
    val quickDropPolicy: FfiQuickDropReceivePolicy = FfiQuickDropReceivePolicy.AUTO_ACCEPT_SELF,
    val quickDropTargetDeviceId: ByteArray? = null,
    val isSendingQuickDrop: Boolean = false,
    val totpCodes: List<FfiTotpCodeView> = emptyList(),
    val totpFetchedAtSec: Long = 0L,
    val totpSearchQuery: String = "",
    val totpMasked: Boolean = false,
    val totpPendingPreview: PendingTotpPreview? = null,
    val clipboardItems: List<FfiClipboardItemRecord> = emptyList(),
    val clipSearchQuery: String = "",
    val clipFilter: ClipboardFilter = ClipboardFilter.ALL,
    val downloading: Set<String> = emptySet(),
    val readyFiles: List<ReadyFile> = emptyList(),
    val fileLocations: Map<String, Uri> = emptyMap(),
    val transferProgress: Map<String, Pair<Int, Int>> = emptyMap(),
    val transferSpeed: Map<String, Long> = emptyMap(),
    val autoClipboardSync: Boolean = false,
    val keepAliveEnabled: Boolean = false,
    val storageStats: FfiBlobStorageStats? = null,
    val isCleaningCache: Boolean = false,
    val pendingShare: PendingShare? = null,
    val forwardMessageId: ByteArray? = null,
    val typingConvKeys: Set<String> = emptySet(),
    val themeMode: ThemeMode = ThemeMode.SYSTEM,
    val accent: DshAccent = DshAccent.MIST,
    val locale: BlinkLocale = BlinkLocale.ZH_CN,
) {
    val activeConversation: FfiConversationSummary?
        get() = activeConvId?.let { id -> conversations.firstOrNull { it.convId.contentEquals(id) } }

    val onlinePeerCount: Int
        get() = devices.count { it.online }

    fun isPeerOnline(convId: ByteArray): Boolean =
        devices.any { it.online && it.directChatId.contentEquals(convId) }

    fun isConversationTyping(convId: ByteArray?): Boolean =
        convId != null && convId.toHexPrefix(convId.size) in typingConvKeys

    val totalUnreadCount: Int
        get() = conversations.sumOf { it.unreadCount.toInt() }
}

class BlinkViewModel(application: Application) : AndroidViewModel(application) {
    private val adapters = BlinkAndroidAdapters(application)
    private val locations = application.getSharedPreferences("download_locations", Context.MODE_PRIVATE)
    private val uiPrefs = application.getSharedPreferences(PREFS_UI, Context.MODE_PRIVATE)
    private val draftPrefs = application.getSharedPreferences(PREFS_DRAFTS, Context.MODE_PRIVATE)
    private var client: FfiBlinkClient? = null
    private var searchJob: Job? = null
    private val downloadJobsLock = Any()
    private val downloadJobs = mutableMapOf<String, Job>()
    private val transferSamples = mutableMapOf<String, Pair<Int, Long>>()
    private val eventQueue = Channel<FfiBlinkEvent>(capacity = Channel.UNLIMITED)
    private val openRequestSeq = AtomicLong(0L)
    private val messageCacheLock = Any()
    private val convRefreshLock = Any()
    private val deviceRefreshLock = Any()
    private val msgRefreshLock = Any()
    private val messageCache = object : LinkedHashMap<String, MessagePage<FfiMessageView>>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, MessagePage<FfiMessageView>>?): Boolean =
            size > MAX_CACHED_CONVERSATIONS
    }
    @Volatile private var isForeground: Boolean = true
    @Volatile private var pendingNotificationConvId: ByteArray? = null
    private val typingLock = Any()
    private val typingExpiryJobs = mutableMapOf<String, Job>()
    private var lastTypingConvKey: String? = null
    private var lastTypingConvId: ByteArray? = null
    private var lastTypingSentAtMs: Long = 0L

    private val _uiState = MutableStateFlow(
        BlinkUiState(
            drafts = loadStoredDrafts(),
            autoClipboardSync = uiPrefs.getBoolean(KEY_AUTO_CLIPBOARD_SYNC, false),
            keepAliveEnabled = uiPrefs.getBoolean(KEY_KEEP_ALIVE, false),
            themeMode = parseStoredEnum(uiPrefs.getString(KEY_THEME_MODE, null), enumValues(), ThemeMode.SYSTEM),
            accent = parseStoredEnum(uiPrefs.getString(KEY_ACCENT, null), enumValues(), DshAccent.MIST),
            locale = parseStoredEnum(uiPrefs.getString(KEY_LOCALE, null), enumValues(), BlinkLocale.ZH_CN),
        )
    )
    val uiState: StateFlow<BlinkUiState> = _uiState.asStateFlow()

    init {
        BlinkNotifications.ensureChannel(application, strings())
        startEventConsumer()
        startEngine()
    }

    private fun loadStoredDrafts(): Map<String, String> =
        draftPrefs.all.entries.mapNotNull { (key, value) ->
            val text = (value as? String)?.let(::normalizeDraftText) ?: return@mapNotNull null
            key to text
        }.toMap()

    private fun startEventConsumer() {
        viewModelScope.launch(Dispatchers.IO) {
            var lastRefreshFlushMs = Long.MIN_VALUE
            for (first in eventQueue) {
                if (!isCoalescedRefreshEvent(first)) {
                    runCatching { processImmediateEvent(first, batch = null) }
                    continue
                }
                val batch = EventRefreshBatch<FfiMessageView>()
                runCatching { accumulateRefreshEvent(first, batch) }
                val waitMs = computeCoalesceDelayMs(SystemClock.elapsedRealtime(), lastRefreshFlushMs)
                if (waitMs > 0L) {
                    delay(waitMs)
                }
                var drained = 1
                while (drained < MAX_EVENT_BATCH_SIZE) {
                    val next = eventQueue.tryReceive().getOrNull() ?: break
                    drained += 1
                    if (isCoalescedRefreshEvent(next)) {
                        runCatching { accumulateRefreshEvent(next, batch) }
                    } else {
                        runCatching { processImmediateEvent(next, batch) }
                    }
                }
                if (!batch.isEmpty) {
                    runCatching { flushRefreshBatch(batch) }
                    lastRefreshFlushMs = SystemClock.elapsedRealtime()
                }
            }
        }
    }

    private fun strings() = blinkStringsFor(_uiState.value.locale)

    private fun startEngine() {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                adapters.acquireMulticastLock()
                val deviceName = runCatching {
                    Settings.Global.getString(getApplication<Application>().contentResolver, Settings.Global.DEVICE_NAME)
                }.getOrNull()?.trim().orEmpty().ifBlank {
                    "${Build.MANUFACTURER} ${Build.MODEL}".trim().ifBlank { "Android" }
                }
                val dataDir = File(getApplication<Application>().filesDir, "blinkim-db").absolutePath
                val cfg = FfiBlinkConfig(
                    dataDir = dataDir,
                    deviceName = deviceName,
                    listenPort = 0u,
                    autoDownloadLimit = 25u * 1024u * 1024u,
                )
                val engine = FfiBlinkClient.start(cfg, adapters)
                if (uiPrefs.getBoolean(KEY_AUTO_CLIPBOARD_SYNC, false)) {
                    runCatching { engine.setAutoClipboardSync(true) }
                }
                client = engine

                engine.subscribeEvents(object : FfiBlinkEventListener {
                    override fun onEvent(event: FfiBlinkEvent) {
                        handleEngineEvent(event)
                    }
                })

                adapters.registerNetworkObserver {
                    viewModelScope.launch(Dispatchers.IO) {
                        runCatching { client?.onNetworkChanged() }
                    }
                }

                _uiState.update {
                    it.copy(
                        isReady = true,
                        initError = null,
                        deviceName = engine.deviceName(),
                        selfDeviceId = engine.selfDeviceId(),
                        selfFingerprint = engine.selfFingerprint(),
                        localPort = engine.localPort().toInt(),
                        autoClipboardSync = engine.autoClipboardSync(),
                    )
                }
                refreshConversations()
                refreshDevices()
                refreshClipboard()
                refreshTotpCodesSync(engine)
                val pending = pendingNotificationConvId
                if (pending != null) {
                    pendingNotificationConvId = null
                    openConversation(pending)
                } else {
                    _uiState.value.activeConvId?.let { refreshMessages(it, markRead = isForeground) }
                }
            } catch (t: Throwable) {
                _uiState.update {
                    it.copy(
                        isReady = false,
                        initError = t.message ?: t.javaClass.simpleName,
                    )
                }
            }
        }
    }

    fun setDeviceName(name: String?) {
        viewModelScope.launch(Dispatchers.IO) {
            val engine = client ?: return@launch
            runCatching { engine.setDeviceName(name) }
                .onSuccess { saved ->
                    _uiState.update { it.copy(deviceName = saved, toastMessage = strings().nameSaved) }
                }
                .onFailure { error ->
                    _uiState.update { it.copy(toastMessage = error.message ?: strings().invalidName) }
                }
        }
    }

    private fun handleEngineEvent(event: FfiBlinkEvent) {
        eventQueue.trySend(event)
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
        is FfiBlinkEvent.QuickDropUpdated -> false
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
                val isSelf = msg.senderId.contentEquals(_uiState.value.selfDeviceId)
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
        val active = _uiState.value.activeConvId
        val activeKey = active?.let(::cacheKey)
        val foreground = isForeground
        var shouldRefreshActive = batch.refreshActiveMessages
        for ((key, convId) in batch.touchedConversations) {
            if (key == activeKey) {
                shouldRefreshActive = true
            } else {
                invalidateMessageCache(convId)
            }
        }
        if (shouldRefreshActive && active != null) {
            refreshMessages(active, markRead = foreground)
        }
        if (batch.refreshClipboard) {
            refreshClipboard()
        }
        val conversations = if (batch.refreshConversations || batch.hasIncomingMessages) {
            refreshConversations()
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
                refreshDevices()
                val peer = event.device
                if (_uiState.value.conversations.any {
                        it.convId.contentEquals(peer.directChatId) && it.title != peer.nickname
                    }) refreshConversations()
            }
            is FfiBlinkEvent.DeviceOffline -> refreshDevices()
            is FfiBlinkEvent.PairingRequested -> {
                val peerName = _uiState.value.devices
                    .firstOrNull { it.deviceId.contentEquals(event.deviceId) }
                    ?.nickname ?: event.shortFingerprint
                _uiState.update {
                    it.copy(
                        incomingPairing = IncomingPairingPrompt(
                            deviceId = event.deviceId,
                            shortFingerprint = event.shortFingerprint,
                            nickname = peerName,
                        )
                    )
                }
            }
            is FfiBlinkEvent.PairingFailed -> {
                _uiState.update { state ->
                    state.copy(
                        incomingPairing = state.incomingPairing?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        outgoingPairing = state.outgoingPairing?.takeUnless { it.deviceId.contentEquals(event.deviceId) },
                        toastMessage = strings().toastPairFailed,
                    )
                }
            }
            is FfiBlinkEvent.SelfUpgradeRequested -> {
                refreshDevices()
                val peerName = _uiState.value.devices
                    .firstOrNull { it.deviceId.contentEquals(event.deviceId) }
                    ?.nickname?.ifBlank { null } ?: event.shortFingerprint
                _uiState.update {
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
                refreshDevices()
                _uiState.update { state ->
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
                refreshDevices()
                refreshConversations()
                refreshTotpCodes()
                val toast = strings().toastSelfClusterAutoLinked
                    .replace("{voucher}", event.viaDeviceName)
                    .replace("{device}", event.deviceName)
                _uiState.update { state ->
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
                refreshDevices()
                refreshConversations()
                val toast = strings().toastSelfClusterRevoked
                    .replace("{voucher}", event.viaDeviceName)
                    .replace("{device}", event.deviceName)
                _uiState.update { state ->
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
                refreshDevices()
                refreshConversations()
                if (event.trustLevel == FfiTrustLevel.SELF_CLUSTER) {
                    refreshTotpCodes()
                }
                _uiState.update { state ->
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
            is FfiBlinkEvent.TransferProgress -> {
                val key = event.blake3Hash.toHexPrefix(32)
                val received = event.receivedChunks.toInt()
                val total = event.totalChunks.toInt()
                val done = total > 0 && received >= total
                val speedBps: Long? = if (done) {
                    synchronized(transferSamples) { transferSamples.remove(key) }
                    null
                } else {
                    val now = SystemClock.elapsedRealtime()
                    synchronized(transferSamples) {
                        val prev = transferSamples[key]
                        if (prev == null) {
                            transferSamples[key] = received to now
                            null
                        } else {
                            val dtMs = now - prev.second
                            val delta = received - prev.first
                            if (dtMs >= 150L && delta > 0) {
                                transferSamples[key] = received to now
                                val inst = (delta.toDouble() * TRANSFER_CHUNK_BYTES * 1000.0) / dtMs
                                val old = _uiState.value.transferSpeed[key]
                                if (old != null) (old * 0.6 + inst * 0.4).toLong() else inst.toLong()
                            } else null
                        }
                    }
                }
                _uiState.update { state ->
                    val next = state.transferProgress.toMutableMap()
                    val nextSpeed = state.transferSpeed.toMutableMap()
                    if (done) {
                        next.remove(key)
                        nextSpeed.remove(key)
                    } else {
                        next[key] = received to total
                        if (speedBps != null) nextSpeed[key] = speedBps
                    }
                    state.copy(transferProgress = next, transferSpeed = nextSpeed)
                }
                if (done) {
                    if (batch != null) {
                        batch.markActiveMessagesDirty()
                    } else {
                        _uiState.value.activeConvId?.let { refreshMessages(it, markRead = isForeground) }
                    }
                }
            }
            is FfiBlinkEvent.TypingIndicator -> {
                if (!event.senderId.contentEquals(_uiState.value.selfDeviceId)) {
                    updateTypingPeer(
                        convKey = cacheKey(event.convId),
                        senderKey = cacheKey(event.senderId),
                        isTyping = event.isTyping,
                    )
                }
            }
            is FfiBlinkEvent.TotpVaultUpdated -> refreshTotpCodes()
            is FfiBlinkEvent.QuickDropOffered -> {
                refreshQuickDrop()
                showToast(strings().qdReceivedToast(event.session.peerName))
            }
            is FfiBlinkEvent.QuickDropUpdated -> {
                refreshQuickDrop()
                handleQuickDropTerminal(event.session)
            }
            else -> Unit
        }
    }

    private fun updateTypingPeer(convKey: String, senderKey: String, isTyping: Boolean) {
        val entryKey = "$convKey:$senderKey"
        val activeKeys: Set<String>
        synchronized(typingLock) {
            typingExpiryJobs.remove(entryKey)?.cancel()
            if (isTyping) {
                typingExpiryJobs[entryKey] = viewModelScope.launch {
                    delay(TYPING_EXPIRY_MS)
                    clearTypingPeer(convKey, senderKey)
                }
            }
            activeKeys = typingExpiryJobs.keys.mapTo(mutableSetOf()) { it.substringBefore(':') }
        }
        _uiState.update { if (it.typingConvKeys == activeKeys) it else it.copy(typingConvKeys = activeKeys) }
    }

    private fun clearTypingPeer(convKey: String, senderKey: String) {
        updateTypingPeer(convKey, senderKey, isTyping = false)
    }

    private fun clearTypingConversation(convKey: String) {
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
        _uiState.update { it.copy(typingConvKeys = activeKeys) }
    }

    private fun dispatchMessageAlert(
        action: MessageAlertAction,
        msg: FfiMessageView,
        conv: FfiConversationSummary?,
    ) {
        val s = strings()
        val senderName = _uiState.value.devices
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
                BlinkNotifications.notifyMessage(
                    context = getApplication(),
                    strings = s,
                    convId = msg.convId,
                    title = title,
                    body = body,
                    unreadCount = unreadCount,
                )
            }
            MessageAlertAction.IN_APP_BANNER -> {
                _uiState.update {
                    it.copy(
                        inAppAlert = InAppMessageAlert(
                            convId = msg.convId,
                            title = title,
                            preview = body,
                            unreadCount = unreadCount,
                            timestampMs = SystemClock.elapsedRealtime(),
                        )
                    )
                }
            }
            else -> Unit
        }
    }

    fun refreshAll() {
        viewModelScope.launch(Dispatchers.IO) {
            refreshConversations()
            refreshDevices()
            refreshClipboard()
            client?.let { refreshTotpCodesSync(it) }
            _uiState.value.activeConvId?.let { refreshMessages(it) }
        }
    }

    private fun cacheKey(convId: ByteArray): String = convId.toHexPrefix(convId.size)

    private fun getCachedMessages(convId: ByteArray): MessagePage<FfiMessageView>? =
        synchronized(messageCacheLock) { messageCache[cacheKey(convId)] }

    private fun putCachedMessages(convId: ByteArray, page: MessagePage<FfiMessageView>) {
        synchronized(messageCacheLock) { messageCache[cacheKey(convId)] = page }
    }

    private fun invalidateMessageCache(convId: ByteArray) {
        synchronized(messageCacheLock) { messageCache.remove(cacheKey(convId)) }
    }

    private fun resolveFileLocations(list: List<FfiMessageView>): Map<String, Uri> =
        list.mapNotNull { msg ->
            if (msg.file == null) return@mapNotNull null
            val id = msg.msgId.toHexPrefix(16)
            locations.getString(id, null)?.let { id to Uri.parse(it) }
        }.toMap()

    private fun refreshConversations(): List<FfiConversationSummary>? = synchronized(convRefreshLock) {
        val engine = client ?: return null
        var latest: List<FfiConversationSummary>? = null
        runCatching { engine.listConversations() }.onSuccess { list ->
            latest = list
            _uiState.update { it.copy(conversations = list) }
        }
        latest
    }

    private fun refreshDevices(): Unit = synchronized(deviceRefreshLock) {
        val engine = client ?: return
        runCatching { engine.listDiscoveredDevices() }.onSuccess { list ->
            _uiState.update { it.copy(devices = list) }
        }
    }

    private fun refreshMessages(convId: ByteArray, markRead: Boolean = isForeground): Unit =
        synchronized(msgRefreshLock) {
        val engine = client ?: return
        val currentState = _uiState.value
        val currentCount = if (currentState.activeConvId?.contentEquals(convId) == true) {
            currentState.messages.size
        } else {
            getCachedMessages(convId)?.items?.size ?: 0
        }
        val limit = computeRefreshMessageLimit(currentCount)
        runCatching { engine.listMessages(convId, null, (limit + 1).toUInt()) }.onSuccess { raw ->
            val page = sliceNewestPage(raw, limit)
            putCachedMessages(convId, page)
            val folders = resolveFileLocations(page.items)
            _uiState.update { state ->
                if (state.activeConvId?.contentEquals(convId) == true) {
                    state.copy(
                        messages = page.items,
                        fileLocations = folders,
                        isLoadingMessages = false,
                        hasMoreMessages = page.hasMore,
                    )
                } else state
            }
            if (!markRead || !isForeground || _uiState.value.activeConvId?.contentEquals(convId) != true) return
            page.items.lastOrNull()?.let { last ->
                runCatching { engine.markRead(convId, last.hlcTs) }
            }
        }
    }

    fun loadOlderMessages() {
        val engine = client ?: return
        val snapshot = _uiState.value
        val convId = snapshot.activeConvId ?: return
        if (snapshot.isLoadingOlderMessages || !snapshot.hasMoreMessages) return
        val oldestHlc = snapshot.messages.firstOrNull()?.hlcTs ?: return
        _uiState.update { state ->
            if (state.activeConvId?.contentEquals(convId) == true) {
                state.copy(isLoadingOlderMessages = true)
            } else state
        }
        viewModelScope.launch(Dispatchers.IO) {
            synchronized(msgRefreshLock) {
                val res = runCatching {
                    engine.listMessages(convId, oldestHlc, (MESSAGE_PAGE_SIZE + 1).toUInt())
                }.getOrNull()
                if (res == null) {
                    _uiState.update { it.copy(isLoadingOlderMessages = false) }
                    return@synchronized
                }
                val page = sliceNewestPage(res, MESSAGE_PAGE_SIZE)
                var mergedForCache: List<FfiMessageView>? = null
                _uiState.update { state ->
                    if (state.activeConvId?.contentEquals(convId) != true) {
                        return@update state.copy(isLoadingOlderMessages = false)
                    }
                    val merged = prependOlderMessages(page.items, state.messages) { it.msgId.toHexPrefix(16) }
                    mergedForCache = merged
                    state.copy(
                        messages = merged,
                        fileLocations = resolveFileLocations(merged),
                        hasMoreMessages = page.hasMore,
                        isLoadingOlderMessages = false,
                    )
                }
                mergedForCache?.let { merged ->
                    putCachedMessages(convId, MessagePage(merged, page.hasMore))
                }
            }
        }
    }

    private fun refreshClipboard() {
        val engine = client ?: return
        runCatching { engine.listClipboardItems(50u) }.onSuccess { list ->
            _uiState.update { it.copy(clipboardItems = list) }
        }
    }

    private fun refreshTotpCodesSync(engine: FfiBlinkClient) {
        val nowSec = System.currentTimeMillis() / 1000L
        runCatching { engine.listTotpCodes(nowSec.toULong()) }.onSuccess { list ->
            _uiState.update { it.copy(totpCodes = list, totpFetchedAtSec = nowSec) }
        }
    }

    fun refreshTotpCodes() {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            refreshTotpCodesSync(engine)
        }
    }

    fun openToolboxTool(tool: ToolboxTool) {
        _uiState.update { it.copy(activeToolboxTool = tool) }
        when (tool) {
            ToolboxTool.TOTP -> refreshTotpCodes()
            ToolboxTool.QUICK_DROP -> refreshQuickDrop()
            ToolboxTool.CLIPBOARD -> Unit
        }
    }

    fun closeToolboxTool() {
        _uiState.update { it.copy(activeToolboxTool = null) }
    }

    private val quickDropExportedSessions = java.util.Collections.synchronizedSet(mutableSetOf<String>())
    private val quickDropStagingDirs = java.util.concurrent.ConcurrentHashMap<String, File>()

    fun refreshQuickDrop() {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            val sessions = runCatching { engine.listQuickDropSessions() }.getOrDefault(emptyList())
            val policy = runCatching { engine.quickDropReceivePolicy() }.getOrDefault(FfiQuickDropReceivePolicy.AUTO_ACCEPT_SELF)
            _uiState.update { it.copy(quickDropSessions = sessions, quickDropPolicy = policy) }
        }
    }

    fun selectQuickDropTarget(deviceId: ByteArray) {
        _uiState.update { it.copy(quickDropTargetDeviceId = deviceId) }
    }

    fun setQuickDropPolicy(policy: FfiQuickDropReceivePolicy) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.setQuickDropReceivePolicy(policy) }.onSuccess {
                _uiState.update { it.copy(quickDropPolicy = policy) }
            }
        }
    }

    fun sendQuickDropUris(targetDeviceId: ByteArray, uris: List<Uri>) {
        val engine = client ?: return
        if (uris.isEmpty()) return
        _uiState.update { it.copy(isSendingQuickDrop = true, quickDropTargetDeviceId = targetDeviceId) }
        viewModelScope.launch(Dispatchers.IO) {
            val app = getApplication<Application>()
            val stageDir = File(app.cacheDir, "quickdrop_out/${java.util.UUID.randomUUID()}").apply { mkdirs() }
            try {
                val stagedPaths = mutableListOf<String>()
                for (uri in uris) {
                    val rawName = File(resolveDisplayName(app, uri)).name
                    val baseName = if (rawName.isNotBlank() && rawName != "." && rawName != "..") rawName else "file"
                    val mime = app.contentResolver.getType(uri)
                    val suffix = if (File(baseName).extension.isEmpty() && mime?.startsWith("image/") == true) {
                        MimeTypeMap.getSingleton().getExtensionFromMimeType(mime)
                    } else null
                    val finalName = if (suffix == null) baseName else "$baseName.$suffix"
                    val outFile = uniqueStagingFile(stageDir, finalName)
                    app.contentResolver.openInputStream(uri)?.use { input ->
                        outFile.outputStream().use { output -> input.copyTo(output, bufferSize = 256 * 1024) }
                    } ?: continue
                    stagedPaths.add(outFile.absolutePath)
                }
                if (stagedPaths.isEmpty()) error("No readable files selected")
                val session = engine.sendQuickDrop(targetDeviceId, stagedPaths)
                quickDropStagingDirs[cacheKey(session.sessionId)] = stageDir
                refreshQuickDrop()
                showToast(strings().qdSentToast)
            } catch (err: Exception) {
                stageDir.deleteRecursively()
                showToast(err.message ?: "Quick Drop failed")
            } finally {
                _uiState.update { it.copy(isSendingQuickDrop = false) }
            }
        }
    }

    fun sendQuickDropFolder(targetDeviceId: ByteArray, treeUri: Uri) {
        val engine = client ?: return
        _uiState.update { it.copy(isSendingQuickDrop = true, quickDropTargetDeviceId = targetDeviceId) }
        viewModelScope.launch(Dispatchers.IO) {
            val app = getApplication<Application>()
            val stageDir = File(app.cacheDir, "quickdrop_out/${java.util.UUID.randomUUID()}").apply { mkdirs() }
            try {
                val docId = DocumentsContract.getTreeDocumentId(treeUri)
                val rootDocUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, docId)
                val rootName = File(resolveDisplayName(app, rootDocUri)).name.ifBlank { "folder" }
                val rootOut = File(stageDir, rootName).apply { mkdirs() }
                val copied = copyDocumentTree(app, treeUri, docId, rootOut)
                if (copied == 0) error("Selected folder is empty")
                val session = engine.sendQuickDrop(targetDeviceId, listOf(rootOut.absolutePath))
                quickDropStagingDirs[cacheKey(session.sessionId)] = stageDir
                refreshQuickDrop()
                showToast(strings().qdSentToast)
            } catch (err: Exception) {
                stageDir.deleteRecursively()
                showToast(err.message ?: "Quick Drop folder failed")
            } finally {
                _uiState.update { it.copy(isSendingQuickDrop = false) }
            }
        }
    }

    private fun copyDocumentTree(app: Application, treeUri: Uri, parentDocId: String, destDir: File): Int {
        val childrenUri = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, parentDocId)
        val projection = arrayOf(
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_MIME_TYPE,
        )
        var count = 0
        app.contentResolver.query(childrenUri, projection, null, null, null)?.use { cursor ->
            while (cursor.moveToNext()) {
                val childId = cursor.getString(0) ?: continue
                val rawName = cursor.getString(1)?.let { File(it).name } ?: continue
                if (rawName.isBlank() || rawName == "." || rawName == "..") continue
                val mime = cursor.getString(2).orEmpty()
                if (mime == DocumentsContract.Document.MIME_TYPE_DIR) {
                    val subDir = File(destDir, rawName).apply { mkdirs() }
                    count += copyDocumentTree(app, treeUri, childId, subDir)
                } else {
                    val docUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, childId)
                    val outFile = uniqueStagingFile(destDir, rawName)
                    app.contentResolver.openInputStream(docUri)?.use { input ->
                        outFile.outputStream().use { output -> input.copyTo(output, bufferSize = 256 * 1024) }
                        count += 1
                    }
                }
            }
        }
        return count
    }

    private fun uniqueStagingFile(dir: File, name: String): File {
        var candidate = File(dir, name)
        if (!candidate.exists()) return candidate
        val dot = name.lastIndexOf('.')
        val stem = if (dot > 0) name.substring(0, dot) else name
        val ext = if (dot > 0) name.substring(dot) else ""
        var idx = 1
        while (candidate.exists()) {
            candidate = File(dir, "$stem ($idx)$ext")
            idx += 1
        }
        return candidate
    }

    fun respondQuickDrop(sessionId: ByteArray, accept: Boolean) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.respondQuickDrop(sessionId, accept, null) }
                .onSuccess { refreshQuickDrop() }
                .onFailure { err -> showToast(err.message ?: "Quick Drop error") }
        }
    }

    fun cancelQuickDrop(sessionId: ByteArray) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.cancelQuickDrop(sessionId) }
                .onSuccess {
                    quickDropStagingDirs.remove(cacheKey(sessionId))?.deleteRecursively()
                    refreshQuickDrop()
                }
        }
    }

    fun clearQuickDropHistory() {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.clearQuickDropHistory() }
            refreshQuickDrop()
        }
    }

    fun confirmIncomingShareViaQuickDrop(targetDeviceId: ByteArray) {
        val share = _uiState.value.pendingShare ?: return
        _uiState.update { it.copy(pendingShare = null) }
        if (share.uris.isEmpty()) return
        openToolboxTool(ToolboxTool.QUICK_DROP)
        sendQuickDropUris(targetDeviceId, share.uris)
    }

    private fun handleQuickDropTerminal(session: FfiQuickDropSessionView) {
        val key = cacheKey(session.sessionId)
        if (session.direction == FfiQuickDropDirection.SENDING && session.status != FfiQuickDropStatus.PENDING_OFFER && session.status != FfiQuickDropStatus.TRANSFERRING) {
            quickDropStagingDirs.remove(key)?.deleteRecursively()
        }
        if (session.direction == FfiQuickDropDirection.RECEIVING && session.status == FfiQuickDropStatus.COMPLETED && quickDropExportedSessions.add(key)) {
            viewModelScope.launch(Dispatchers.IO) {
                exportQuickDropFilesToDownloads(session.savedPaths, session.saveDir)
            }
        }
    }

    private fun exportQuickDropFilesToDownloads(savedPaths: List<String>, saveDir: String?) {
        val app = getApplication<Application>()
        val resolver = app.contentResolver
        val baseRoot = saveDir?.let { File(it) }
        for (path in savedPaths) {
            val src = File(path)
            if (!src.isFile) continue
            val relParent = if (baseRoot != null) {
                runCatching { src.parentFile?.relativeTo(baseRoot)?.path }.getOrNull().orEmpty()
            } else ""
            val subFolder = if (relParent.isNotBlank() && relParent != ".") "BlinkIM/$relParent" else "BlinkIM"
            val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(src.extension.lowercase())
                ?: "application/octet-stream"
            runCatching {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    val values = ContentValues().apply {
                        put(MediaStore.Downloads.DISPLAY_NAME, src.name)
                        put(MediaStore.Downloads.MIME_TYPE, mime)
                        put(MediaStore.Downloads.RELATIVE_PATH, "${Environment.DIRECTORY_DOWNLOADS}/$subFolder")
                        put(MediaStore.Downloads.IS_PENDING, 1)
                    }
                    val destUri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                    if (destUri != null) {
                        resolver.openOutputStream(destUri)?.use { out ->
                            src.inputStream().use { inp -> inp.copyTo(out, bufferSize = 256 * 1024) }
                        }
                        val done = ContentValues().apply { put(MediaStore.Downloads.IS_PENDING, 0) }
                        resolver.update(destUri, done, null, null)
                    }
                } else {
                    @Suppress("DEPRECATION")
                    val dlDir = File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), subFolder)
                    dlDir.mkdirs()
                    val outFile = uniqueStagingFile(dlDir, src.name)
                    src.inputStream().use { inp -> outFile.outputStream().use { out -> inp.copyTo(out, bufferSize = 256 * 1024) } }
                }
            }
        }
    }

    fun updateTotpSearchQuery(query: String) {
        _uiState.update { it.copy(totpSearchQuery = query) }
    }

    fun toggleTotpMask() {
        _uiState.update { it.copy(totpMasked = !it.totpMasked) }
    }

    fun previewTotpUri(rawUri: String): String? {
        val engine = client ?: return strings().totpScannerInvalidQr
        val uri = rawUri.trim()
        if (uri.startsWith("otpauth-migration://", ignoreCase = true)) {
            return runCatching { engine.importGoogleAuthenticatorMigration(uri) }
                .fold(
                    onSuccess = { report ->
                        viewModelScope.launch(Dispatchers.IO) {
                            refreshTotpCodesSync(engine)
                        }
                        showToast(
                            strings().totpBackupImported(
                                report.imported.toInt(),
                                report.skippedDuplicates.toInt(),
                                report.skippedInvalid.toInt(),
                            ),
                        )
                        null
                    },
                    onFailure = { err -> err.message ?: strings().totpScannerInvalidQr },
                )
        }
        val nowSec = System.currentTimeMillis() / 1000L
        return runCatching { engine.previewTotpUri(uri, nowSec.toULong()) }
            .fold(
                onSuccess = { preview ->
                    _uiState.update {
                        it.copy(totpPendingPreview = PendingTotpPreview(uri, preview, nowSec))
                    }
                    null
                },
                onFailure = { err ->
                    val msg = err.message.orEmpty()
                    when {
                        msg.contains("HOTP", ignoreCase = true) ->
                            strings().totpScannerHotpUnsupported
                        else -> strings().totpScannerInvalidQr
                    }
                },
            )
    }

    fun refreshTotpPreview() {
        val engine = client ?: return
        val pending = _uiState.value.totpPendingPreview ?: return
        viewModelScope.launch(Dispatchers.IO) {
            val nowSec = System.currentTimeMillis() / 1000L
            runCatching { engine.previewTotpUri(pending.uri, nowSec.toULong()) }.onSuccess { preview ->
                _uiState.update { current ->
                    if (current.totpPendingPreview?.uri == pending.uri) {
                        current.copy(totpPendingPreview = PendingTotpPreview(pending.uri, preview, nowSec))
                    } else {
                        current
                    }
                }
            }
        }
    }

    fun dismissTotpPreview() {
        _uiState.update { it.copy(totpPendingPreview = null) }
    }

    fun confirmTotpPreview(issuer: String, account: String, note: String, replaceDuplicate: Boolean) {
        val engine = client ?: return
        val pending = _uiState.value.totpPendingPreview ?: return
        viewModelScope.launch(Dispatchers.IO) {
            val dupId = pending.preview.duplicateEntryId
            val res = runCatching {
                if (replaceDuplicate && dupId != null) {
                    val existingPinned = _uiState.value.totpCodes
                        .firstOrNull { it.id.contentEquals(dupId) }?.pinned ?: false
                    engine.updateTotpEntry(dupId, issuer.trim(), account.trim(), note.trim(), existingPinned)
                    true
                } else {
                    engine.addTotpFromUri(
                        pending.uri,
                        issuer.trim().ifEmpty { null },
                        account.trim().ifEmpty { null },
                        note.trim(),
                    )
                    false
                }
            }
            res.onSuccess { updated ->
                _uiState.update { it.copy(totpPendingPreview = null) }
                refreshTotpCodesSync(engine)
                showToast(if (updated) strings().totpToastUpdated else strings().totpToastAdded)
            }.onFailure { err ->
                showToast(err.message ?: strings().totpScannerInvalidQr)
            }
        }
    }

    fun addTotpManual(
        issuer: String,
        account: String,
        secretOrUri: String,
        algorithm: FfiTotpAlgorithm,
        digits: UByte,
        period: UInt,
        note: String,
    ) {
        val engine = client ?: return
        val trimmed = secretOrUri.trim()
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                if (trimmed.startsWith("otpauth://", ignoreCase = true)) {
                    engine.addTotpFromUri(
                        trimmed,
                        issuer.trim().ifEmpty { null },
                        account.trim().ifEmpty { null },
                        note.trim(),
                    )
                } else {
                    engine.addTotpManual(
                        issuer.trim(),
                        account.trim(),
                        trimmed,
                        algorithm,
                        digits,
                        period,
                        note.trim(),
                    )
                }
            }.onSuccess {
                refreshTotpCodesSync(engine)
                showToast(strings().totpToastAdded)
            }.onFailure { err ->
                showToast(err.message ?: strings().totpScannerInvalidQr)
            }
        }
    }

    fun updateTotpEntry(id: ByteArray, issuer: String, account: String, note: String, pinned: Boolean) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.updateTotpEntry(id, issuer.trim(), account.trim(), note.trim(), pinned) }
                .onSuccess {
                    refreshTotpCodesSync(engine)
                    showToast(strings().totpToastUpdated)
                }
                .onFailure { err -> showToast(err.message ?: "Update failed") }
        }
    }

    fun togglePinTotp(id: ByteArray, pinned: Boolean) {
        val engine = client ?: return
        val entry = _uiState.value.totpCodes.firstOrNull { it.id.contentEquals(id) } ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.updateTotpEntry(entry.id, entry.issuer, entry.account, entry.note, pinned) }
                .onSuccess { refreshTotpCodesSync(engine) }
                .onFailure { err -> showToast(err.message ?: "Update failed") }
        }
    }

    fun deleteTotpEntry(id: ByteArray) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.deleteTotpEntry(id) }
                .onSuccess {
                    refreshTotpCodesSync(engine)
                    showToast(strings().totpToastDeleted)
                }
                .onFailure { err -> showToast(err.message ?: "Delete failed") }
        }
    }

    fun copyTotpCode(code: String) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                // Suppress clipboard anti-loop before writing so OTP codes never sync to ClipboardHub.
                engine.suppressClipboardSyncText(code)
                adapters.writeSensitiveClipboardText(code)
            }.onSuccess {
                showToast(strings().totpToastCopied)
            }.onFailure { err ->
                showToast(err.message ?: "Copy failed")
            }
        }
    }

    fun syncTotpVaultNow() {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.syncTotpVaultNow() }
                .onSuccess { showToast(strings().totpToastSynced) }
                .onFailure { err -> showToast(err.message ?: "Sync failed") }
        }
    }

    fun exportTotpBackupToUri(uri: Uri, passphrase: String, includeIdentity: Boolean) {
        val engine = client ?: return
        if (_uiState.value.isProcessingBackup) return
        _uiState.update { it.copy(isProcessingBackup = true) }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val archive = engine.exportTotpBackup(passphrase, includeIdentity)
                val resolver = getApplication<Application>().contentResolver
                checkNotNull(resolver.openOutputStream(uri, "wt")).use { out ->
                    out.write(archive)
                    out.flush()
                }
                showToast(strings().totpBackupExported)
            } catch (err: Exception) {
                showToast(err.message ?: "Backup export failed")
            } finally {
                _uiState.update { it.copy(isProcessingBackup = false) }
            }
        }
    }

    fun importTotpBackupFromUri(uri: Uri, passphrase: String) {
        val engine = client ?: return
        if (_uiState.value.isProcessingBackup) return
        _uiState.update { it.copy(isProcessingBackup = true) }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val resolver = getApplication<Application>().contentResolver
                val bytes = checkNotNull(resolver.openInputStream(uri)).use { it.readBytes() }
                val report = engine.importTotpBackup(bytes, passphrase)
                refreshTotpCodesSync(engine)
                showToast(
                    strings().totpBackupImported(
                        report.imported.toInt(),
                        report.skippedDuplicates.toInt(),
                        report.skippedInvalid.toInt(),
                    ),
                )
            } catch (err: Exception) {
                showToast(err.message ?: "Backup import failed")
            } finally {
                _uiState.update { it.copy(isProcessingBackup = false) }
            }
        }
    }

    fun importTotpBatchText(rawText: String) {
        val engine = client ?: return
        val parsed = parseTotpBatchInput(rawText)
        if (parsed.isEmpty) return
        if (_uiState.value.isProcessingBackup) return
        _uiState.update { it.copy(isProcessingBackup = true) }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                var imported = 0
                var duplicates = 0
                var invalid = parsed.invalidCount
                if (parsed.otpauthUris.isNotEmpty()) {
                    val report = engine.importTotpUris(parsed.otpauthUris)
                    imported += report.imported.toInt()
                    duplicates += report.skippedDuplicates.toInt()
                    invalid += report.skippedInvalid.toInt()
                }
                for (migUri in parsed.migrationUris) {
                    runCatching { engine.importGoogleAuthenticatorMigration(migUri) }
                        .onSuccess { report ->
                            imported += report.imported.toInt()
                            duplicates += report.skippedDuplicates.toInt()
                            invalid += report.skippedInvalid.toInt()
                        }
                        .onFailure { invalid += 1 }
                }
                refreshTotpCodesSync(engine)
                showToast(strings().totpBackupImported(imported, duplicates, invalid))
            } catch (err: Exception) {
                showToast(err.message ?: "Batch import failed")
            } finally {
                _uiState.update { it.copy(isProcessingBackup = false) }
            }
        }
    }

    fun exportTotpUrisToClipboard() {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.exportTotpUris() }
                .onSuccess { uris ->
                    if (uris.isEmpty()) {
                        showToast(strings().totpBackupEmptyExport)
                        return@onSuccess
                    }
                    val joined = uris.joinToString("\n")
                    engine.suppressClipboardSyncText(joined)
                    adapters.writeSensitiveClipboardText(joined)
                    showToast(strings().totpBackupUrisCopied(uris.size))
                }
                .onFailure { err -> showToast(err.message ?: "Export URIs failed") }
        }
    }

    fun openConversation(convId: ByteArray) {
        stopTypingIfNeeded()
        val seq = openRequestSeq.incrementAndGet()
        BlinkNotifications.cancelConversation(getApplication(), convId)
        val cached = getCachedMessages(convId)
        val engine = client
        if (cached != null || engine == null) {
            val folders = cached?.items?.let { resolveFileLocations(it) }.orEmpty()
            _uiState.update { state ->
                state.copy(
                    activeConvId = convId,
                    messages = cached?.items.orEmpty(),
                    fileLocations = folders,
                    isLoadingMessages = cached == null,
                    hasMoreMessages = cached?.hasMore ?: false,
                    isLoadingOlderMessages = false,
                    replyTarget = null,
                    inAppAlert = state.inAppAlert?.takeUnless { it.convId.contentEquals(convId) },
                )
            }
            viewModelScope.launch(Dispatchers.IO) {
                refreshMessages(convId, markRead = isForeground)
                refreshConversations()
            }
            return
        }
        // Preload messages from local SQLite before revealing detail to avoid an empty-frame flash.
        viewModelScope.launch(Dispatchers.IO) {
            val raw = runCatching { engine.listMessages(convId, null, (MESSAGE_PAGE_SIZE + 1).toUInt()) }.getOrNull()
            if (openRequestSeq.get() != seq) return@launch
            val page = raw?.let { sliceNewestPage(it, MESSAGE_PAGE_SIZE) }
            if (page != null) { putCachedMessages(convId, page) }
            val list = page?.items
            val folders = list?.let { resolveFileLocations(it) }.orEmpty()
            _uiState.update { state ->
                state.copy(
                    activeConvId = convId,
                    messages = list.orEmpty(),
                    fileLocations = folders,
                    isLoadingMessages = false,
                    hasMoreMessages = page?.hasMore ?: false,
                    isLoadingOlderMessages = false,
                    replyTarget = null,
                    inAppAlert = state.inAppAlert?.takeUnless { it.convId.contentEquals(convId) },
                )
            }
            if (isForeground) {
                list?.lastOrNull()?.let { last ->
                    runCatching { engine.markRead(convId, last.hlcTs) }
                }
            }
            refreshConversations()
        }
    }

    fun openConversationFromNotification(convIdHex: String?) {
        val convId = decodeHexBytes(convIdHex) ?: return
        if (client != null && _uiState.value.isReady) {
            openConversation(convId)
        } else {
            pendingNotificationConvId = convId
        }
    }

    fun dismissInAppAlert() {
        _uiState.update { it.copy(inAppAlert = null) }
    }

    fun closeConversation() {
        stopTypingIfNeeded()
        openRequestSeq.incrementAndGet()
        _uiState.update { it.copy(activeConvId = null, isLoadingMessages = false, hasMoreMessages = false, isLoadingOlderMessages = false, replyTarget = null) }
        viewModelScope.launch(Dispatchers.IO) {
            refreshConversations()
        }
    }

    fun setConversationPinned(convId: ByteArray, pinned: Boolean) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.setConversationPinned(convId, pinned) }
                .onSuccess {
                    refreshConversations()
                    showToast(if (pinned) strings().toastConversationPinned else strings().toastConversationUnpinned)
                }
                .onFailure { err -> showToast(err.message ?: "Pin failed") }
        }
    }

    fun deleteConversation(convId: ByteArray) {
        val engine = client ?: return
        val target = _uiState.value.conversations.firstOrNull { it.convId.contentEquals(convId) } ?: return
        if (target.convType == ConversationType.SELF_CLUSTER) return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.deleteConversation(convId) }
                .onSuccess {
                    invalidateMessageCache(convId)
                    updateDraft(convId, "")
                    BlinkNotifications.cancelConversation(getApplication(), convId)
                    _uiState.update { state ->
                        val active = state.activeConvId?.contentEquals(convId) == true
                        state.copy(
                            conversations = state.conversations.filterNot { it.convId.contentEquals(convId) },
                            searchHits = state.searchHits.filterNot { it.convId.contentEquals(convId) },
                            activeConvId = if (active) null else state.activeConvId,
                            messages = if (active) emptyList() else state.messages,
                            hasMoreMessages = if (active) false else state.hasMoreMessages,
                            isLoadingOlderMessages = if (active) false else state.isLoadingOlderMessages,
                            replyTarget = if (active) null else state.replyTarget,
                            toastMessage = strings().toastConversationDeleted,
                        )
                    }
                    refreshConversations()
                }
                .onFailure { showToast(strings().toastConversationDeleteFailed) }
        }
    }

    fun openDirectChat(peerDeviceId: ByteArray) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.openDirectChat(peerDeviceId) }
                .onSuccess { summary ->
                    refreshConversations()
                    openConversation(summary.convId)
                }
                .onFailure { err -> showToast(err.message ?: "Failed to open chat") }
        }
    }

    fun createGroup(title: String, memberIds: List<ByteArray>) {
        val engine = client ?: return
        val cleanTitle = title.trim()
        if (cleanTitle.isEmpty()) return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.createGroup(cleanTitle, memberIds) }
                .onSuccess { summary ->
                    refreshConversations()
                    openConversation(summary.convId)
                    showToast(strings().toastGroupCreated)
                }
                .onFailure { err -> showToast(err.message ?: "Failed to create group") }
        }
    }

    suspend fun loadGroupMembers(convId: ByteArray): List<ByteArray>? = withContext(Dispatchers.IO) {
        refreshDevices()
        runCatching { checkNotNull(client).listConversationMembers(convId) }
            .onFailure { showToast(strings().groupMembersLoadFailed) }
            .getOrNull()
    }

    fun inviteToGroup(convId: ByteArray, selected: Set<String>) {
        val group = _uiState.value.activeConversation ?: return
        if (group.convType != ConversationType.GROUP || !group.convId.contentEquals(convId) || selected.isEmpty()) return
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                // Recheck before rotating the group key. Never silently invite only part of the selection.
                val eligible = groupInviteCandidates(
                    engine.listDiscoveredDevices(), engine.listConversationMembers(convId), engine.selfDeviceId(),
                )
                if (!eligible.keys.containsAll(selected)) {
                    showToast(strings().groupSelectionChanged)
                    return@launch
                }
                engine.inviteToGroup(convId, selected.map { eligible.getValue(it).deviceId })
            }.onSuccess {
                refreshConversations()
                showToast(strings().groupInvited)
            }.onFailure { showToast(strings().groupInviteFailed) }
        }
    }

    fun removeGroupMember(convId: ByteArray, targetId: ByteArray) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.removeGroupMember(convId, targetId) }
                .onSuccess {
                    refreshConversations()
                    showToast(strings().toastMemberRemoved)
                }
                .onFailure { err -> showToast(err.message ?: "Remove failed") }
        }
    }

    fun rotateGroupKey(convId: ByteArray) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.rotateGroupKey(convId) }
                .onSuccess {
                    refreshConversations()
                    showToast(strings().toastKeyRotated)
                }
                .onFailure { err -> showToast(err.message ?: "Rotate key failed") }
        }
    }

    fun leaveGroup(convId: ByteArray) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.leaveGroup(convId) }
                .onSuccess {
                    val key = cacheKey(convId)
                    invalidateMessageCache(convId)
                    clearTypingConversation(key)
                    updateDraft(convId, "")
                    BlinkNotifications.cancelConversation(getApplication(), convId)
                    _uiState.update { state ->
                        val active = state.activeConvId?.contentEquals(convId) == true
                        state.copy(
                            conversations = state.conversations.filterNot { it.convId.contentEquals(convId) },
                            searchHits = state.searchHits.filterNot { it.convId.contentEquals(convId) },
                            activeConvId = if (active) null else state.activeConvId,
                            messages = if (active) emptyList() else state.messages,
                            hasMoreMessages = if (active) false else state.hasMoreMessages,
                            isLoadingOlderMessages = if (active) false else state.isLoadingOlderMessages,
                            replyTarget = if (active) null else state.replyTarget,
                            toastMessage = strings().toastGroupLeft,
                        )
                    }
                    refreshConversations()
                }
                .onFailure { err -> showToast(err.message ?: "Leave group failed") }
        }
    }

    fun startForwardMessage(msgId: ByteArray) {
        _uiState.update { it.copy(forwardMessageId = msgId) }
    }

    fun dismissForwardMessage() {
        _uiState.update { it.copy(forwardMessageId = null) }
    }

    fun confirmForwardMessage(targetConvId: ByteArray) {
        val engine = client ?: return
        val msgId = _uiState.value.forwardMessageId ?: return
        _uiState.update { it.copy(forwardMessageId = null) }
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.forwardMessage(msgId, targetConvId) }
                .onSuccess {
                    refreshConversations()
                    openConversation(targetConvId)
                    showToast(strings().toastMessageForwarded)
                }
                .onFailure { err -> showToast(err.message ?: "Forward failed") }
        }
    }

    fun submitIncomingShare(payload: PendingShare) {
        if (payload.isEmpty) return
        _uiState.update { it.copy(pendingShare = payload) }
    }

    fun dismissIncomingShare() {
        _uiState.update { it.copy(pendingShare = null) }
    }

    fun confirmIncomingShare(targetConvId: ByteArray) {
        val engine = client ?: return
        val share = _uiState.value.pendingShare ?: return
        _uiState.update { it.copy(pendingShare = null) }
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                val text = share.text?.trim().orEmpty()
                if (text.isNotEmpty()) {
                    engine.sendText(targetConvId, text, null, emptyList())
                }
                for (uri in share.uris) {
                    sendUriToConversation(engine, targetConvId, uri)
                }
            }.onSuccess {
                refreshMessages(targetConvId)
                refreshConversations()
                openConversation(targetConvId)
                showToast(strings().toastSharedSent)
            }.onFailure { err -> showToast(err.message ?: "Share failed") }
        }
    }

    fun notifyTyping(convId: ByteArray, hasText: Boolean) {
        val engine = client ?: return
        val conv = _uiState.value.conversations.firstOrNull { it.convId.contentEquals(convId) }
        if (conv?.convType == ConversationType.SELF_CLUSTER) return
        if (!hasText) {
            stopTypingIfNeeded(convId)
            return
        }
        val key = cacheKey(convId)
        val now = SystemClock.elapsedRealtime()
        val shouldSend = synchronized(typingLock) {
            val ok = lastTypingConvKey != key || now - lastTypingSentAtMs >= TYPING_THROTTLE_MS
            if (ok) {
                lastTypingConvKey = key
                lastTypingConvId = convId.copyOf()
                lastTypingSentAtMs = now
            }
            ok
        }
        if (shouldSend) {
            viewModelScope.launch(Dispatchers.IO) {
                runCatching { engine.sendTyping(convId, true) }
            }
        }
    }

    private fun stopTypingIfNeeded(onlyConvId: ByteArray? = null) {
        val target: ByteArray = synchronized(typingLock) {
            val cur = lastTypingConvId ?: return
            if (onlyConvId != null && !cur.contentEquals(onlyConvId)) return
            lastTypingConvKey = null
            lastTypingConvId = null
            lastTypingSentAtMs = 0L
            cur
        }
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.sendTyping(target, false) }
        }
    }

    fun connectManualAddress(ipPort: String) {
        val engine = client ?: return
        val target = ipPort.trim()
        if (target.isEmpty()) return
        viewModelScope.launch(Dispatchers.IO) {
            if (isPairingQrUri(target)) {
                runCatching { engine.connectAndPairViaUri(target, true) }
                    .onSuccess {
                        refreshDevices()
                        refreshConversations()
                        showToast(strings().pairQrConnected)
                    }
                    .onFailure { err -> showToast(err.message ?: strings().pairQrInvalid) }
            } else {
                runCatching { engine.connectManualAddress(target) }
                    .onSuccess {
                        refreshDevices()
                        showToast("QUIC -> $target")
                    }
                    .onFailure { err -> showToast(err.message ?: "Connection failed") }
            }
        }
    }

    fun openPairingQr(allowSelf: Boolean = _uiState.value.pairingQrAllowSelf) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.createPairingQr(null, allowSelf) }
                .onSuccess { uri ->
                    _uiState.update {
                        it.copy(
                            pairingQrUri = uri,
                            pairingQrAllowSelf = allowSelf,
                        )
                    }
                }
                .onFailure { err -> showToast(err.message ?: "QR generation failed") }
        }
    }

    fun dismissPairingQr() {
        val hadQr = _uiState.value.pairingQrUri != null
        _uiState.update { it.copy(pairingQrUri = null) }
        if (!hadQr) return
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.cancelPairingQr() }
        }
    }

    fun copyPairingUri(uri: String) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.writeClipboardText(uri) }
                .onSuccess { showToast(strings().pairQrUriCopied) }
                .onFailure { err -> showToast(err.message ?: "Copy failed") }
        }
    }

    fun pairViaScannedQrUri(rawUri: String): String? {
        val engine = client ?: return strings().pairQrInvalid
        val trimmed = rawUri.trim()
        if (!isPairingQrUri(trimmed)) {
            return strings().pairQrInvalid
        }
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.connectAndPairViaUri(trimmed, true) }
                .onSuccess {
                    refreshDevices()
                    refreshConversations()
                    showToast(strings().pairQrConnected)
                }
                .onFailure { err -> showToast(err.message ?: strings().pairQrInvalid) }
        }
        return null
    }

    fun sendText(text: String) {
        val engine = client ?: return
        val convId = _uiState.value.activeConvId ?: return
        val clean = text.trim()
        if (clean.isEmpty()) return
        stopTypingIfNeeded(convId)
        val replyTo = _uiState.value.replyTarget?.msgId
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.sendText(convId, clean, replyTo, emptyList()) }
                .onSuccess {
                    _uiState.update { it.copy(replyTarget = null) }
                    updateDraft(convId, "")
                    refreshMessages(convId)
                    refreshConversations()
                }
                .onFailure { err -> showToast(err.message ?: "Send failed") }
        }
    }

    fun downloadFile(message: FfiMessageView) {
        val engine = client ?: return
        val file = message.file ?: return
        val key = file.blake3Hash.toHexPrefix(32)
        if (message.isRecalled || key in _uiState.value.downloading) return
        _uiState.update { it.copy(downloading = it.downloading + key) }
        val job = viewModelScope.launch(Dispatchers.IO) {
            try {
                // Small attachments may already be transferring automatically. Join
                // that transfer before requesting missing chunks from the sender.
                var requested = false
                var lastProgress = SystemClock.elapsedRealtime()
                var received = file.receivedChunks
                while (true) {
                    val blob = engine.findBlob(file.blake3Hash)
                    val path = blob?.localPath
                    if (path != null) {
                        val source = File(path)
                        check(source.isFile && source.length().toULong() == file.sizeBytes)
                        val name = file.fileName.substringAfterLast('/').substringAfterLast('\\')
                            .filterNot { it.isISOControl() }.trim().ifBlank { "attachment.bin" }
                        val ready = ReadyFile(key, message.msgId.toHexPrefix(16), name, source)
                        _uiState.update { it.copy(readyFiles = it.readyFiles + ready) }
                        break
                    }
                    val now = SystemClock.elapsedRealtime()
                    if (blob != null && blob.receivedChunks > received) {
                        received = blob.receivedChunks
                        lastProgress = now
                    }
                    if (!requested && (key !in _uiState.value.transferProgress || now - lastProgress >= 3000)) {
                        engine.requestMessageDownload(message.msgId)
                        requested = true
                        lastProgress = now
                    }
                    check(now - lastProgress < 30_000)
                    delay(350)
                }
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                synchronized(transferSamples) { transferSamples.remove(key) }
                _uiState.update {
                    it.copy(
                        downloading = it.downloading - key,
                        transferProgress = it.transferProgress - key,
                        transferSpeed = it.transferSpeed - key,
                    )
                }
                showToast(strings().downloadFailed)
            } finally {
                synchronized(downloadJobsLock) { downloadJobs.remove(key) }
            }
        }
        synchronized(downloadJobsLock) { downloadJobs[key] = job }
    }

    fun cancelDownload(blake3Hash: ByteArray) {
        val engine = client ?: return
        val key = blake3Hash.toHexPrefix(32)
        synchronized(downloadJobsLock) { downloadJobs.remove(key) }?.cancel()
        synchronized(transferSamples) { transferSamples.remove(key) }
        _uiState.update {
            it.copy(
                downloading = it.downloading - key,
                transferProgress = it.transferProgress - key,
                transferSpeed = it.transferSpeed - key,
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.cancelDownload(blake3Hash, true) }
            _uiState.value.activeConvId?.let { refreshMessages(it, markRead = isForeground) }
            showToast(strings().toastDownloadCancelled)
        }
    }

    fun refreshStorageStats() {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.blobStorageStats() }.onSuccess { stats ->
                _uiState.update { it.copy(storageStats = stats) }
            }
        }
    }

    fun cleanBlobCache() {
        val engine = client ?: return
        if (_uiState.value.isCleaningCache) return
        _uiState.update { it.copy(isCleaningCache = true) }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val report = engine.runBlobGc(0uL, 0uL)
                val stats = runCatching { engine.blobStorageStats() }.getOrNull()
                _uiState.update {
                    it.copy(
                        storageStats = stats ?: it.storageStats,
                        isCleaningCache = false,
                    )
                }
                val msg = if (report.freedBytes > 0uL) {
                    "${strings().toastCacheCleaned} ${formatStorageBytes(report.freedBytes)}"
                } else {
                    strings().toastCacheNothing
                }
                showToast(msg)
            } catch (err: Exception) {
                _uiState.update { it.copy(isCleaningCache = false) }
                showToast(err.message ?: "Cleanup failed")
            }
        }
    }

    fun saveDownloadedFile(tree: Uri?, pickerFailed: Boolean = false) {
        val ready = _uiState.value.readyFiles.firstOrNull() ?: return
        _uiState.update { it.copy(readyFiles = it.readyFiles.drop(1)) }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                if (tree != null) {
                    val resolver = getApplication<Application>().contentResolver
                    val folder = DocumentsContract.buildDocumentUriUsingTree(
                        tree, DocumentsContract.getTreeDocumentId(tree),
                    )
                    val extension = ready.name.substringAfterLast('.', "").lowercase(Locale.ROOT)
                    val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension)
                        ?: "application/octet-stream"
                    val uri = checkNotNull(DocumentsContract.createDocument(resolver, folder, mime, ready.name))
                    try {
                        val bytes = ready.source.inputStream().use { input ->
                            checkNotNull(resolver.openOutputStream(uri, "w")).use { output ->
                                input.copyTo(output, bufferSize = 256 * 1024)
                            }
                        }
                        check(bytes == ready.source.length())
                    } catch (error: Exception) {
                        runCatching { DocumentsContract.deleteDocument(resolver, uri) }
                        throw error
                    }
                    // Reopen this directory after restart without retaining write access.
                    runCatching { resolver.takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION) }
                    locations.edit().putString(ready.messageId, folder.toString()).apply()
                    _uiState.update {
                        it.copy(fileLocations = it.fileLocations + (ready.messageId to folder))
                    }
                    showToast(strings().fileSaved)
                } else if (pickerFailed) {
                    showToast(strings().saveFileFailed)
                }
            } catch (_: Exception) {
                showToast(strings().saveFileFailed)
            } finally {
                _uiState.update { it.copy(downloading = it.downloading - ready.key) }
            }
        }
    }

    fun locationUnavailable() = showToast(strings().openLocationFailed)

    fun sendPickedFile(uri: Uri) {
        val engine = client ?: return
        val convId = _uiState.value.activeConvId ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                sendUriToConversation(engine, convId, uri)
            }.onSuccess {
                refreshMessages(convId)
                refreshConversations()
                showToast(strings().toastFileSent)
            }.onFailure { err ->
                showToast(err.message ?: "File send failed")
            }
        }
    }

    private fun sendUriToConversation(engine: FfiBlinkClient, convId: ByteArray, uri: Uri) {
        val app = getApplication<Application>()
        val name = File(resolveDisplayName(app, uri)).name
        require(name.isNotBlank() && name != "." && name != "..")
        val mime = app.contentResolver.getType(uri)
        val suffix = if (File(name).extension.isEmpty() && mime?.startsWith("image/") == true) {
            android.webkit.MimeTypeMap.getSingleton().getExtensionFromMimeType(mime)
        } else null
        // The SDK can hard-link the source into its blob cache. Never overwrite it.
        val outDir = File(app.cacheDir, "outgoing/${java.util.UUID.randomUUID()}").apply { mkdirs() }
        val outFile = File(outDir, if (suffix == null) name else "$name.$suffix")
        var keepStaged = false
        try {
            app.contentResolver.openInputStream(uri)?.use { input ->
                outFile.outputStream().use { output -> input.copyTo(output, bufferSize = 256 * 1024) }
            } ?: error("Cannot read selected file")
            val sent = engine.sendFile(convId, outFile.absolutePath)
            val storedPath = sent.file?.localPath ?: sent.image?.localPath
            keepStaged = storedPath == outFile.absolutePath
        } finally {
            if (!keepStaged) {
                outFile.delete()
                outDir.delete()
            }
        }
    }

    fun pushClipboardToActiveChat() {
        val engine = client ?: return
        val convId = _uiState.value.activeConvId
            ?: _uiState.value.conversations.firstOrNull { it.convType == ConversationType.SELF_CLUSTER }?.convId
            ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.pushClipboard(convId) }
                .onSuccess {
                    if (_uiState.value.activeConvId?.contentEquals(convId) == true) {
                        refreshMessages(convId)
                    }
                    refreshClipboard()
                    refreshConversations()
                    showToast(strings().toastClipPushed)
                }
                .onFailure { err -> showToast(err.message ?: "Push clipboard failed") }
        }
    }

    fun forwardClipboardToChat(text: String) {
        val engine = client ?: return
        val convId = _uiState.value.activeConvId
            ?: _uiState.value.conversations.firstOrNull { it.convType == ConversationType.SELF_CLUSTER }?.convId
            ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.sendText(convId, text, null, emptyList()) }
                .onSuccess {
                    refreshConversations()
                    if (_uiState.value.activeConvId?.contentEquals(convId) == true) {
                        refreshMessages(convId)
                    }
                    showToast(strings().toastForwarded)
                }
                .onFailure { err -> showToast(err.message ?: "Forward failed") }
        }
    }

    fun copyToSystemClipboard(text: String, isFingerprint: Boolean = false) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.writeClipboardText(text) }
                .onSuccess {
                    showToast(if (isFingerprint) strings().toastFpCopied else strings().toastCopied)
                }
                .onFailure { err -> showToast(err.message ?: "Copy failed") }
        }
    }

    fun copyClipboardFullText(hash: ByteArray?, fallback: String) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            val full = if (hash != null) {
                runCatching { engine.readClipboardFullText(hash) }.getOrNull()?.takeIf { it.isNotEmpty() }
            } else {
                null
            } ?: fallback
            runCatching { engine.writeClipboardText(full) }
                .onSuccess { showToast(strings().toastCopied) }
                .onFailure { err -> showToast(err.message ?: "Copy failed") }
        }
    }

    fun syncKeysNow() {
        refreshAll()
        showToast(strings().actionSyncKeys)
    }

    fun addReaction(msgId: ByteArray, emoji: String = "👍") {
        val engine = client ?: return
        val convId = _uiState.value.activeConvId ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.addReaction(msgId, emoji) }
                .onSuccess { refreshMessages(convId) }
                .onFailure { err -> showToast(err.message ?: "Reaction failed") }
        }
    }

    fun recallMessage(msgId: ByteArray) {
        val engine = client ?: return
        val convId = _uiState.value.activeConvId ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.recallMessage(msgId) }
                .onSuccess {
                    refreshMessages(convId)
                    refreshConversations()
                }
                .onFailure { err -> showToast(err.message ?: "Recall failed") }
        }
    }

    fun setReplyTarget(msg: FfiMessageView?) {
        _uiState.update { it.copy(replyTarget = msg) }
    }

    fun updateDraft(convId: ByteArray, text: String) {
        val key = cacheKey(convId)
        if (key.isEmpty()) return
        val normalized = normalizeDraftText(text)
        if (_uiState.value.drafts[key] == normalized) return
        _uiState.update { state ->
            val next = if (normalized == null) state.drafts - key else state.drafts + (key to normalized)
            state.copy(drafts = next)
        }
        draftPrefs.edit().apply {
            if (normalized == null) remove(key) else putString(key, normalized)
        }.apply()
    }

    fun updateSearchQuery(query: String) {
        searchJob?.cancel()
        searchJob = null
        if (query.isBlank()) {
            _uiState.update { it.copy(searchQuery = query, searchHits = emptyList()) }
            return
        }
        _uiState.update { it.copy(searchQuery = query) }
        val engine = client ?: return
        searchJob = viewModelScope.launch(Dispatchers.IO) {
            delay(SEARCH_DEBOUNCE_MS)
            runCatching { engine.searchMessages(query.trim(), 40u) }
                .onSuccess { hits ->
                    _uiState.update { state ->
                        if (state.searchQuery != query) state
                        else state.copy(searchHits = hits.filter { hit ->
                            state.conversations.any { it.convId.contentEquals(hit.convId) }
                        })
                    }
                }
        }
    }

    fun setChatFilter(filter: ChatFilter) {
        _uiState.update { it.copy(chatFilter = filter) }
    }

    fun updateDeviceSearchQuery(query: String) {
        _uiState.update { it.copy(deviceSearchQuery = query) }
    }

    fun updateClipSearchQuery(query: String) {
        _uiState.update { it.copy(clipSearchQuery = query) }
    }

    fun setClipFilter(filter: ClipboardFilter) {
        _uiState.update { it.copy(clipFilter = filter) }
    }

    fun removeDevice(deviceId: ByteArray) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.removeDevice(deviceId) }
                .onSuccess {
                    _uiState.update { state ->
                        state.copy(
                            devices = state.devices.filterNot { it.deviceId.contentEquals(deviceId) },
                            incomingPairing = state.incomingPairing?.takeUnless { it.deviceId.contentEquals(deviceId) },
                            outgoingPairing = state.outgoingPairing?.takeUnless { it.deviceId.contentEquals(deviceId) },
                            incomingSelfUpgrade = state.incomingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(deviceId) },
                            outgoingSelfUpgrade = state.outgoingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(deviceId) },
                            toastMessage = strings().toastDeviceRemoved,
                        )
                    }
                    refreshDevices()
                    refreshConversations()
                }
                .onFailure { showToast(strings().toastDeviceRemoveFailed) }
        }
    }

    fun startPairing(device: FfiDeviceInfo) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.startPairing(device.deviceId) }
                .onSuccess { pin ->
                    _uiState.update {
                        it.copy(
                            outgoingPairing = OutgoingPairingState(
                                deviceId = device.deviceId,
                                nickname = device.nickname.ifBlank { device.shortFingerprint },
                                pin = pin,
                            )
                        )
                    }
                }
                .onFailure { err -> showToast(err.message ?: "Pairing start failed") }
        }
    }

    fun confirmPairing(deviceId: ByteArray, pin: String, markAsSelf: Boolean) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.confirmPairing(deviceId, pin.trim(), markAsSelf) }
                .onSuccess {
                    _uiState.update { state ->
                        if (state.incomingPairing?.deviceId?.contentEquals(deviceId) == true) {
                            state.copy(incomingPairing = null, toastMessage = strings().toastPairSubmitted)
                        } else if (state.outgoingPairing?.deviceId?.contentEquals(deviceId) == true) {
                            state.copy(toastMessage = strings().toastPairSubmitted)
                        } else state
                    }
                }
                .onFailure { err -> showToast(err.message ?: "Pairing verification failed") }
        }
    }

    fun dismissPairingDialogs() {
        val state = _uiState.value
        listOfNotNull(state.incomingPairing?.deviceId, state.outgoingPairing?.deviceId).forEach { id ->
            runCatching { client?.cancelPairing(id) }
        }
        _uiState.update { it.copy(incomingPairing = null, outgoingPairing = null) }
    }

    fun requestSelfUpgrade(device: FfiDeviceInfo) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            val prev = _uiState.value.outgoingSelfUpgrade?.deviceId
            if (prev != null && !prev.contentEquals(device.deviceId)) {
                runCatching { engine.cancelSelfUpgrade(prev) }
            }
            runCatching { engine.requestSelfUpgrade(device.deviceId) }
                .onSuccess {
                    _uiState.update { state ->
                        val hadIncoming = state.incomingSelfUpgrade?.deviceId?.contentEquals(device.deviceId) == true
                        state.copy(
                            incomingSelfUpgrade = if (hadIncoming) null else state.incomingSelfUpgrade,
                            outgoingSelfUpgrade = if (hadIncoming) null else SelfUpgradePrompt(
                                deviceId = device.deviceId,
                                shortFingerprint = device.shortFingerprint,
                                nickname = device.nickname.ifBlank { device.shortFingerprint },
                            ),
                            toastMessage = strings().toastSelfUpgradeSent,
                        )
                    }
                }
                .onFailure { err -> showToast(err.message ?: strings().toastSelfUpgradeDeclined) }
        }
    }

    fun respondSelfUpgrade(deviceId: ByteArray, accept: Boolean) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.respondSelfUpgrade(deviceId, accept) }
                .onSuccess {
                    _uiState.update { state ->
                        state.copy(
                            incomingSelfUpgrade = state.incomingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(deviceId) },
                            toastMessage = if (!accept) strings().toastSelfUpgradeDeclined else state.toastMessage,
                        )
                    }
                }
                .onFailure { err -> showToast(err.message ?: strings().toastSelfUpgradeDeclined) }
        }
    }

    fun cancelSelfUpgrade(deviceId: ByteArray) {
        val engine = client
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine?.cancelSelfUpgrade(deviceId) }
        }
        _uiState.update { state ->
            state.copy(
                incomingSelfUpgrade = state.incomingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(deviceId) },
                outgoingSelfUpgrade = state.outgoingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(deviceId) },
            )
        }
    }

    fun setAutoClipboardSync(enabled: Boolean) {
        uiPrefs.edit().putBoolean(KEY_AUTO_CLIPBOARD_SYNC, enabled).apply()
        _uiState.update { it.copy(autoClipboardSync = enabled) }
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.setAutoClipboardSync(enabled) }
        }
    }

    fun setKeepAliveEnabled(enabled: Boolean) {
        uiPrefs.edit().putBoolean(KEY_KEEP_ALIVE, enabled).apply()
        _uiState.update { it.copy(keepAliveEnabled = enabled) }
        if (enabled) {
            adapters.acquireMulticastLock()
        } else if (!isForeground) {
            adapters.releaseMulticastLock()
        }
    }

    fun setThemeMode(mode: ThemeMode) {
        _uiState.update { it.copy(themeMode = mode) }
        uiPrefs.edit().putString(KEY_THEME_MODE, mode.name).apply()
    }

    fun setAccent(accent: DshAccent) {
        _uiState.update { it.copy(accent = accent) }
        uiPrefs.edit().putString(KEY_ACCENT, accent.name).apply()
    }

    fun setLocale(locale: BlinkLocale) {
        _uiState.update { it.copy(locale = locale) }
        uiPrefs.edit().putString(KEY_LOCALE, locale.name).apply()
        BlinkNotifications.ensureChannel(getApplication(), blinkStringsFor(locale))
    }

    fun consumeToast() {
        _uiState.update { it.copy(toastMessage = null) }
    }

    private fun showToast(msg: String) {
        _uiState.update { it.copy(toastMessage = msg) }
    }

    fun onAppLifecycle(state: FfiAppLifecycleState) {
        val nowForeground = state == FfiAppLifecycleState.FOREGROUND
        val wasForeground = isForeground
        isForeground = nowForeground
        if (!nowForeground) {
            stopTypingIfNeeded()
        } else {
            val storedKeepAlive = uiPrefs.getBoolean(KEY_KEEP_ALIVE, false)
            _uiState.update {
                if (it.keepAliveEnabled == storedKeepAlive) it else it.copy(keepAliveEnabled = storedKeepAlive)
            }
        }
        viewModelScope.launch(Dispatchers.IO) {
            if (nowForeground) {
                adapters.acquireMulticastLock()
            } else if (state == FfiAppLifecycleState.SUSPENDED && !_uiState.value.keepAliveEnabled) {
                adapters.releaseMulticastLock()
            }
            runCatching { client?.onAppLifecycle(state) }
            if (nowForeground && !wasForeground && client != null) {
                val active = _uiState.value.activeConvId
                if (active != null) {
                    BlinkNotifications.cancelConversation(getApplication(), active)
                    refreshMessages(active, markRead = true)
                }
                refreshConversations()
                refreshDevices()
            }
        }
    }

    override fun onCleared() {
        super.onCleared()
        adapters.unregisterNetworkObserver()
        runCatching { client?.shutdown() }
        adapters.releaseMulticastLock()
    }

    private fun resolveDisplayName(app: Application, uri: Uri): String {
        app.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (idx >= 0) {
                        val name = cursor.getString(idx)
                        if (!name.isNullOrBlank()) return name
                    }
                }
            }
        return "blink_${System.currentTimeMillis()}.bin"
    }
}

internal fun groupInviteCandidates(
    devices: List<FfiDeviceInfo>,
    members: List<ByteArray>,
    selfId: ByteArray,
): Map<String, FfiDeviceInfo> {
    // UniFFI returns new byte arrays on each refresh. Key by the full ID, not the displayed fingerprint.
    val excluded = members.mapTo(mutableSetOf()) { it.toHexPrefix(it.size) }
    excluded.add(selfId.toHexPrefix(selfId.size))
    return devices.asSequence()
        .filter { it.online }
        .associateBy { it.deviceId.toHexPrefix(it.deviceId.size) }
        .filterKeys { it !in excluded }
}

fun ByteArray.toHexPrefix(bytes: Int = 6): String =
    take(bytes).joinToString("") { "%02x".format(it) }

/**
 * Formats an HLC timestamp (upper 48 bits = physical ms, lower 16 bits = logical counter) into HH:mm.
 */
fun formatHlcTime(hlcTs: ULong): String {
    if (hlcTs == 0uL) return ""
    val millis = (hlcTs shr 16).toLong()
    if (millis <= 0L) return ""
    return SimpleDateFormat("HH:mm", Locale.getDefault()).format(Date(millis))
}

/**
 * Formats a Unix timestamp (seconds or milliseconds) into HH:mm.
 */
fun formatTimestamp(rawTs: ULong): String {
    if (rawTs == 0uL) return ""
    val millis = if (rawTs < 10_000_000_000uL) rawTs.toLong() * 1000L else rawTs.toLong()
    return SimpleDateFormat("HH:mm", Locale.getDefault()).format(Date(millis))
}

fun formatTotpCode(code: String): String {
    val clean = code.trim()
    return when (clean.length) {
        6 -> "${clean.substring(0, 3)} ${clean.substring(3)}"
        8 -> "${clean.substring(0, 4)} ${clean.substring(4)}"
        else -> clean.chunked(3).joinToString(" ")
    }
}

internal const val TRANSFER_CHUNK_BYTES = 1024L * 1024L
internal const val MESSAGE_PAGE_SIZE = 100
internal const val MAX_LOADED_MESSAGES = 2000

internal data class MessagePage<T>(
    val items: List<T>,
    val hasMore: Boolean,
)

internal fun <T> sliceNewestPage(fetched: List<T>, limit: Int): MessagePage<T> =
    if (fetched.size > limit) {
        MessagePage(fetched.drop(fetched.size - limit), hasMore = true)
    } else {
        MessagePage(fetched, hasMore = false)
    }

internal fun computeRefreshMessageLimit(currentCount: Int): Int =
    currentCount.coerceAtLeast(MESSAGE_PAGE_SIZE).coerceAtMost(MAX_LOADED_MESSAGES)

internal fun <T, K> prependOlderMessages(older: List<T>, existing: List<T>, keyOf: (T) -> K): List<T> {
    if (older.isEmpty()) return existing
    if (existing.isEmpty()) return older
    val seen = existing.mapTo(HashSet(existing.size)) { keyOf(it) }
    val uniqueOlder = older.filter { seen.add(keyOf(it)) }
    if (uniqueOlder.isEmpty()) return existing
    return ArrayList<T>(uniqueOlder.size + existing.size).apply {
        addAll(uniqueOlder)
        addAll(existing)
    }
}
private const val MAX_CACHED_CONVERSATIONS = 16
private val MSG_TYPE_SYSTEM = FfiMsgType.SYSTEM
internal const val PREFS_DRAFTS = "chat_drafts"
internal const val KEY_THEME_MODE = "theme_mode"
internal const val KEY_ACCENT = "accent"
internal const val KEY_LOCALE = "locale"
internal const val KEY_KEEP_ALIVE = "keep_alive_enabled"
internal const val KEY_AUTO_CLIPBOARD_SYNC = "auto_clipboard_sync"
internal const val REFRESH_COALESCE_WINDOW_MS = 80L
private const val MAX_EVENT_BATCH_SIZE = 128
internal const val SEARCH_DEBOUNCE_MS = 220L
private const val TYPING_THROTTLE_MS = 2_000L
private const val TYPING_EXPIRY_MS = 4_000L

internal fun <T : Enum<T>> parseStoredEnum(raw: String?, values: Array<T>, default: T): T =
    if (raw.isNullOrBlank()) default else values.firstOrNull { it.name == raw } ?: default

internal fun normalizeDraftText(text: String): String? =
    if (text.isBlank()) null else text

internal fun normalizeShareText(text: String?, subject: String? = null): String? {
    val body = text?.trim().orEmpty()
    val subj = subject?.trim().orEmpty()
    return when {
        body.isEmpty() && subj.isEmpty() -> null
        body.isEmpty() -> subj
        subj.isEmpty() || body.startsWith(subj) -> body
        else -> "$subj\n$body"
    }
}

internal fun findMatchingMessageIndices(texts: List<String>, query: String): List<Int> {
    val needle = query.trim().lowercase()
    if (needle.isEmpty()) return emptyList()
    return texts.indices.filter { texts[it].lowercase().contains(needle) }
}

internal fun extractSharePayload(intent: Intent?): PendingShare? {
    if (intent == null) return null
    val action = intent.action ?: return null
    if (action != Intent.ACTION_SEND && action != Intent.ACTION_SEND_MULTIPLE) return null
    val text = normalizeShareText(
        intent.getStringExtra(Intent.EXTRA_TEXT),
        intent.getStringExtra(Intent.EXTRA_SUBJECT),
    )
    val uris = buildList {
        if (action == Intent.ACTION_SEND) {
            val single = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
            } else {
                @Suppress("DEPRECATION")
                intent.getParcelableExtra(Intent.EXTRA_STREAM)
            }
            if (single != null) add(single)
        } else {
            val multi = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java)
            } else {
                @Suppress("DEPRECATION")
                intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM)
            }
            if (multi != null) addAll(multi)
        }
    }
    return PendingShare(text = text, uris = uris).takeUnless { it.isEmpty }
}

internal fun computeCoalesceDelayMs(
    nowMs: Long,
    lastFlushMs: Long,
    windowMs: Long = REFRESH_COALESCE_WINDOW_MS,
): Long {
    if (lastFlushMs == Long.MIN_VALUE) return 0L
    val elapsed = nowMs - lastFlushMs
    return if (elapsed in 0 until windowMs) windowMs - elapsed else 0L
}

internal data class PendingMessageAlert<T>(
    val convKey: String,
    val action: MessageAlertAction,
    val message: T,
)

internal class EventRefreshBatch<T> {
    private val touched = LinkedHashMap<String, ByteArray>()
    private val incoming = LinkedHashMap<String, T>()
    var refreshConversations: Boolean = false
        private set
    var refreshClipboard: Boolean = false
        private set
    var refreshActiveMessages: Boolean = false
        private set

    val isEmpty: Boolean
        get() = touched.isEmpty() && !refreshConversations && !refreshClipboard && !refreshActiveMessages && incoming.isEmpty()

    val hasIncomingMessages: Boolean
        get() = incoming.isNotEmpty()

    val touchedConversations: Map<String, ByteArray>
        get() = touched

    fun markConversationTouched(convKey: String, convId: ByteArray) {
        touched.putIfAbsent(convKey, convId)
    }

    fun markConversationsDirty() {
        refreshConversations = true
    }

    fun markClipboardDirty() {
        refreshClipboard = true
    }

    fun markActiveMessagesDirty() {
        refreshActiveMessages = true
    }

    fun recordIncomingMessage(convKey: String, message: T) {
        // Re-insert so the most recently messaged conversation stays last.
        incoming.remove(convKey)
        incoming[convKey] = message
    }

    /**
     * Evaluates alert routing once per affected conversation using its latest message.
     * Keeps every SYSTEM_NOTIFICATION and collapses IN_APP_BANNER to the newest conversation.
     */
    fun resolveAlertsToDispatch(decide: (String) -> MessageAlertAction): List<PendingMessageAlert<T>> {
        if (incoming.isEmpty()) return emptyList()
        val result = mutableListOf<PendingMessageAlert<T>>()
        var latestBanner: PendingMessageAlert<T>? = null
        for ((convKey, message) in incoming) {
            when (val action = decide(convKey)) {
                MessageAlertAction.SYSTEM_NOTIFICATION -> result.add(PendingMessageAlert(convKey, action, message))
                MessageAlertAction.IN_APP_BANNER -> latestBanner = PendingMessageAlert(convKey, action, message)
                else -> Unit
            }
        }
        if (latestBanner != null) {
            result.add(latestBanner)
        }
        return result
    }
}

fun formatBytes(bytes: ULong): String {
    val b = bytes.toDouble()
    return when {
        b >= 1024.0 * 1024.0 * 1024.0 -> String.format(Locale.US, "%.1f GB", b / (1024.0 * 1024.0 * 1024.0))
        b >= 1024.0 * 1024.0 -> String.format(Locale.US, "%.1f MB", b / (1024.0 * 1024.0))
        b >= 1024.0 -> String.format(Locale.US, "%.1f KB", b / 1024.0)
        else -> "${bytes} B"
    }
}

internal fun formatStorageBytes(bytes: ULong): String = formatBytes(bytes)

fun formatSpeed(bytesPerSec: Long): String {
    val b = bytesPerSec.coerceAtLeast(0L).toDouble()
    return when {
        b >= 1024.0 * 1024.0 -> String.format(Locale.US, "%.2f MB/s", b / (1024.0 * 1024.0))
        b >= 1024.0 -> String.format(Locale.US, "%.1f KB/s", b / 1024.0)
        else -> "${b.toLong()} B/s"
    }
}

internal fun isPairingQrUri(raw: String): Boolean =
    raw.trim().startsWith("blinkim://pair", ignoreCase = true)

internal data class TotpBatchInput(
    val otpauthUris: List<String>,
    val migrationUris: List<String>,
    val invalidCount: Int,
) {
    val isEmpty: Boolean get() = otpauthUris.isEmpty() && migrationUris.isEmpty() && invalidCount == 0
}

internal fun parseTotpBatchInput(raw: String): TotpBatchInput {
    val otpauth = mutableListOf<String>()
    val migrations = mutableListOf<String>()
    var invalid = 0
    for (line in raw.lineSequence()) {
        val trimmed = line.trim()
        if (trimmed.isEmpty() || trimmed.startsWith("#")) continue
        when {
            trimmed.startsWith("otpauth://", ignoreCase = true) -> otpauth.add(trimmed)
            trimmed.startsWith("otpauth-migration://", ignoreCase = true) -> migrations.add(trimmed)
            else -> invalid += 1
        }
    }
    return TotpBatchInput(otpauth, migrations, invalid)
}

enum class BackupPassphraseError {
    TOO_SHORT,
    MISMATCH,
}

internal const val MIN_BACKUP_PASSPHRASE_LENGTH = 8

internal fun validateBackupPassphrase(passphrase: String, confirm: String): BackupPassphraseError? = when {
    passphrase.length < MIN_BACKUP_PASSPHRASE_LENGTH -> BackupPassphraseError.TOO_SHORT
    passphrase != confirm -> BackupPassphraseError.MISMATCH
    else -> null
}

internal fun sortQuickDropOnlinePeers(
    devices: List<FfiDeviceInfo>,
    selfDeviceId: ByteArray,
): List<FfiDeviceInfo> {
    return devices
        .filter { it.online && !it.deviceId.contentEquals(selfDeviceId) }
        .sortedWith(
            compareBy<FfiDeviceInfo> {
                when (it.trustLevel) {
                    FfiTrustLevel.SELF_CLUSTER -> 0
                    FfiTrustLevel.VERIFIED -> 1
                    FfiTrustLevel.UNVERIFIED -> 2
                }
            }.thenBy { it.nickname.lowercase() },
        )
}

internal fun summarizeQuickDropFiles(
    session: FfiQuickDropSessionView,
    filesCountText: String,
): String {
    if (session.files.isEmpty()) return ""
    if (session.files.size == 1) return session.files[0].relativePath
    return "${session.files[0].relativePath} · $filesCountText"
}
