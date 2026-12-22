package dev.blinkim.android

import dev.blinkim.android.ui.components.encodeQrMatrix
import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.theme.DshAccent
import dev.blinkim.android.ui.theme.ThemeMode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.blink_ffi.FfiQuickDropDirection
import uniffi.blink_ffi.FfiQuickDropStatus
import uniffi.blink_ffi.FfiTrustLevel

class BlinkViewModelHelpersTest {

    @Test
    fun parseStoredEnumRestoresValidAndFallsBack() {
        assertEquals(ThemeMode.DARK, parseStoredEnum("DARK", enumValues(), ThemeMode.SYSTEM))
        assertEquals(ThemeMode.SYSTEM, parseStoredEnum(null, enumValues(), ThemeMode.SYSTEM))
        assertEquals(ThemeMode.SYSTEM, parseStoredEnum("", enumValues(), ThemeMode.SYSTEM))
        assertEquals(ThemeMode.SYSTEM, parseStoredEnum("UNKNOWN", enumValues(), ThemeMode.SYSTEM))
        assertEquals(DshAccent.MIST, parseStoredEnum("nope", enumValues(), DshAccent.MIST))
        assertEquals(BlinkLocale.EN_US, parseStoredEnum("EN_US", enumValues(), BlinkLocale.ZH_CN))
    }

    @Test
    fun normalizeDraftTextDropsBlankAndPreservesText() {
        assertNull(normalizeDraftText(""))
        assertNull(normalizeDraftText("   \n\t  "))
        assertEquals("hello ", normalizeDraftText("hello "))
        assertEquals("  line1\nline2", normalizeDraftText("  line1\nline2"))
    }

    @Test
    fun computeCoalesceDelayIsZeroWhenIdleAndWaitsRemainingWindowInBurst() {
        assertEquals(0L, computeCoalesceDelayMs(nowMs = 100L, lastFlushMs = Long.MIN_VALUE))
        assertEquals(65L, computeCoalesceDelayMs(nowMs = 115L, lastFlushMs = 100L, windowMs = 80L))
        assertEquals(80L, computeCoalesceDelayMs(nowMs = 100L, lastFlushMs = 100L, windowMs = 80L))
        assertEquals(1L, computeCoalesceDelayMs(nowMs = 179L, lastFlushMs = 100L, windowMs = 80L))
        assertEquals(0L, computeCoalesceDelayMs(nowMs = 180L, lastFlushMs = 100L, windowMs = 80L))
        assertEquals(0L, computeCoalesceDelayMs(nowMs = 500L, lastFlushMs = 100L, windowMs = 80L))
        // Clock jump backwards never yields a negative delay.
        assertEquals(0L, computeCoalesceDelayMs(nowMs = 50L, lastFlushMs = 100L, windowMs = 80L))
    }

    @Test
    fun eventRefreshBatchDeduplicatesConversationsAndKeepsLatestSystemNotifications() {
        val batch = EventRefreshBatch<String>()
        assertTrue(batch.isEmpty)

        val a = byteArrayOf(1)
        val b = byteArrayOf(2)
        batch.markConversationTouched("a", a)
        batch.markConversationTouched("a", a)
        batch.markConversationTouched("b", b)
        batch.markConversationsDirty()
        batch.markClipboardDirty()
        batch.recordIncomingMessage("a", "a1")
        batch.recordIncomingMessage("b", "b1")
        batch.recordIncomingMessage("a", "a2")

        assertFalse(batch.isEmpty)
        assertEquals(setOf("a", "b"), batch.touchedConversations.keys)
        assertTrue(batch.refreshConversations)
        assertTrue(batch.refreshClipboard)

        val alerts = batch.resolveAlertsToDispatch { MessageAlertAction.SYSTEM_NOTIFICATION }
        assertEquals(
            listOf(
                PendingMessageAlert("b", MessageAlertAction.SYSTEM_NOTIFICATION, "b1"),
                PendingMessageAlert("a", MessageAlertAction.SYSTEM_NOTIFICATION, "a2"),
            ),
            alerts,
        )
    }

    @Test
    fun eventRefreshBatchCollapsesForegroundBannersToNewestAndSkipsActive() {
        val batch = EventRefreshBatch<String>()
        batch.recordIncomingMessage("a", "a1")
        batch.recordIncomingMessage("b", "b1")
        batch.recordIncomingMessage("a", "a2")
        batch.recordIncomingMessage("active", "ignored")

        val alerts = batch.resolveAlertsToDispatch { key ->
            if (key == "active") MessageAlertAction.MARK_READ_ONLY else MessageAlertAction.IN_APP_BANNER
        }
        assertEquals(
            listOf(PendingMessageAlert("a", MessageAlertAction.IN_APP_BANNER, "a2")),
            alerts,
        )
    }

    @Test
    fun normalizeShareTextCombinesSubjectAndBodyWithoutDuplicates() {
        assertNull(normalizeShareText(null, null))
        assertNull(normalizeShareText("   ", "  "))
        assertEquals("Only subject", normalizeShareText(null, " Only subject "))
        assertEquals("Only body", normalizeShareText(" Only body ", null))
        assertEquals("Title\nBody text", normalizeShareText("Body text", "Title"))
        assertEquals("Title already here", normalizeShareText("Title already here", "Title"))
    }

    @Test
    fun findMatchingMessageIndicesMatchesCaseInsensitively() {
        val messages = listOf("Hello World", "", "blinkim LAN chat", "HELLO again")
        assertEquals(emptyList<Int>(), findMatchingMessageIndices(messages, "   "))
        assertEquals(listOf(0, 3), findMatchingMessageIndices(messages, " hello "))
        assertEquals(listOf(2), findMatchingMessageIndices(messages, "lan"))
        assertEquals(emptyList<Int>(), findMatchingMessageIndices(messages, "missing"))
    }

    @Test
    fun preferenceKeysStayStable() {
        assertEquals("keep_alive_enabled", KEY_KEEP_ALIVE)
        assertEquals("auto_clipboard_sync", KEY_AUTO_CLIPBOARD_SYNC)
    }

    @Test
    fun paginationHelpersSliceNewestPageAndPreserveOrderWithoutDuplicates() {
        val full = (1..101).toList()
        val page = sliceNewestPage(full, MESSAGE_PAGE_SIZE)
        assertEquals(MESSAGE_PAGE_SIZE, page.items.size)
        assertEquals(2, page.items.first())
        assertEquals(101, page.items.last())
        assertTrue(page.hasMore)

        val exact = sliceNewestPage((1..100).toList(), MESSAGE_PAGE_SIZE)
        assertEquals(100, exact.items.size)
        assertEquals(false, exact.hasMore)

        assertEquals(MESSAGE_PAGE_SIZE, computeRefreshMessageLimit(0))
        assertEquals(250, computeRefreshMessageLimit(250))
        assertEquals(MAX_LOADED_MESSAGES, computeRefreshMessageLimit(5000))

        val merged = prependOlderMessages(listOf(1, 2, 3), listOf(3, 4, 5)) { it }
        assertEquals(listOf(1, 2, 3, 4, 5), merged)
        assertEquals(1024L * 1024L, TRANSFER_CHUNK_BYTES)
    }

    @Test
    fun pairingQrUriDetectionMatchesSchemeCaseInsensitively() {
        assertTrue(isPairingQrUri("blinkim://pair?v=1&id=abc&addr=192.168.1.2:45800&pin=123456"))
        assertTrue(isPairingQrUri("  BLINKIM://PAIR?v=1  "))
        assertFalse(isPairingQrUri("192.168.1.2:45800"))
        assertFalse(isPairingQrUri("otpauth://totp/GitHub:alice?secret=JBSWY3DPEHPK3PXP"))
        assertFalse(isPairingQrUri(""))
    }

    @Test
    fun parseTotpBatchInputSeparatesOtpauthMigrationsAndInvalidLines() {
        val raw = """
            # exported uris
            otpauth://totp/GitHub:alice?secret=JBSWY3DPEHPK3PXP
            
            otpauth-migration://offline?data=abc123
            OTPAUTH://totp/Cloudflare:bob?secret=GEZDGNBVGY3TQOJQ
            not-a-valid-line
        """.trimIndent()
        val parsed = parseTotpBatchInput(raw)
        assertFalse(parsed.isEmpty)
        assertEquals(2, parsed.otpauthUris.size)
        assertEquals(1, parsed.migrationUris.size)
        assertEquals(1, parsed.invalidCount)
        assertTrue(parseTotpBatchInput("   \n# comment only\n").isEmpty)
    }

    @Test
    fun validateBackupPassphraseChecksLengthAndConfirmation() {
        assertEquals(BackupPassphraseError.TOO_SHORT, validateBackupPassphrase("1234567", "1234567"))
        assertEquals(BackupPassphraseError.MISMATCH, validateBackupPassphrase("strongpass", "otherpass"))
        assertNull(validateBackupPassphrase("strongpass", "strongpass"))
    }

    @Test
    fun encodeQrMatrixGeneratesValidSquareMatrixAndRejectsBlank() {
        assertNull(encodeQrMatrix(""))
        assertNull(encodeQrMatrix("   "))
        val matrix = encodeQrMatrix("blinkim://pair?v=1&id=0123456789abcdef&addr=192.168.1.10:45800&pin=654321")
        assertNotNull(matrix)
        assertTrue(matrix!!.size >= 21)
        assertEquals(matrix.size * matrix.size, matrix.modules.size)
        assertTrue(matrix.modules.any { it })
        assertTrue(matrix.modules.any { !it })
    }

    @Test
    fun sortQuickDropOnlinePeersPinsSelfClusterAndFiltersOfflineAndSelf() {
        val selfId = byteArrayOf(1, 1, 1, 1)
        fun dev(id: Byte, name: String, trust: FfiTrustLevel, online: Boolean) = uniffi.blink_ffi.FfiDeviceInfo(
            deviceId = byteArrayOf(id, id, id, id),
            directChatId = byteArrayOf(id),
            shortFingerprint = "FP$id",
            nickname = name,
            trustLevel = trust,
            osName = "macos",
            lastIp = "192.168.1.10",
            port = 4433u,
            online = online,
        )
        val sorted = sortQuickDropOnlinePeers(
            listOf(
                dev(1, "Me", FfiTrustLevel.SELF_CLUSTER, true),
                dev(2, "Guest", FfiTrustLevel.UNVERIFIED, true),
                dev(3, "OfflineSelf", FfiTrustLevel.SELF_CLUSTER, false),
                dev(4, "Friend", FfiTrustLevel.VERIFIED, true),
                dev(5, "MyMac", FfiTrustLevel.SELF_CLUSTER, true),
            ),
            selfId,
        )
        assertEquals(listOf("MyMac", "Friend", "Guest"), sorted.map { it.nickname })
    }

    @Test
    fun summarizeQuickDropFilesHandlesEmptySingleAndMultiple() {
        fun file(path: String) = uniffi.blink_ffi.FfiQuickDropFileMeta(
            transferId = ByteArray(32),
            relativePath = path,
            sizeBytes = 1024u,
            mimeType = "application/octet-stream",
            totalChunks = 1u,
            blake3Verified = true,
        )
        fun session(files: List<uniffi.blink_ffi.FfiQuickDropFileMeta>) = uniffi.blink_ffi.FfiQuickDropSessionView(
            sessionId = ByteArray(16),
            peerId = ByteArray(32),
            peerName = "Mac",
            peerTrust = FfiTrustLevel.SELF_CLUSTER,
            direction = FfiQuickDropDirection.SENDING,
            status = FfiQuickDropStatus.TRANSFERRING,
            files = files,
            totalBytes = 1024u,
            transferredBytes = 0u,
            completedFiles = 0u,
            saveDir = null,
            savedPaths = emptyList(),
            error = null,
            createdAtMs = 0u,
            updatedAtMs = 0u,
        )
        assertEquals("", summarizeQuickDropFiles(session(emptyList()), "0 个文件"))
        assertEquals("a.pdf", summarizeQuickDropFiles(session(listOf(file("a.pdf"))), "1 个文件"))
        assertEquals("a.pdf · 2 个文件", summarizeQuickDropFiles(session(listOf(file("a.pdf"), file("b.png"))), "2 个文件"))
    }

    @Test
    fun formatFriendlyClipboardErrorStripsUniFfiReasonAndLocalizesEmpty() {
        val zh = dev.blinkim.android.ui.i18n.blinkStringsFor(dev.blinkim.android.ui.i18n.BlinkLocale.ZH_CN)
        val en = dev.blinkim.android.ui.i18n.blinkStringsFor(dev.blinkim.android.ui.i18n.BlinkLocale.EN_US)
        assertEquals(
            zh.toastClipEmpty,
            formatFriendlyClipboardError("reason=clipboard error: clipboard is empty", zh, "fallback"),
        )
        assertEquals(
            en.toastClipEmpty,
            formatFriendlyClipboardError("reason=clipboard is empty", en, "fallback"),
        )
        assertEquals(
            "permission denied",
            formatFriendlyClipboardError("reason=clipboard error: permission denied", en, "fallback"),
        )
        assertEquals("fallback", formatFriendlyClipboardError("  ", en, "fallback"))
    }

    @Test
    fun isQuickDropShareComponentDetectsQuickDropAliasOnly() {
        assertTrue(isQuickDropShareComponent("dev.blinkim.android.QuickDropShareActivity"))
        assertFalse(isQuickDropShareComponent("dev.blinkim.android.MainActivity"))
        assertFalse(isQuickDropShareComponent(null))
        assertFalse(isQuickDropShareComponent(""))
    }
}
