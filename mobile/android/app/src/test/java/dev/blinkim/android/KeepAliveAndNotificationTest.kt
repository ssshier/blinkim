package dev.blinkim.android

import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.i18n.blinkStringsFor
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.blink_ffi.FfiBlinkEvent
import uniffi.blink_ffi.FfiDeliveryState
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiMsgType
import uniffi.blink_ffi.FfiQuickDropDirection
import uniffi.blink_ffi.FfiQuickDropSessionView
import uniffi.blink_ffi.FfiQuickDropStatus
import uniffi.blink_ffi.FfiTrustLevel

class KeepAliveAndNotificationTest {

    private val testScope = CoroutineScope(Dispatchers.Unconfined)

    @Test
    fun detectRomBrand_classifiesMajorOemsAndFallback() {
        assertEquals(RomBrand.XIAOMI, detectRomBrand("Xiaomi", "Redmi"))
        assertEquals(RomBrand.XIAOMI, detectRomBrand("POCO", "poco"))
        assertEquals(RomBrand.HUAWEI, detectRomBrand("HUAWEI", "HONOR"))
        assertEquals(RomBrand.OPPO, detectRomBrand("OnePlus", "OnePlus"))
        assertEquals(RomBrand.OPPO, detectRomBrand("realme", "realme"))
        assertEquals(RomBrand.VIVO, detectRomBrand("vivo", "iQOO"))
        assertEquals(RomBrand.SAMSUNG, detectRomBrand("samsung", "samsung"))
        assertEquals(RomBrand.GENERIC, detectRomBrand("Google", "google"))
        assertEquals(RomBrand.GENERIC, detectRomBrand(null, null))
    }

    @Test
    fun keepAliveStrings_allLocalesProvideNonEmptyRomSteps() {
        for (locale in BlinkLocale.values()) {
            val s = blinkStringsFor(locale).keepAlive
            for (brand in RomBrand.values()) {
                assertTrue(
                    "Expected non-empty ROM steps for $locale / $brand",
                    s.romSteps(brand).isNotEmpty(),
                )
            }
            assertTrue(s.keepAliveOnlineBody(0).isNotBlank())
            assertTrue(s.keepAliveOnlineBody(3).contains("3"))
            assertTrue(s.notifQuickDropBody("MacBook", 2).contains("MacBook"))
        }
    }

    @Test
    fun notificationActionDispatcher_quickReplyAndMarkRead() {
        val gw = FakeBlinkEngineGateway()
        val convId = ByteArray(32) { 0x2A }
        val existingMsg = fakeMessage(convId = convId, hlcTs = 4200uL)
        gw.messagesByConv[cacheKey(convId)] = mutableListOf(existingMsg)

        // Blank reply is ignored
        assertFalse(BlinkNotificationActionDispatcher.handleQuickReply(gw, convId, "   "))
        assertEquals(0, gw.sentTexts.size)

        // Valid quick reply sends text and marks read
        assertTrue(BlinkNotificationActionDispatcher.handleQuickReply(gw, convId, "  On my way!  "))
        assertEquals(1, gw.sentTexts.size)
        assertEquals("On my way!", gw.sentTexts.first())
        assertTrue(gw.markedReadCalls.isNotEmpty())

        // Mark as read marks the latest message HLC
        gw.markedReadCalls.clear()
        assertTrue(BlinkNotificationActionDispatcher.handleMarkRead(gw, convId))
        assertEquals(1, gw.markedReadCalls.size)
        assertEquals(4200uL, gw.markedReadCalls.first())
    }

    @Test
    fun quickDropOffer_backgroundNotifiesAndForegroundToasts() {
        val uiState = MutableStateFlow(BlinkUiState())
        var foreground = false
        val notified = mutableListOf<Triple<ByteArray, String, Int>>()
        val toasts = mutableListOf<String>()

        val coordinator = BlinkEventCoordinator(
            scope = testScope,
            uiState = uiState,
            strings = { blinkStringsFor(BlinkLocale.EN_US) },
            isForeground = { foreground },
            onRefreshDevices = {},
            onRefreshConversations = { emptyList() },
            onRefreshMessages = { _, _ -> },
            onInvalidateMessageCache = {},
            onRefreshClipboard = {},
            onRefreshTotpCodes = {},
            onRefreshQuickDrop = {},
            onHandleQuickDropTerminal = {},
            onHandleTransferProgress = { _, _ -> },
            onSystemNotify = { _, _, _, _, _ -> },
            onQuickDropNotify = { _, sid, peer, count -> notified += Triple(sid, peer, count) },
            onShowToast = { msg -> toasts += msg },
            elapsedRealtimeMs = { 0L },
            ioDispatcher = Dispatchers.Unconfined,
        )
        coordinator.start()

        val session = FfiQuickDropSessionView(
            sessionId = ByteArray(16) { 0x11 },
            peerId = ByteArray(32) { 0x22 },
            peerName = "Desk-Mac",
            peerTrust = FfiTrustLevel.SELF_CLUSTER,
            direction = FfiQuickDropDirection.RECEIVING,
            status = FfiQuickDropStatus.PENDING_OFFER,
            files = emptyList(),
            totalBytes = 3072uL,
            transferredBytes = 0uL,
            completedFiles = 0u,
            saveDir = null,
            savedPaths = emptyList(),
            error = null,
            createdAtMs = 1000uL,
            updatedAtMs = 1000uL,
        )

        // Background: fires Quick Drop notification, no foreground toast
        coordinator.enqueue(FfiBlinkEvent.QuickDropOffered(session))
        assertEquals(1, notified.size)
        assertEquals("Desk-Mac", notified.first().second)
        assertEquals(1, notified.first().third)
        assertTrue(toasts.isEmpty())

        // Foreground: shows toast instead of notification
        foreground = true
        coordinator.enqueue(FfiBlinkEvent.QuickDropOffered(session))
        assertEquals(1, notified.size)
        assertEquals(1, toasts.size)
    }

    @Test
    fun quickDropNotificationId_doesNotCollideWithKeepAliveId() {
        val id = quickDropNotificationIdFor(ByteArray(16) { 0x07 })
        assertTrue(id >= 3000)
        assertTrue(id != BlinkNotifications.NOTIFICATION_ID_KEEP_ALIVE)
        assertTrue(id != BlinkNotifications.NOTIFICATION_ID_MESSAGE_SUMMARY)
    }

    private fun fakeMessage(convId: ByteArray, hlcTs: ULong) = FfiMessageView(
        msgId = ByteArray(16) { 0x01 },
        convId = convId,
        senderId = ByteArray(32) { 0x02 },
        senderFingerprint = "abcd1234",
        hlcTs = hlcTs,
        msgType = FfiMsgType.TEXT,
        replyToId = null,
        plainText = "hello",
        state = FfiDeliveryState.DELIVERED,
        isRecalled = false,
        reactionsSummary = emptyList(),
        image = null,
        file = null,
    )
}
