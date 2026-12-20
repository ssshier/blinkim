package dev.blinkim.android

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.blink_ffi.FfiMsgType

class BlinkNotificationsTest {

    @Test
    fun decideMessageAlertIgnoresSelfSystemAndRecalled() {
        assertEquals(
            MessageAlertAction.NONE,
            decideMessageAlert(isSelf = true, isSystem = false, isRecalled = false, isForeground = false, isActiveConversation = false),
        )
        assertEquals(
            MessageAlertAction.NONE,
            decideMessageAlert(isSelf = false, isSystem = true, isRecalled = false, isForeground = false, isActiveConversation = false),
        )
        assertEquals(
            MessageAlertAction.NONE,
            decideMessageAlert(isSelf = false, isSystem = false, isRecalled = true, isForeground = false, isActiveConversation = false),
        )
    }

    @Test
    fun decideMessageAlertSeparatesForegroundAndBackground() {
        assertEquals(
            MessageAlertAction.MARK_READ_ONLY,
            decideMessageAlert(isSelf = false, isSystem = false, isRecalled = false, isForeground = true, isActiveConversation = true),
        )
        assertEquals(
            MessageAlertAction.IN_APP_BANNER,
            decideMessageAlert(isSelf = false, isSystem = false, isRecalled = false, isForeground = true, isActiveConversation = false),
        )
        assertEquals(
            MessageAlertAction.SYSTEM_NOTIFICATION,
            decideMessageAlert(isSelf = false, isSystem = false, isRecalled = false, isForeground = false, isActiveConversation = true),
        )
        assertEquals(
            MessageAlertAction.SYSTEM_NOTIFICATION,
            decideMessageAlert(isSelf = false, isSystem = false, isRecalled = false, isForeground = false, isActiveConversation = false),
        )
    }

    @Test
    fun formatBadgeCountHandlesBounds() {
        assertEquals("", formatBadgeCount(0))
        assertEquals("", formatBadgeCount(-3))
        assertEquals("1", formatBadgeCount(1))
        assertEquals("9", formatBadgeCount(9))
        assertEquals("42", formatBadgeCount(42))
        assertEquals("99", formatBadgeCount(99))
        assertEquals("99+", formatBadgeCount(100))
        assertEquals("99+", formatBadgeCount(999))
    }

    @Test
    fun decodeHexBytesRoundTripsAndRejectsInvalid() {
        val raw = byteArrayOf(0x00, 0x0a, 0x7f, 0x80.toByte(), 0xff.toByte())
        val hex = raw.toHexPrefix(raw.size)
        assertArrayEquals(raw, decodeHexBytes(hex))
        assertArrayEquals(raw, decodeHexBytes("  ${hex.uppercase()}  "))
        assertNull(decodeHexBytes(null))
        assertNull(decodeHexBytes(""))
        assertNull(decodeHexBytes("abc"))
        assertNull(decodeHexBytes("zzzz"))
    }

    @Test
    fun formatNotificationPreviewUsesTextOrFallback() {
        assertEquals(
            "hello world",
            formatNotificationPreview("  hello\n   world  ", FfiMsgType.TEXT, null, "[Image]", "[File]", "[Clipboard]", "New"),
        )
        assertEquals(
            "[Image] cat.png",
            formatNotificationPreview("", FfiMsgType.IMAGE, "cat.png", "[Image]", "[File]", "[Clipboard]", "New"),
        )
        assertEquals(
            "[File]",
            formatNotificationPreview(" ", FfiMsgType.FILE, null, "[Image]", "[File]", "[Clipboard]", "New"),
        )
        assertEquals(
            "[Clipboard]",
            formatNotificationPreview("", FfiMsgType.CLIPBOARD, null, "[Image]", "[File]", "[Clipboard]", "New"),
        )
        val long = "a".repeat(150)
        val preview = formatNotificationPreview(long, FfiMsgType.TEXT, null, "[Image]", "[File]", "[Clipboard]", "New")
        assertEquals(120, preview.length)
        assertTrue(preview.endsWith("…"))
    }

    @Test
    fun notificationIdIsPositiveAndStable() {
        val a = ByteArray(32) { it.toByte() }
        val b = ByteArray(32) { (it + 1).toByte() }
        assertTrue(notificationIdFor(a) > 0)
        assertEquals(notificationIdFor(a), notificationIdFor(a.copyOf()))
        assertNotEquals(notificationIdFor(a), notificationIdFor(b))
    }
}
