package dev.blinkim.android

import android.app.Application
import android.content.Context
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.i18n.blinkStringsFor
import dev.blinkim.android.ui.theme.DshAccent
import dev.blinkim.android.ui.theme.ThemeMode
import kotlinx.coroutines.Dispatchers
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
import uniffi.blink_ffi.FfiConversationSummary
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiQuickDropReceivePolicy
import uniffi.blink_ffi.FfiTotpAlgorithm
import java.io.File

class BlinkViewModel(application: Application) : AndroidViewModel(application) {
    private val adapters = BlinkAndroidAdapters(application)
    private val locations = application.getSharedPreferences("download_locations", Context.MODE_PRIVATE)
    private val uiPrefs = application.getSharedPreferences(PREFS_UI, Context.MODE_PRIVATE)
    private val draftPrefs = application.getSharedPreferences(PREFS_DRAFTS, Context.MODE_PRIVATE)
    private val appVersion = resolveAppVersionInfo(application)
    private var gateway: BlinkEngineGateway? = null
    @Volatile private var isForeground: Boolean = true
    @Volatile private var pendingNotificationConvId: ByteArray? = null

    private val _uiState = MutableStateFlow(
        BlinkUiState(
            drafts = loadStoredDrafts(),
            autoClipboardSync = uiPrefs.getBoolean(KEY_AUTO_CLIPBOARD_SYNC, false),
            keepAliveEnabled = uiPrefs.getBoolean(KEY_KEEP_ALIVE, false),
            appVersionName = appVersion.versionName,
            appVersionCode = appVersion.versionCode,
            autoCheckUpdates = uiPrefs.getBoolean(KEY_AUTO_CHECK_UPDATES, true),
            themeMode = parseStoredEnum(uiPrefs.getString(KEY_THEME_MODE, null), enumValues(), ThemeMode.SYSTEM),
            accent = parseStoredEnum(uiPrefs.getString(KEY_ACCENT, null), enumValues(), DshAccent.MIST),
            locale = parseStoredEnum(uiPrefs.getString(KEY_LOCALE, null), enumValues(), BlinkLocale.ZH_CN),
        ),
    )
    val uiState: StateFlow<BlinkUiState> = _uiState.asStateFlow()

    private val devicesController = DevicesController(
        scope = viewModelScope,
        uiState = _uiState,
        gatewayProvider = { gateway },
        strings = ::strings,
        onRefreshConversations = { chatController.refreshConversations() },
        onShowToast = ::showToast,
    )

    private val fileTransferController = ChatFileTransferController(
        scope = viewModelScope,
        uiState = _uiState,
        gatewayProvider = { gateway },
        strings = ::strings,
        appProvider = { getApplication() },
        isForeground = { isForeground },
        persistFileLocation = { msgId, folderUri -> locations.edit().putString(msgId, folderUri).apply() },
        onRefreshMessages = { convId, markRead -> chatController.refreshMessages(convId, markRead) },
        onRefreshConversations = { chatController.refreshConversations() },
        onShowToast = ::showToast,
    )

    private val chatController: ChatController = ChatController(
        scope = viewModelScope,
        uiState = _uiState,
        gatewayProvider = { gateway },
        strings = ::strings,
        isForeground = { isForeground },
        persistDraft = { key, normalized ->
            draftPrefs.edit().apply {
                if (normalized == null) remove(key) else putString(key, normalized)
            }.apply()
        },
        readFileLocation = { msgIdHex -> locations.getString(msgIdHex, null)?.let(Uri::parse) },
        cancelNotification = { convId -> BlinkNotifications.cancelConversation(getApplication(), convId) },
        onRefreshDevices = { devicesController.refreshDevices() },
        onClearTypingConversation = { convKey -> eventCoordinator.clearTypingConversation(convKey) },
        sendUriToConversation = { engine, convId, uri ->
            fileTransferController.sendUriToConversation(engine, convId, uri)
        },
        onShowToast = ::showToast,
    )

    private val clipboardController = ClipboardController(
        scope = viewModelScope,
        uiState = _uiState,
        gatewayProvider = { gateway },
        strings = ::strings,
        persistAutoClipboardSync = { enabled ->
            uiPrefs.edit().putBoolean(KEY_AUTO_CLIPBOARD_SYNC, enabled).apply()
        },
        onRefreshMessages = { convId -> chatController.refreshMessages(convId) },
        onRefreshConversations = { chatController.refreshConversations() },
        onShowToast = ::showToast,
    )

    private val quickDropController = QuickDropController(
        scope = viewModelScope,
        uiState = _uiState,
        gatewayProvider = { gateway },
        strings = ::strings,
        appProvider = { getApplication() },
        onOpenToolboxTool = ::openToolboxTool,
        onShowToast = ::showToast,
    )

    private val totpController = TotpController(
        scope = viewModelScope,
        uiState = _uiState,
        gatewayProvider = { gateway },
        strings = ::strings,
        writeSensitiveClipboard = { text -> adapters.writeSensitiveClipboardText(text) },
        writeUriBytes = { uri, bytes ->
            val resolver = getApplication<Application>().contentResolver
            checkNotNull(resolver.openOutputStream(uri, "wt")).use { out ->
                out.write(bytes)
                out.flush()
            }
        },
        readUriBytes = { uri ->
            val resolver = getApplication<Application>().contentResolver
            checkNotNull(resolver.openInputStream(uri)).use { it.readBytes() }
        },
        onShowToast = ::showToast,
    )

    internal val appBackup = AppBackupController(
        scope = viewModelScope, uiState = _uiState, gatewayProvider = { gateway }, strings = ::strings,
        dataDirProvider = { File(getApplication<Application>().filesDir, "blinkim-db").absolutePath },
        cacheDirProvider = { getApplication<Application>().cacheDir },
        copyFromUri = { uri, dst -> checkNotNull(getApplication<Application>().contentResolver.openInputStream(uri)).use { i -> dst.outputStream().use { i.copyTo(it) } } },
        copyToUri = { src, uri -> checkNotNull(getApplication<Application>().contentResolver.openOutputStream(uri, "wt")).use { o -> src.inputStream().use { it.copyTo(o) } } },
        resolveDisplayName = { uri -> resolveDisplayName(getApplication(), uri) },
        onAfterMerge = ::refreshAll, onShowToast = ::showToast,
    )

    internal val updater = UpdateController(
        scope = viewModelScope, uiState = _uiState, gatewayProvider = { gateway }, strings = ::strings,
        appVersion = appVersion, apkInstaller = AndroidUpdateApkInstaller(application),
        persistAutoCheckUpdates = { enabled -> uiPrefs.edit().putBoolean(KEY_AUTO_CHECK_UPDATES, enabled).apply() },
        onShowToast = ::showToast,
        initialDismissedVersion = uiPrefs.getString(KEY_DISMISSED_UPDATE_VERSION, null),
        persistDismissedVersion = { ver -> uiPrefs.edit().putString(KEY_DISMISSED_UPDATE_VERSION, ver).apply() },
    )

    private val eventCoordinator: BlinkEventCoordinator = BlinkEventCoordinator(
        scope = viewModelScope,
        uiState = _uiState,
        strings = ::strings,
        isForeground = { isForeground },
        onRefreshDevices = { devicesController.refreshDevices(); BlinkKeepAliveService.updateOnlinePeers(getApplication(), _uiState.value.onlinePeerCount) },
        onRefreshConversations = { chatController.refreshConversations() },
        onRefreshMessages = { convId, markRead -> chatController.refreshMessages(convId, markRead) },
        onInvalidateMessageCache = { convId -> chatController.invalidateMessageCache(convId) },
        onRefreshClipboard = { clipboardController.refreshClipboard() },
        onRefreshTotpCodes = { totpController.refreshTotpCodes() },
        onRefreshQuickDrop = { quickDropController.refreshQuickDrop() },
        onHandleQuickDropTerminal = { session -> quickDropController.handleQuickDropTerminal(session) },
        onHandleTransferProgress = { event, batch -> fileTransferController.handleTransferProgress(event, batch) },
        onUpdateStatusChanged = { status -> updater.onStatusChanged(status) },
        onSystemNotify = { s, cid, t, b, n -> BlinkNotifications.notifyMessage(getApplication(), s, cid, t, b, n) },
        onQuickDropNotify = { s, sid, peer, cnt -> BlinkNotifications.notifyQuickDropOffer(getApplication(), s, sid, peer, cnt) },
        onShowToast = ::showToast,
    )

    init {
        BlinkNotifications.ensureChannel(application, strings())
        eventCoordinator.start()
        startEngine()
    }

    private fun loadStoredDrafts(): Map<String, String> =
        draftPrefs.all.entries.mapNotNull { (key, value) ->
            val text = (value as? String)?.let(::normalizeDraftText) ?: return@mapNotNull null
            key to text
        }.toMap()

    private fun strings() = blinkStringsFor(_uiState.value.locale)

    private fun showToast(msg: String) {
        _uiState.update { it.copy(toastMessage = msg) }
    }

    private fun startEngine() {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                adapters.acquireMulticastLock()
                val deviceName = runCatching {
                    Settings.Global.getString(
                        getApplication<Application>().contentResolver,
                        Settings.Global.DEVICE_NAME,
                    )
                }.getOrNull()?.trim().orEmpty().ifBlank {
                    "${Build.MANUFACTURER} ${Build.MODEL}".trim().ifBlank { "Android" }
                }
                val dataDir = File(getApplication<Application>().filesDir, "blinkim-db").absolutePath
                val cfg = FfiBlinkConfig(
                    dataDir = dataDir,
                    deviceName = deviceName,
                    listenPort = 0u,
                    autoDownloadLimit = 26_214_400uL, // 25 MiB (literal avoids Kotlin 2.5 coroutine ULong boxing bug)
                )
                val engine = FfiBlinkEngineGateway(FfiBlinkClient.start(cfg, adapters), adapters)
                if (uiPrefs.getBoolean(KEY_AUTO_CLIPBOARD_SYNC, false)) {
                    runSafely { engine.setAutoClipboardSync(true) }
                }
                gateway = engine
                BlinkNotificationEngineBridge.register(engine) { cid -> viewModelScope.launch(Dispatchers.IO) { chatController.refreshConversations(); if (_uiState.value.activeConvId?.contentEquals(cid) == true) chatController.refreshMessages(cid, markRead = isForeground) } }

                engine.subscribeEvents(object : FfiBlinkEventListener {
                    override fun onEvent(event: FfiBlinkEvent) {
                        eventCoordinator.enqueue(event)
                    }
                })

                adapters.registerNetworkObserver {
                    viewModelScope.launch(Dispatchers.IO) {
                        runSafely { gateway?.onNetworkChanged() }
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
                chatController.refreshConversations()
                devicesController.refreshDevices()
                clipboardController.refreshClipboard()
                totpController.refreshTotpCodesSync(engine)
                updater.onEngineStarted(engine)
                val pending = pendingNotificationConvId
                if (pending != null) {
                    pendingNotificationConvId = null
                    chatController.openConversation(pending)
                } else {
                    _uiState.value.activeConvId?.let { chatController.refreshMessages(it, markRead = isForeground) }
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
            val engine = gateway ?: return@launch
            runCatching { engine.setDeviceName(name) }
                .onSuccess { saved ->
                    _uiState.update { it.copy(deviceName = saved, toastMessage = strings().nameSaved) }
                }
                .onFailure { error ->
                    _uiState.update { it.copy(toastMessage = error.message ?: strings().invalidName) }
                }
        }
    }

    fun refreshAll() {
        viewModelScope.launch(Dispatchers.IO) {
            chatController.refreshConversations()
            devicesController.refreshDevices()
            clipboardController.refreshClipboard()
            gateway?.let { totpController.refreshTotpCodesSync(it) }
            _uiState.value.activeConvId?.let { chatController.refreshMessages(it) }
        }
    }

    fun openToolboxTool(tool: ToolboxTool) {
        _uiState.update { it.copy(activeToolboxTool = tool) }
        when (tool) {
            ToolboxTool.TOTP -> totpController.refreshTotpCodes()
            ToolboxTool.QUICK_DROP -> quickDropController.refreshQuickDrop()
            ToolboxTool.CLIPBOARD -> Unit
        }
    }

    fun closeToolboxTool() = _uiState.update { it.copy(activeToolboxTool = null) }

    fun openConversationFromNotification(convIdHex: String?) {
        val convId = decodeHexBytes(convIdHex) ?: return
        if (gateway != null && _uiState.value.isReady) {
            chatController.openConversation(convId)
        } else {
            pendingNotificationConvId = convId
        }
    }

    fun dismissInAppAlert() = _uiState.update { it.copy(inAppAlert = null) }
    fun locationUnavailable() = showToast(strings().openLocationFailed)
    fun syncKeysNow() {
        refreshAll()
        showToast(strings().actionSyncKeys)
    }

    fun setKeepAliveEnabled(enabled: Boolean) {
        uiPrefs.edit().putBoolean(KEY_KEEP_ALIVE, enabled).apply()
        _uiState.update { it.copy(keepAliveEnabled = enabled) }
        if (enabled) adapters.acquireMulticastLock() else if (!isForeground) adapters.releaseMulticastLock()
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
        updater.onLocaleChanged(locale)
    }

    fun consumeToast() = _uiState.update { it.copy(toastMessage = null) }

    fun onAppLifecycle(state: FfiAppLifecycleState) {
        val nowForeground = state == FfiAppLifecycleState.FOREGROUND
        val wasForeground = isForeground
        isForeground = nowForeground
        if (!nowForeground) {
            chatController.stopTypingIfNeeded()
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
            runSafely { gateway?.onAppLifecycle(state) }
            if (nowForeground && !wasForeground && gateway != null) {
                val active = _uiState.value.activeConvId
                if (active != null) {
                    BlinkNotifications.cancelConversation(getApplication(), active)
                    chatController.refreshMessages(active, markRead = true)
                }
                chatController.refreshConversations()
                devicesController.refreshDevices()
            }
        }
    }

    override fun onCleared() {
        super.onCleared()
        BlinkNotificationEngineBridge.clear(gateway)
        adapters.unregisterNetworkObserver()
        runSafely { gateway?.shutdown() }
        adapters.releaseMulticastLock()
    }

    // Chat delegation
    fun loadOlderMessages() = chatController.loadOlderMessages()
    fun openConversation(convId: ByteArray) = chatController.openConversation(convId)
    fun closeConversation() = chatController.closeConversation()
    fun setConversationPinned(convId: ByteArray, pinned: Boolean) = chatController.setConversationPinned(convId, pinned)
    fun markConversationRead(conv: FfiConversationSummary) = chatController.markConversationRead(conv)
    fun deleteConversation(convId: ByteArray) = chatController.deleteConversation(convId)
    fun openDirectChat(peerDeviceId: ByteArray) = chatController.openDirectChat(peerDeviceId)
    fun createGroup(title: String, memberIds: List<ByteArray>) = chatController.createGroup(title, memberIds)
    suspend fun loadGroupMembers(convId: ByteArray): List<ByteArray>? = chatController.loadGroupMembers(convId)
    fun inviteToGroup(convId: ByteArray, selected: Set<String>) = chatController.inviteToGroup(convId, selected)
    fun removeGroupMember(convId: ByteArray, targetId: ByteArray) = chatController.removeGroupMember(convId, targetId)
    fun rotateGroupKey(convId: ByteArray) = chatController.rotateGroupKey(convId)
    fun leaveGroup(convId: ByteArray) = chatController.leaveGroup(convId)
    fun startForwardMessage(msgId: ByteArray) = chatController.startForwardMessage(msgId)
    fun dismissForwardMessage() = chatController.dismissForwardMessage()
    fun confirmForwardMessage(targetConvId: ByteArray) = chatController.confirmForwardMessage(targetConvId)
    fun submitIncomingShare(payload: PendingShare) = chatController.submitIncomingShare(payload)
    fun dismissIncomingShare() = chatController.dismissIncomingShare()
    fun confirmIncomingShare(targetConvId: ByteArray) = chatController.confirmIncomingShare(targetConvId)
    fun notifyTyping(convId: ByteArray, hasText: Boolean) = chatController.notifyTyping(convId, hasText)
    fun sendText(text: String) = chatController.sendText(text)
    fun addReaction(msgId: ByteArray, emoji: String = "👍") = chatController.addReaction(msgId, emoji)
    fun recallMessage(msgId: ByteArray) = chatController.recallMessage(msgId)
    fun setReplyTarget(msg: FfiMessageView?) = chatController.setReplyTarget(msg)
    fun updateDraft(convId: ByteArray, text: String) = chatController.updateDraft(convId, text)
    fun updateSearchQuery(query: String) = chatController.updateSearchQuery(query)
    fun setChatFilter(filter: ChatFilter) = chatController.setChatFilter(filter)

    // File transfer & storage delegation
    fun downloadFile(message: FfiMessageView) = fileTransferController.downloadFile(message)
    fun cancelDownload(blake3Hash: ByteArray) = fileTransferController.cancelDownload(blake3Hash)
    fun refreshStorageStats() = fileTransferController.refreshStorageStats()
    fun cleanBlobCache() = fileTransferController.cleanBlobCache()
    fun saveDownloadedFile(tree: Uri?, pickerFailed: Boolean = false) =
        fileTransferController.saveDownloadedFile(tree, pickerFailed)
    fun sendPickedFile(uri: Uri) = fileTransferController.sendPickedFile(uri)

    // Devices & pairing delegation
    fun updateDeviceSearchQuery(query: String) = devicesController.updateDeviceSearchQuery(query)
    fun connectManualAddress(ipPort: String) = devicesController.connectManualAddress(ipPort)
    fun openPairingQr(allowSelf: Boolean = _uiState.value.pairingQrAllowSelf) = devicesController.openPairingQr(allowSelf)
    fun dismissPairingQr() = devicesController.dismissPairingQr()
    fun copyPairingUri(uri: String) = devicesController.copyPairingUri(uri)
    fun pairViaScannedQrUri(rawUri: String): String? = devicesController.pairViaScannedQrUri(rawUri)
    fun removeDevice(deviceId: ByteArray) = devicesController.removeDevice(deviceId)
    fun startPairing(device: FfiDeviceInfo) = devicesController.startPairing(device)
    fun confirmPairing(deviceId: ByteArray, pin: String, markAsSelf: Boolean) =
        devicesController.confirmPairing(deviceId, pin, markAsSelf)
    fun dismissPairingDialogs() = devicesController.dismissPairingDialogs()
    fun requestSelfUpgrade(device: FfiDeviceInfo) = devicesController.requestSelfUpgrade(device)
    fun respondSelfUpgrade(deviceId: ByteArray, accept: Boolean) = devicesController.respondSelfUpgrade(deviceId, accept)
    fun cancelSelfUpgrade(deviceId: ByteArray) = devicesController.cancelSelfUpgrade(deviceId)

    // Clipboard delegation
    fun pushClipboardToActiveChat() = clipboardController.pushClipboardToActiveChat()
    fun forwardClipboardToChat(text: String) = clipboardController.forwardClipboardToChat(text)
    fun copyToSystemClipboard(text: String, isFingerprint: Boolean = false) =
        clipboardController.copyToSystemClipboard(text, isFingerprint)
    fun copyClipboardFullText(hash: ByteArray?, fallback: String) =
        clipboardController.copyClipboardFullText(hash, fallback)
    fun updateClipSearchQuery(query: String) = clipboardController.updateClipSearchQuery(query)
    fun setClipFilter(filter: ClipboardFilter) = clipboardController.setClipFilter(filter)
    fun setAutoClipboardSync(enabled: Boolean) = clipboardController.setAutoClipboardSync(enabled)

    // Quick Drop delegation
    fun refreshQuickDrop() = quickDropController.refreshQuickDrop()
    fun selectQuickDropTarget(deviceId: ByteArray) = quickDropController.selectQuickDropTarget(deviceId)
    fun setQuickDropPolicy(policy: FfiQuickDropReceivePolicy) = quickDropController.setQuickDropPolicy(policy)
    fun sendQuickDropUris(targetDeviceId: ByteArray, uris: List<Uri>) =
        quickDropController.sendQuickDropUris(targetDeviceId, uris)
    fun sendQuickDropFolder(targetDeviceId: ByteArray, treeUri: Uri) =
        quickDropController.sendQuickDropFolder(targetDeviceId, treeUri)
    fun respondQuickDrop(sessionId: ByteArray, accept: Boolean) = quickDropController.respondQuickDrop(sessionId, accept)
    fun cancelQuickDrop(sessionId: ByteArray) = quickDropController.cancelQuickDrop(sessionId)
    fun clearQuickDropHistory() = quickDropController.clearQuickDropHistory()
    fun confirmIncomingShareViaQuickDrop(targetDeviceId: ByteArray) =
        quickDropController.confirmIncomingShareViaQuickDrop(targetDeviceId)

    // TOTP delegation
    fun refreshTotpCodes() = totpController.refreshTotpCodes()
    fun updateTotpSearchQuery(query: String) = totpController.updateTotpSearchQuery(query)
    fun toggleTotpMask() = totpController.toggleTotpMask()
    fun previewTotpUri(rawUri: String): String? = totpController.previewTotpUri(rawUri)
    fun refreshTotpPreview() = totpController.refreshTotpPreview()
    fun dismissTotpPreview() = totpController.dismissTotpPreview()
    fun confirmTotpPreview(issuer: String, account: String, note: String, replaceDuplicate: Boolean) =
        totpController.confirmTotpPreview(issuer, account, note, replaceDuplicate)
    fun addTotpManual(
        issuer: String,
        account: String,
        secretOrUri: String,
        algorithm: FfiTotpAlgorithm,
        digits: UByte,
        period: UInt,
        note: String,
    ) = totpController.addTotpManual(issuer, account, secretOrUri, algorithm, digits, period, note)
    fun updateTotpEntry(id: ByteArray, issuer: String, account: String, note: String, pinned: Boolean) =
        totpController.updateTotpEntry(id, issuer, account, note, pinned)
    fun togglePinTotp(id: ByteArray, pinned: Boolean) = totpController.togglePinTotp(id, pinned)
    fun deleteTotpEntry(id: ByteArray) = totpController.deleteTotpEntry(id)
    fun copyTotpCode(code: String) = totpController.copyTotpCode(code)
    fun syncTotpVaultNow() = totpController.syncTotpVaultNow()
    fun importTotpBatchText(rawText: String) = totpController.importTotpBatchText(rawText)
    fun exportTotpUrisToClipboard() = totpController.exportTotpUrisToClipboard()
}
