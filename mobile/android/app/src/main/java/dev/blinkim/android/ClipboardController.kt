package dev.blinkim.android

import dev.blinkim.android.ui.i18n.BlinkStrings
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

internal class ClipboardController(
    private val scope: CoroutineScope,
    private val uiState: MutableStateFlow<BlinkUiState>,
    private val gatewayProvider: () -> BlinkEngineGateway?,
    private val strings: () -> BlinkStrings,
    private val persistAutoClipboardSync: (Boolean) -> Unit,
    private val onRefreshMessages: (ByteArray) -> Unit,
    private val onRefreshConversations: () -> Unit,
    private val onShowToast: (String) -> Unit,
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
) {
    fun refreshClipboard() {
        val engine = gatewayProvider() ?: return
        runCatching { engine.listClipboardItems(50u) }.onSuccess { list ->
            uiState.update { it.copy(clipboardItems = list) }
        }
    }

    fun pushClipboardToActiveChat() {
        val engine = gatewayProvider() ?: return
        val convId = uiState.value.activeConvId
            ?: uiState.value.conversations.firstOrNull { it.convType == ConversationType.SELF_CLUSTER }?.convId
            ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.pushClipboard(convId) }
                .onSuccess {
                    if (uiState.value.activeConvId?.contentEquals(convId) == true) {
                        onRefreshMessages(convId)
                    }
                    refreshClipboard()
                    onRefreshConversations()
                    onShowToast(strings().toastClipPushed)
                }
                .onFailure { err ->
                    onShowToast(
                        formatFriendlyClipboardError(err.message, strings(), strings().toastActionFailed),
                    )
                }
        }
    }

    fun forwardClipboardToChat(text: String) {
        val engine = gatewayProvider() ?: return
        val convId = uiState.value.activeConvId
            ?: uiState.value.conversations.firstOrNull { it.convType == ConversationType.SELF_CLUSTER }?.convId
            ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.sendText(convId, text, null, emptyList()) }
                .onSuccess {
                    onRefreshConversations()
                    if (uiState.value.activeConvId?.contentEquals(convId) == true) {
                        onRefreshMessages(convId)
                    }
                    onShowToast(strings().toastForwarded)
                }
                .onFailure { err ->
                    onShowToast(
                        formatFriendlyClipboardError(err.message, strings(), strings().toastActionFailed),
                    )
                }
        }
    }

    fun copyToSystemClipboard(text: String, isFingerprint: Boolean = false) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.writeClipboardText(text) }
                .onSuccess {
                    onShowToast(if (isFingerprint) strings().toastFpCopied else strings().toastCopied)
                }
                .onFailure { err ->
                    onShowToast(
                        formatFriendlyClipboardError(err.message, strings(), strings().toastActionFailed),
                    )
                }
        }
    }

    fun copyClipboardFullText(hash: ByteArray?, fallback: String) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            val full = if (hash != null) {
                runCatching { engine.readClipboardFullText(hash) }.getOrNull()?.takeIf { it.isNotEmpty() }
            } else {
                null
            } ?: fallback
            runCatching { engine.writeClipboardText(full) }
                .onSuccess { onShowToast(strings().toastCopied) }
                .onFailure { err ->
                    onShowToast(
                        formatFriendlyClipboardError(err.message, strings(), strings().toastActionFailed),
                    )
                }
        }
    }

    fun updateClipSearchQuery(query: String) {
        uiState.update { it.copy(clipSearchQuery = query) }
    }

    fun setClipFilter(filter: ClipboardFilter) {
        uiState.update { it.copy(clipFilter = filter) }
    }

    fun setAutoClipboardSync(enabled: Boolean) {
        persistAutoClipboardSync(enabled)
        uiState.update { it.copy(autoClipboardSync = enabled) }
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.setAutoClipboardSync(enabled) }
        }
    }
}
