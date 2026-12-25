package dev.blinkim.android

import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

internal fun ChatController.createGroup(title: String, memberIds: List<ByteArray>) {
    val engine = gatewayProvider() ?: return
    val cleanTitle = title.trim()
    if (cleanTitle.isEmpty()) return
    scope.launch(ioDispatcher) {
        runCatching { engine.createGroup(cleanTitle, memberIds) }
            .onSuccess { summary ->
                refreshConversations()
                openConversation(summary.convId)
                onShowToast(strings().toastGroupCreated)
            }
            .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
    }
}

internal suspend fun ChatController.loadGroupMembers(convId: ByteArray): List<ByteArray>? =
    withContext(ioDispatcher) {
        onRefreshDevices()
        runCatching { checkNotNull(gatewayProvider()).listConversationMembers(convId) }
            .onFailure { onShowToast(strings().groupMembersLoadFailed) }
            .getOrNull()
    }

internal fun ChatController.inviteToGroup(convId: ByteArray, selected: Set<String>) {
    val group = uiState.value.activeConversation ?: return
    if (group.convType != ConversationType.GROUP || !group.convId.contentEquals(convId) || selected.isEmpty()) return
    val engine = gatewayProvider() ?: return
    scope.launch(ioDispatcher) {
        runCatching {
            // Recheck before rotating the group key. Never silently invite only part of the selection.
            val eligible = groupInviteCandidates(
                engine.listDiscoveredDevices(),
                engine.listConversationMembers(convId),
                engine.selfDeviceId(),
            )
            if (!eligible.keys.containsAll(selected)) {
                onShowToast(strings().groupSelectionChanged)
                return@launch
            }
            engine.inviteToGroup(convId, selected.map { eligible.getValue(it).deviceId })
        }.onSuccess {
            refreshConversations()
            onShowToast(strings().groupInvited)
        }.onFailure { onShowToast(strings().groupInviteFailed) }
    }
}

internal fun ChatController.removeGroupMember(convId: ByteArray, targetId: ByteArray) {
    val engine = gatewayProvider() ?: return
    scope.launch(ioDispatcher) {
        runCatching { engine.removeGroupMember(convId, targetId) }
            .onSuccess {
                refreshConversations()
                onShowToast(strings().toastMemberRemoved)
            }
            .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
    }
}

internal fun ChatController.rotateGroupKey(convId: ByteArray) {
    val engine = gatewayProvider() ?: return
    scope.launch(ioDispatcher) {
        runCatching { engine.rotateGroupKey(convId) }
            .onSuccess {
                refreshConversations()
                onShowToast(strings().toastKeyRotated)
            }
            .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
    }
}

internal fun ChatController.leaveGroup(convId: ByteArray) {
    val engine = gatewayProvider() ?: return
    scope.launch(ioDispatcher) {
        runCatching { engine.leaveGroup(convId) }
            .onSuccess {
                val key = cacheKey(convId)
                invalidateMessageCache(convId)
                onClearTypingConversation(key)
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
                        toastMessage = strings().toastGroupLeft,
                    )
                }
                refreshConversations()
            }
            .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
    }
}
