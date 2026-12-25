package dev.blinkim.android.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.*
import dev.blinkim.android.BlinkUiState
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import uniffi.blink_ffi.FfiDeliveryState
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiMsgType
import uniffi.blink_ffi.FfiTrustLevel

class ChatAndDevicesTest {
    @get:Rule val compose = createComposeRule()

    @Test fun bubblesWrapContentAndCapWidth() {
        val short = "好"
        val medium = "一条中等长度的消息"
        val long = "这是一条需要自动换行的长消息。".repeat(3)
        val narrow = "longtextwithoutspaces".repeat(3)
        compose.setContent {
            Column {
                for (text in listOf(short, medium, long, narrow)) {
                    Column(Modifier.width(if (text == narrow) 240.dp else 360.dp)) {
                        val message = FfiMessageView(
                            byteArrayOf(1), byteArrayOf(2), byteArrayOf(3), "1234-5678",
                            1_750_000_000_000uL shl 16, FfiMsgType.TEXT, null, text,
                            FfiDeliveryState.DELIVERED, false, emptyList(), null, null,
                        )
                        MessageBubbleRow(
                            msg = message, isSelf = text != narrow, replySnippet = null,
                            onCopyText = {}, onPreview = {}, onTapMessage = {}, onLongPressMessage = {},
                        )
                    }
                }
            }
        }
        fun bubble(text: String) = compose.onNode(hasText(text) and hasClickAction()).getUnclippedBoundsInRoot()
        val small = bubble(short)
        val middle = bubble(medium)
        val full = bubble(long)
        val peer = bubble(narrow)
        assertTrue("short=$small medium=$middle full=$full", small.width < middle.width && middle.width < full.width)
        assertTrue("long=$full", full.width <= 286.5.dp && full.height > small.height)
        assertTrue("narrow=$peer", peer.width <= 192.5.dp && peer.height > small.height)
    }

    @Test fun deleteRequiresConfirmationAndTargetsExactPeer() {
        val first = FfiDeviceInfo(
            ByteArray(16), ByteArray(32), "ABCD-0001", "QA", FfiTrustLevel.UNVERIFIED, "macOS", null, 123u, false,
        )
        val second = first.copy(deviceId = ByteArray(16).apply { this[15] = 2 }, shortFingerprint = "ABCD-0002")
        val removed = mutableListOf<ByteArray>()
        compose.setContent {
            DevicesScreen(
                state = BlinkUiState(devices = listOf(first, second)),
                onRefresh = {}, onSearchQueryChange = {}, onConnectManual = {},
                onOpenDirectChat = {}, onStartPairing = {}, onRemoveDevice = { removed.add(it) },
                onConfirmPairing = { _, _, _ -> }, onDismissPairing = {},
                onRequestSelfUpgrade = {}, onRespondSelfUpgrade = { _, _ -> }, onCancelSelfUpgrade = {},
                onOpenPairingQr = {}, onDismissPairingQr = {},
                onOpenPairingScanner = {}, onCopyPairingUri = {},
            )
        }
        val button = compose.onNodeWithContentDescription("删除设备 · ABCD-0002")
        button.performScrollTo().performClick()
        compose.onNodeWithText("取消").performClick()
        compose.runOnIdle { assertTrue(removed.isEmpty()) }
        button.performClick()
        compose.onNode(hasText("删除设备") and hasClickAction()).performClick()
        compose.runOnIdle { assertArrayEquals(second.deviceId, removed.single()) }
    }
}
