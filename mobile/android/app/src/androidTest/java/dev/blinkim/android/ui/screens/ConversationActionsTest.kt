package dev.blinkim.android.ui.screens

import android.net.Uri
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.ConversationType
import dev.blinkim.android.toHexPrefix
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import uniffi.blink_ffi.FfiBlobRecord
import uniffi.blink_ffi.FfiConversationSummary
import uniffi.blink_ffi.FfiConversationType
import uniffi.blink_ffi.FfiDeliveryState
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiMsgType
import uniffi.blink_ffi.FfiTrustLevel

class ConversationActionsTest {
    @get:Rule val compose = createComposeRule()

    private fun conversation(id: Byte, type: FfiConversationType, name: String) = FfiConversationSummary(
        ByteArray(32).apply { this[31] = id }, type, name, 0uL, false, 0u, 0uL, null,
    )

    private val direct = conversation(1, ConversationType.CHAT, "First")
    private val group = conversation(2, ConversationType.GROUP, "Second")
    private val self = conversation(3, ConversationType.SELF_CLUSTER, "Personal")
    private val chats = listOf(direct, group, self)

    @Test fun swipeRevealsOneActionAndRequiresConfirmation() {
        val deleted = mutableListOf<FfiConversationSummary>()
        compose.setContent {
            var target by remember { mutableStateOf<FfiConversationSummary?>(null) }
            ChatListScreen(
                state = BlinkUiState(conversations = chats), onOpenConversation = { error("Unexpected open of chat ${it.last()}") },
                onDeleteConversation = { target = it }, onSearchQueryChange = {}, onFilterChange = {},
                onCreateGroup = { _, _ -> }, onConnectManual = {},
            )
            target?.let {
                DeleteConversationDialog(it, onCancel = { target = null }, onConfirm = {
                    deleted.add(it)
                    target = null
                })
            }
        }
        val delete = compose.onNodeWithText("删除")
        compose.onNodeWithText(self.title).performTouchInput { swipeLeft() }
        delete.assertDoesNotExist()
        val first = compose.onNodeWithText(direct.title)
        first.performTouchInput { swipeLeft() }
        delete.assertIsDisplayed()
        first.performTouchInput { swipeRight() }
        delete.assertDoesNotExist()
        first.performTouchInput { swipeLeft() }
        compose.onNodeWithText(group.title).performTouchInput { swipeLeft() }
        delete.performClick()
        compose.onNodeWithText("取消").performClick()
        compose.runOnIdle { assertTrue(deleted.isEmpty()) }
        delete.assertDoesNotExist()
        first.performTouchInput { swipeLeft() }
        delete.performClick()
        compose.onNodeWithText("删除会话").assertIsDisplayed()
        delete.performClick()
        compose.runOnIdle { assertSame(direct, deleted.single()) }
    }

    @Test fun fileActionsLiveInTheMessageSheetAndRememberTheSavedDirectory() {
        val file = FfiBlobRecord(ByteArray(32), "report.pdf", 42uL, "application/pdf", null, 0u, 1u)
        val message = FfiMessageView(
            ByteArray(16), direct.convId, byteArrayOf(3), "1234-5678", 0uL, FfiMsgType.FILE, null,
            "report.pdf", FfiDeliveryState.DELIVERED, false, emptyList(), null, file,
        )
        val state = mutableStateOf(
            BlinkUiState(conversations = chats, activeConvId = direct.convId, messages = listOf(message)),
        )
        val folder = Uri.parse("content://test/tree/downloads/document/downloads")
        val downloads = mutableListOf<FfiMessageView>()
        val opened = mutableListOf<Uri>()
        compose.setContent {
            ChatDetailScreen(
                state = state.value, onBack = {}, onInviteDevices = {}, onDeleteConversation = {}, onSendText = {},
                onSendFile = {}, onPushClipboard = {}, onCopyText = {}, onReply = {},
                onReact = { _, _ -> }, onRecall = {}, onDownloadFile = { downloads.add(it) },
                onOpenLocation = { opened.add(it) },
            )
        }
        compose.onNodeWithText("下载").assertIsDisplayed()
        compose.onNodeWithText("report.pdf").performClick()
        compose.onNodeWithText("打开文件位置").assertIsNotEnabled()
        compose.onAllNodesWithText("下载").onLast().performClick()
        compose.runOnIdle {
            assertSame(message, downloads.single())
            state.value = state.value.copy(fileLocations = mapOf(message.msgId.toHexPrefix(16) to folder))
        }
        compose.onNodeWithContentDescription("会话操作").performClick()
        compose.onNodeWithText("邀请设备").assertDoesNotExist()
        compose.onNodeWithText("端到端加密与会话文件").performClick()
        compose.onAllNodesWithText("report.pdf").onLast().performClick()
        compose.onNodeWithText("重新下载").assertIsEnabled()
        compose.onNodeWithText("打开文件位置").performClick()
        compose.runOnIdle { assertSame(folder, opened.single()) }
    }

    @Test fun detailMenuProtectsBuiltInConversation() {
        val active = mutableStateOf(self)
        var invited = false
        val selected = mutableListOf<FfiConversationSummary>()
        compose.setContent {
            ChatDetailScreen(
                state = BlinkUiState(conversations = chats, activeConvId = active.value.convId),
                onInviteDevices = { invited = true },
                onBack = {}, onDeleteConversation = { selected.add(it) }, onSendText = {},
                onSendFile = {}, onPushClipboard = {}, onCopyText = {}, onReply = {},
                onReact = { _, _ -> }, onRecall = {}, onDownloadFile = {}, onOpenLocation = {},
            )
        }
        val menu = compose.onNodeWithContentDescription("会话操作")
        menu.performClick()
        compose.onNodeWithText("端到端加密与会话文件").assertIsDisplayed()
        compose.onNodeWithText("删除会话").assertDoesNotExist()
        compose.onNodeWithText("邀请设备").assertDoesNotExist()
        compose.runOnIdle { active.value = group }
        menu.performClick()
        compose.onNodeWithText("邀请设备").performClick()
        compose.runOnIdle { assertTrue(invited) }
        menu.performClick()
        compose.onNodeWithText("删除会话").performClick()
        compose.runOnIdle { assertSame(group, selected.single()) }
    }

    @Test fun groupInviteRechecksSelectionWhenDevicesChange() {
        fun device(id: Byte) = FfiDeviceInfo(
            ByteArray(32).apply { this[31] = id }, ByteArray(32), "ABCD-000$id", "QA",
            FfiTrustLevel.UNVERIFIED, "macOS", null, 0u, true,
        )
        val first = device(1)
        val second = device(2)
        val existing = device(3)
        val devices = mutableStateOf(listOf(first, second, existing))
        var invited = emptySet<String>()
        compose.setContent {
            GroupInviteDialog(
                group, devices.value, ByteArray(32),
                loadMembers = { listOf(existing.deviceId.copyOf()) },
                onCancel = {}, onConfirm = { invited = it },
            )
        }
        compose.onNodeWithText("确认邀请").assertIsNotEnabled()
        compose.onNodeWithText("ABCD-0003", substring = true).assertDoesNotExist()
        compose.onNodeWithText("ABCD-0001", substring = true).performClick()
        compose.onNodeWithText("ABCD-0002", substring = true).performClick()
        compose.onNodeWithText("确认邀请 (2)").assertIsEnabled()
        compose.runOnIdle { devices.value = listOf(first.copy(online = false), second) }
        compose.onNodeWithText("确认邀请 (1)").performClick()
        compose.runOnIdle { assertTrue(invited == setOf(second.deviceId.toHexPrefix(32))) }
    }
}
