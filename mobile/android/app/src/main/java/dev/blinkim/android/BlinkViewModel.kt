package dev.blinkim.android

import android.app.Application
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.SystemClock
import android.provider.DocumentsContract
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
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.blink_ffi.FfiAppLifecycleState
import uniffi.blink_ffi.FfiBlinkClient
import uniffi.blink_ffi.FfiBlinkConfig
import uniffi.blink_ffi.FfiBlinkEvent
import uniffi.blink_ffi.FfiBlinkEventListener
import uniffi.blink_ffi.FfiClipboardItemRecord
import uniffi.blink_ffi.FfiConversationSummary
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiSearchHit
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

// Raw values exported by blink_core::ConversationType via UniFFI.
internal object ConversationType {
    const val CHAT: UByte = 0u
    const val GROUP: UByte = 1u
    const val SELF_CLUSTER: UByte = 2u
}

enum class ChatFilter { ALL, UNREAD, GROUPS, SELF_DEVICES }
enum class ClipboardFilter { ALL, TEXT, FILES }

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

data class ReadyFile(val key: String, val messageId: String, val name: String, val source: File)

data class BlinkUiState(
    val isReady: Boolean = false,
    val initError: String? = null,
    val toastMessage: String? = null,
    val selfDeviceId: ByteArray = ByteArray(0),
    val selfFingerprint: String = "----",
    val localPort: Int = 0,
    val deviceName: String = "",
    val conversations: List<FfiConversationSummary> = emptyList(),
    val activeConvId: ByteArray? = null,
    val messages: List<FfiMessageView> = emptyList(),
    val replyTarget: FfiMessageView? = null,
    val searchQuery: String = "",
    val searchHits: List<FfiSearchHit> = emptyList(),
    val chatFilter: ChatFilter = ChatFilter.ALL,
    val devices: List<FfiDeviceInfo> = emptyList(),
    val deviceSearchQuery: String = "",
    val incomingPairing: IncomingPairingPrompt? = null,
    val outgoingPairing: OutgoingPairingState? = null,
    val clipboardItems: List<FfiClipboardItemRecord> = emptyList(),
    val clipSearchQuery: String = "",
    val clipFilter: ClipboardFilter = ClipboardFilter.ALL,
    val downloading: Set<String> = emptySet(),
    val readyFiles: List<ReadyFile> = emptyList(),
    val fileLocations: Map<String, Uri> = emptyMap(),
    val transferProgress: Map<String, Pair<Int, Int>> = emptyMap(),
    val transferSpeed: Map<String, Long> = emptyMap(),
    val autoClipboardSync: Boolean = false,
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

    val totalUnreadCount: Int
        get() = conversations.sumOf { it.unreadCount.toInt() }
}

class BlinkViewModel(application: Application) : AndroidViewModel(application) {
    private val adapters = BlinkAndroidAdapters(application)
    private val locations = application.getSharedPreferences("download_locations", Context.MODE_PRIVATE)
    private var client: FfiBlinkClient? = null
    private val transferSamples = mutableMapOf<String, Pair<Int, Long>>()

    private val _uiState = MutableStateFlow(BlinkUiState())
    val uiState: StateFlow<BlinkUiState> = _uiState.asStateFlow()

    init {
        startEngine()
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
                refreshAll()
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
        viewModelScope.launch(Dispatchers.IO) {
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
                is FfiBlinkEvent.DeviceVerified -> {
                    refreshDevices()
                    _uiState.update {
                        it.copy(
                            incomingPairing = null,
                            outgoingPairing = null,
                            toastMessage = strings().toastPairVerified,
                        )
                    }
                }
                is FfiBlinkEvent.ConversationUpdated -> refreshConversations()
                is FfiBlinkEvent.MessageReceived -> {
                    refreshConversations()
                    val active = _uiState.value.activeConvId
                    if (active != null && active.contentEquals(event.message.convId)) {
                        refreshMessages(active)
                    }
                }
                is FfiBlinkEvent.MessageStateChanged -> {
                    val active = _uiState.value.activeConvId
                    if (active != null && active.contentEquals(event.convId)) {
                        refreshMessages(active)
                    }
                }
                is FfiBlinkEvent.MessageRecalled -> {
                    refreshConversations()
                    val active = _uiState.value.activeConvId
                    if (active != null && active.contentEquals(event.convId)) {
                        refreshMessages(active)
                    }
                }
                is FfiBlinkEvent.ReactionUpdated -> {
                    val active = _uiState.value.activeConvId
                    if (active != null && active.contentEquals(event.convId)) {
                        refreshMessages(active)
                    }
                }
                is FfiBlinkEvent.ClipboardSynced -> {
                    refreshClipboard()
                    refreshConversations()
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
                        _uiState.value.activeConvId?.let { refreshMessages(it) }
                    }
                }
            }
        }
    }

    fun refreshAll() {
        viewModelScope.launch(Dispatchers.IO) {
            refreshConversations()
            refreshDevices()
            refreshClipboard()
            _uiState.value.activeConvId?.let { refreshMessages(it) }
        }
    }

    @Synchronized
    private fun refreshConversations() {
        val engine = client ?: return
        runCatching { engine.listConversations() }.onSuccess { list ->
            _uiState.update { it.copy(conversations = list) }
        }
    }

    @Synchronized
    private fun refreshDevices() {
        val engine = client ?: return
        runCatching { engine.listDiscoveredDevices() }.onSuccess { list ->
            _uiState.update { it.copy(devices = list) }
        }
    }

    @Synchronized
    private fun refreshMessages(convId: ByteArray) {
        val engine = client ?: return
        runCatching { engine.listMessages(convId, null, 200u) }.onSuccess { list ->
            val folders = list.mapNotNull { msg ->
                if (msg.file == null) return@mapNotNull null
                val id = msg.msgId.toHexPrefix(16)
                locations.getString(id, null)?.let { id to Uri.parse(it) }
            }.toMap()
            _uiState.update { state ->
                if (state.activeConvId?.contentEquals(convId) == true) {
                    state.copy(messages = list, fileLocations = folders)
                } else state
            }
            if (_uiState.value.activeConvId?.contentEquals(convId) != true) return
            list.lastOrNull()?.let { last ->
                runCatching { engine.markRead(convId, last.hlcTs) }
            }
        }
    }

    private fun refreshClipboard() {
        val engine = client ?: return
        runCatching { engine.listClipboardItems(50u) }.onSuccess { list ->
            _uiState.update { it.copy(clipboardItems = list) }
        }
    }

    fun openConversation(convId: ByteArray) {
        _uiState.update { it.copy(activeConvId = convId, messages = emptyList(), replyTarget = null) }
        viewModelScope.launch(Dispatchers.IO) {
            refreshMessages(convId)
            refreshConversations()
        }
    }

    fun closeConversation() {
        _uiState.update { it.copy(activeConvId = null, messages = emptyList(), replyTarget = null) }
    }

    fun deleteConversation(convId: ByteArray) {
        val engine = client ?: return
        val target = _uiState.value.conversations.firstOrNull { it.convId.contentEquals(convId) } ?: return
        if (target.convType == ConversationType.SELF_CLUSTER) return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.deleteConversation(convId) }
                .onSuccess {
                    _uiState.update { state ->
                        val active = state.activeConvId?.contentEquals(convId) == true
                        state.copy(
                            conversations = state.conversations.filterNot { it.convId.contentEquals(convId) },
                            searchHits = state.searchHits.filterNot { it.convId.contentEquals(convId) },
                            activeConvId = if (active) null else state.activeConvId,
                            messages = if (active) emptyList() else state.messages,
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

    fun connectManualAddress(ipPort: String) {
        val engine = client ?: return
        val target = ipPort.trim()
        if (target.isEmpty()) return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.connectManualAddress(target) }
                .onSuccess {
                    refreshDevices()
                    showToast("QUIC -> $target")
                }
                .onFailure { err -> showToast(err.message ?: "Connection failed") }
        }
    }

    fun sendText(text: String) {
        val engine = client ?: return
        val convId = _uiState.value.activeConvId ?: return
        val clean = text.trim()
        if (clean.isEmpty()) return
        val replyTo = _uiState.value.replyTarget?.msgId
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.sendText(convId, clean, replyTo, emptyList()) }
                .onSuccess {
                    _uiState.update { it.copy(replyTarget = null) }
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
        viewModelScope.launch(Dispatchers.IO) {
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
                                input.copyTo(output)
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
                app.contentResolver.openInputStream(uri)?.use { input ->
                    outFile.outputStream().use { output -> input.copyTo(output) }
                } ?: error("Cannot read selected file")
                val sent = engine.sendFile(convId, outFile.absolutePath)
                sent.image?.localPath?.takeIf { it != outFile.absolutePath }?.let {
                    outFile.delete()
                    outDir.delete()
                }
            }.onSuccess {
                refreshMessages(convId)
                refreshConversations()
                showToast(strings().toastFileSent)
            }.onFailure { err ->
                showToast(err.message ?: "File send failed")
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

    fun updateSearchQuery(query: String) {
        _uiState.update { it.copy(searchQuery = query) }
        val engine = client ?: return
        if (query.isBlank()) {
            _uiState.update { it.copy(searchHits = emptyList()) }
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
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

    fun setAutoClipboardSync(enabled: Boolean) {
        val engine = client ?: return
        viewModelScope.launch(Dispatchers.IO) {
            engine.setAutoClipboardSync(enabled)
            _uiState.update { it.copy(autoClipboardSync = enabled) }
        }
    }

    fun setThemeMode(mode: ThemeMode) {
        _uiState.update { it.copy(themeMode = mode) }
    }

    fun setAccent(accent: DshAccent) {
        _uiState.update { it.copy(accent = accent) }
    }

    fun setLocale(locale: BlinkLocale) {
        _uiState.update { it.copy(locale = locale) }
    }

    fun consumeToast() {
        _uiState.update { it.copy(toastMessage = null) }
    }

    private fun showToast(msg: String) {
        _uiState.update { it.copy(toastMessage = msg) }
    }

    fun onAppLifecycle(state: FfiAppLifecycleState) {
        viewModelScope.launch(Dispatchers.IO) {
            if (state == FfiAppLifecycleState.FOREGROUND) {
                adapters.acquireMulticastLock()
            } else if (state == FfiAppLifecycleState.SUSPENDED) {
                adapters.releaseMulticastLock()
            }
            runCatching { client?.onAppLifecycle(state) }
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

private const val TRANSFER_CHUNK_BYTES = 512L * 1024L

fun formatBytes(bytes: ULong): String {
    val b = bytes.toDouble()
    return when {
        b >= 1024.0 * 1024.0 * 1024.0 -> String.format(Locale.US, "%.1f GB", b / (1024.0 * 1024.0 * 1024.0))
        b >= 1024.0 * 1024.0 -> String.format(Locale.US, "%.1f MB", b / (1024.0 * 1024.0))
        b >= 1024.0 -> String.format(Locale.US, "%.1f KB", b / 1024.0)
        else -> "${bytes} B"
    }
}

fun formatSpeed(bytesPerSec: Long): String {
    val b = bytesPerSec.coerceAtLeast(0L).toDouble()
    return when {
        b >= 1024.0 * 1024.0 -> String.format(Locale.US, "%.2f MB/s", b / (1024.0 * 1024.0))
        b >= 1024.0 -> String.format(Locale.US, "%.1f KB/s", b / 1024.0)
        else -> "${b.toLong()} B/s"
    }
}
