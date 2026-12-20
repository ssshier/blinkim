package dev.blinkim.android.ui.screens

import java.util.Calendar
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiDeliveryState
import uniffi.blink_ffi.FfiMsgType

class ChatGroupingTest {
    private fun message(millis: Long, sender: Byte = 1, type: FfiMsgType = FfiMsgType.TEXT) = FfiMessageView(
        ByteArray(16), ByteArray(32), byteArrayOf(sender), "ABCD-1234",
        millis.toULong() shl 16, type, null, "test", FfiDeliveryState.DELIVERED, false, emptyList(), null, null,
    )

    private fun localTime(hour: Int) = Calendar.getInstance().apply {
        clear()
        set(2026, Calendar.DECEMBER, 16, hour, 0, 0)
    }.timeInMillis

    @Test fun sameSenderWithinFiveMinutesSharesHeader() {
        val start = localTime(10)
        val first = message(start)
        assertTrue(shouldGroupMessages(first, message(start + 300_000, type = FfiMsgType.FILE)))
        assertFalse(shouldGroupMessages(first, message(start + 300_001)))
        assertFalse(shouldGroupMessages(first, message(start + 1, sender = 2)))
    }

    @Test fun localMidnightAndSystemMessagesBreakGroups() {
        val midnight = localTime(0)
        assertFalse(shouldGroupMessages(message(midnight - 1), message(midnight)))
        val system = message(midnight + 1, type = FfiMsgType.SYSTEM)
        assertFalse(shouldGroupMessages(message(midnight), system))
        assertFalse(shouldGroupMessages(system, message(midnight + 2)))
    }

    @Test fun senderFingerprintIsDisplayedOnlyOnce() {
        val fp = "ABCD-1234"
        assertEquals(fp to null, splitSenderLabel("  ", fp))
        assertEquals(fp to null, splitSenderLabel(" abcd-1234 ", fp))
        assertEquals("手机" to fp, splitSenderLabel(" 手机 ", fp))
        assertEquals("手机" to null, splitSenderLabel("手机", ""))
    }
}
