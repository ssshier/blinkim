package dev.blinkim.android.ui.screens

import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.i18n.blinkStringsFor
import dev.blinkim.android.ui.theme.DshAccent
import java.util.Calendar
import java.util.Locale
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

    @Test fun dateDividerFollowsInAppLocaleNotSystemLocale() {
        val prev = Locale.getDefault()
        try {
            Locale.setDefault(Locale.US)
            val cal = Calendar.getInstance().apply {
                set(Calendar.MONTH, Calendar.DECEMBER)
                set(Calendar.DAY_OF_MONTH, 20)
                set(Calendar.HOUR_OF_DAY, 12)
            }
            val ms = cal.timeInMillis
            assertEquals("12月20日", formatHlcDateLabel(ms, BlinkLocale.ZH_CN))
            assertEquals("12月20日", formatHlcDateLabel(ms, BlinkLocale.JA_JP))
            assertEquals("12월 20일", formatHlcDateLabel(ms, BlinkLocale.KO_KR))
            assertEquals("Dec 20", formatHlcDateLabel(ms, BlinkLocale.EN_US))
        } finally {
            Locale.setDefault(prev)
        }
    }

    @Test fun koreanAccentShortNamesPreserveMultiWordLabels() {
        val ko = blinkStringsFor(BlinkLocale.KO_KR)
        assertEquals("안개 블루", ko.accentShortName(DshAccent.MIST))
        assertEquals("황혼 퍼플", ko.accentShortName(DshAccent.DUSK))
        assertEquals("대청", ko.accentShortName(DshAccent.DAIQING))
        val en = blinkStringsFor(BlinkLocale.EN_US)
        assertEquals("Mist", en.accentShortName(DshAccent.MIST))
        assertEquals("1 file", en.qdFilesCount(1))
        assertEquals("3 files", en.qdFilesCount(3))
    }
}
