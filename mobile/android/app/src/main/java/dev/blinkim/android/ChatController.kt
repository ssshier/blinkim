package dev.blinkim.android

import android.net.Uri
import android.os.SystemClock
import dev.blinkim.android.ui.i18n.BlinkStrings
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.blink_ffi.FfiConversationSummary
import uniffi.blink_ffi.FfiMessageView
import java.util.LinkedHashMap
import java.util.concurrent.atomic.AtomicLong

internal class ChatController(
    internal val scope: CoroutineScope,
    internal val uiState: MutableStateFlow<BlinkUiState>,
    internal val gatewayProvider: () -> BlinkEngineGateway?,
    internal val strings: () -> BlinkStrings,
    private val isForeground: () -> Boolean,
    private val persistDraft: (String, String?) -> Unit,
    private val readFileLocation: (String) -> Uri?,
    internal val cancelNotification: (ByteArray) -> Unit,
    internal val onRefreshDevices: () -> Unit,
    internal val onClearTypingConversation: (String) -> Unit,
    private val sendUriToConversation: (BlinkEngineGateway, ByteArray, Uri) -> Unit,
    internal val onShowToast: (String) -> Unit,
    private val elapsedRealtimeMs: () -> Long = { SystemClock.elapsedRealtime() },
    internal val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
) {
    private var searchJob: Job? = null
    private val openRequestSeq = AtomicLong(0L)
    private val messageCacheLock = Any()
    private val convRefreshLock = Any()
    private val msgRefreshLock = Any()
    private val messageCache = object : LinkedHashMap<String, MessagePage<FfiMessageView>>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, MessagePage<FfiMessageView>>?): Boolean =
            size > MAX_CACHED_CONVERSATIONS
    }
    private val typingLock = Any()
    private var lastTypingConvKey: String? = null
    private var lastTypingConvId: ByteArray? = null
    private var lastTypingSentAtMs: Long = 0L

    private fun getCachedMessages(convId: ByteArray): MessagePage<FfiMessageView>? =
        synchronized(messageCacheLock) { messageCache[cacheKey(convId)] }

    private fun putCachedMessages(convId: ByteArray, page: MessagePage<FfiMessageView>) {
        synchronized(messageCacheLock) { messageCache[cacheKey(convId)] = page }
    }

    fun invalidateMessageCache(convId: ByteArray) {
        synchronized(messageCacheLock) { messageCache.remove(cacheKey(convId)) }
    }

    private fun resolveFileLocations(list: List<FfiMessageView>): Map<String, Uri> =
        list.mapNotNull { msg ->
            if (msg.file == null) return@mapNotNull null
            val id = msg.msgId.toHexPrefix(16)
            readFileLocation(id)?.let { id to it }
        }.toMap()

    fun refreshConversations(): List<FfiConversationSummary>? = synchronized(convRefreshLock) {
        val engine = gatewayProvider() ?: return null
        var latest: List<FfiConversationSummary>? = null
        runCatching { engine.listConversations() }.onSuccess { list ->
            latest = list
            uiState.update { it.copy(conversations = list) }
        }
        latest
    }

    fun refreshMessages(convId: ByteArray, markRead: Boolean = isForeground()): Unit =
        synchronized(msgRefreshLock) {
            val engine = gatewayProvider() ?: return
            val currentState = uiState.value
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
                uiState.update { state ->
                    if (state.activeConvId?.contentEquals(convId) == true) {
                        state.copy(
                            messages = page.items,
                            fileLocations = folders,
                            isLoadingMessages = false,
                            hasMoreMessages = page.hasMore,
                        )
                    } else state
                }
                if (!markRead || !isForeground() || uiState.value.activeConvId?.contentEquals(convId) != true) return
                page.items.lastOrNull()?.let { last ->
                    runSafely { engine.markRead(convId, last.hlcTs) }
                }
            }
        }

    fun loadOlderMessages() {
        val engine = gatewayProvider() ?: return
        val snapshot = uiState.value
        val convId = snapshot.activeConvId ?: return
        if (snapshot.isLoadingOlderMessages || !snapshot.hasMoreMessages) return
        val oldestHlc = snapshot.messages.firstOrNull()?.hlcTs ?: return
        uiState.update { state ->
            if (state.activeConvId?.contentEquals(convId) == true) {
                state.copy(isLoadingOlderMessages = true)
            } else state
        }
        scope.launch(ioDispatcher) {
            synchronized(msgRefreshLock) {
                val res = runCatching {
                    engine.listMessages(convId, oldestHlc, (MESSAGE_PAGE_SIZE + 1).toUInt())
                }.getOrNull()
                if (res == null) {
                    uiState.update { it.copy(isLoadingOlderMessages = false) }
                    return@synchronized
                }
                val page = sliceNewestPage(res, MESSAGE_PAGE_SIZE)
                var mergedForCache: List<FfiMessageView>? = null
                uiState.update { state ->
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

    fun openConversation(convId: ByteArray) {
        stopTypingIfNeeded()
        val seq = openRequestSeq.incrementAndGet()
        cancelNotification(convId)
        val cached = getCachedMessages(convId)
        val engine = gatewayProvider()
        if (cached != null || engine == null) {
            val folders = cached?.items?.let { resolveFileLocations(it) }.orEmpty()
            uiState.update { state ->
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
            scope.launch(ioDispatcher) {
                refreshMessages(convId, markRead = isForeground())
                refreshConversations()
            }
            return
        }
        // Preload messages from local SQLite before revealing detail to avoid an empty-frame flash.
        scope.launch(ioDispatcher) {
            val raw = runCatching { engine.listMessages(convId, null, (MESSAGE_PAGE_SIZE + 1).toUInt()) }.getOrNull()
            if (openRequestSeq.get() != seq) return@launch
            val page = raw?.let { sliceNewestPage(it, MESSAGE_PAGE_SIZE) }
            if (page != null) { putCachedMessages(convId, page) }
            val list = page?.items
            val folders = list?.let { resolveFileLocations(it) }.orEmpty()
            uiState.update { state ->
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
            if (isForeground()) {
                list?.lastOrNull()?.let { last ->
                    runSafely { engine.markRead(convId, last.hlcTs) }
                }
            }
            refreshConversations()
        }
    }

    fun closeConversation() {
        stopTypingIfNeeded()
        openRequestSeq.incrementAndGet()
        uiState.update {
            it.copy(
                activeConvId = null,
                isLoadingMessages = false,
                hasMoreMessages = false,
                isLoadingOlderMessages = false,
                replyTarget = null,
            )
        }
        scope.launch(ioDispatcher) {
            refreshConversations()
        }
    }

    fun setConversationPinned(convId: ByteArray, pinned: Boolean) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.setConversationPinned(convId, pinned) }
                .onSuccess {
                    refreshConversations()
                    onShowToast(
                        if (pinned) strings().toastConversationPinned else strings().toastConversationUnpinned,
                    )
                }
                .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
        }
    }

    fun markConversationRead(conv: FfiConversationSummary) {
        if (conv.unreadCount == 0u) return
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            val upToHlc = if (conv.lastMsgHlc > 0uL) {
                conv.lastMsgHlc
            } else {
                runCatching { engine.listMessages(conv.convId, null, 1u) }
                    .getOrNull()
                    ?.lastOrNull()
                    ?.hlcTs ?: return@launch
            }
            runCatching { engine.markRead(conv.convId, upToHlc) }
                .onSuccess {
                    cancelNotification(conv.convId)
                    refreshConversations()
                }
                .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
        }
    }

    fun deleteConversation(convId: ByteArray) {
        val engine = gatewayProvider() ?: return
        val target = uiState.value.conversations.firstOrNull { it.convId.contentEquals(convId) } ?: return
        if (target.convType == ConversationType.SELF_CLUSTER) return
        scope.launch(ioDispatcher) {
            runCatching { engine.deleteConversation(convId) }
                .onSuccess {
                    invalidateMessageCache(convId)
                    updateDraft(convId, "")
                    cancelNotification(convId)
                    uiState.update { state ->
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
                .onFailure { onShowToast(strings().toastConversationDeleteFailed) }
        }
    }

    fun openDirectChat(peerDeviceId: ByteArray) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.openDirectChat(peerDeviceId) }
                .onSuccess { summary ->
                    refreshConversations()
                    openConversation(summary.convId)
                }
                .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
        }
    }


    fun startForwardMessage(msgId: ByteArray) {
        uiState.update { it.copy(forwardMessageId = msgId) }
    }

    fun dismissForwardMessage() {
        uiState.update { it.copy(forwardMessageId = null) }
    }

    fun confirmForwardMessage(targetConvId: ByteArray) {
        val engine = gatewayProvider() ?: return
        val msgId = uiState.value.forwardMessageId ?: return
        uiState.update { it.copy(forwardMessageId = null) }
        scope.launch(ioDispatcher) {
            runCatching { engine.forwardMessage(msgId, targetConvId) }
                .onSuccess {
                    refreshConversations()
                    openConversation(targetConvId)
                    onShowToast(strings().toastMessageForwarded)
                }
                .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
        }
    }

    fun submitIncomingShare(payload: PendingShare) {
        if (payload.isEmpty) return
        uiState.update { it.copy(pendingShare = payload) }
    }

    fun dismissIncomingShare() {
        uiState.update { it.copy(pendingShare = null) }
    }

    fun confirmIncomingShare(targetConvId: ByteArray) {
        val engine = gatewayProvider() ?: return
        val share = uiState.value.pendingShare ?: return
        uiState.update { it.copy(pendingShare = null) }
        scope.launch(ioDispatcher) {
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
                onShowToast(strings().toastSharedSent)
            }.onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
        }
    }

    fun notifyTyping(convId: ByteArray, hasText: Boolean) {
        val engine = gatewayProvider() ?: return
        val conv = uiState.value.conversations.firstOrNull { it.convId.contentEquals(convId) }
        if (conv?.convType == ConversationType.SELF_CLUSTER) return
        if (!hasText) {
            stopTypingIfNeeded(convId)
            return
        }
        val key = cacheKey(convId)
        val now = elapsedRealtimeMs()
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
            scope.launch(ioDispatcher) {
                runSafely { engine.sendTyping(convId, true) }
            }
        }
    }

    fun stopTypingIfNeeded(onlyConvId: ByteArray? = null) {
        val target: ByteArray = synchronized(typingLock) {
            val cur = lastTypingConvId ?: return
            if (onlyConvId != null && !cur.contentEquals(onlyConvId)) return
            lastTypingConvKey = null
            lastTypingConvId = null
            lastTypingSentAtMs = 0L
            cur
        }
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runSafely { engine.sendTyping(target, false) }
        }
    }

    fun sendText(text: String) {
        val engine = gatewayProvider() ?: return
        val convId = uiState.value.activeConvId ?: return
        val clean = text.trim()
        if (clean.isEmpty()) return
        stopTypingIfNeeded(convId)
        val replyTo = uiState.value.replyTarget?.msgId
        scope.launch(ioDispatcher) {
            runCatching { engine.sendText(convId, clean, replyTo, emptyList()) }
                .onSuccess {
                    uiState.update { it.copy(replyTarget = null) }
                    updateDraft(convId, "")
                    refreshMessages(convId)
                    refreshConversations()
                }
                .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
        }
    }

    fun addReaction(msgId: ByteArray, emoji: String = "👍") {
        val engine = gatewayProvider() ?: return
        val convId = uiState.value.activeConvId ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.addReaction(msgId, emoji) }
                .onSuccess { refreshMessages(convId) }
                .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
        }
    }

    fun recallMessage(msgId: ByteArray) {
        val engine = gatewayProvider() ?: return
        val convId = uiState.value.activeConvId ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.recallMessage(msgId) }
                .onSuccess {
                    refreshMessages(convId)
                    refreshConversations()
                }
                .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
        }
    }

    fun setReplyTarget(msg: FfiMessageView?) {
        uiState.update { it.copy(replyTarget = msg) }
    }

    fun updateDraft(convId: ByteArray, text: String) {
        val key = cacheKey(convId)
        if (key.isEmpty()) return
        val normalized = normalizeDraftText(text)
        if (uiState.value.drafts[key] == normalized) return
        uiState.update { state ->
            val next = if (normalized == null) state.drafts - key else state.drafts + (key to normalized)
            state.copy(drafts = next)
        }
        persistDraft(key, normalized)
    }

    fun updateSearchQuery(query: String) {
        searchJob?.cancel()
        searchJob = null
        if (query.isBlank()) {
            uiState.update { it.copy(searchQuery = query, searchHits = emptyList()) }
            return
        }
        uiState.update { it.copy(searchQuery = query) }
        val engine = gatewayProvider() ?: return
        searchJob = scope.launch(ioDispatcher) {
            delay(SEARCH_DEBOUNCE_MS)
            runCatching { engine.searchMessages(query.trim(), 40u) }
                .onSuccess { hits ->
                    uiState.update { state ->
                        if (state.searchQuery != query) state
                        else state.copy(
                            searchHits = hits.filter { hit ->
                                state.conversations.any { it.convId.contentEquals(hit.convId) }
                            },
                        )
                    }
                }
        }
    }

    fun setChatFilter(filter: ChatFilter) {
        uiState.update { it.copy(chatFilter = filter) }
    }
}
