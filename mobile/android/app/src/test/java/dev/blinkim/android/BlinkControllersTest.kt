package dev.blinkim.android

import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.i18n.blinkStringsFor
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.blink_ffi.FfiClipboardContentType
import uniffi.blink_ffi.FfiClipboardItemRecord
import uniffi.blink_ffi.FfiConversationSummary
import uniffi.blink_ffi.FfiConversationType
import uniffi.blink_ffi.FfiDeliveryState
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiMsgType
import uniffi.blink_ffi.FfiQuickDropDirection
import uniffi.blink_ffi.FfiQuickDropReceivePolicy
import uniffi.blink_ffi.FfiQuickDropSessionView
import uniffi.blink_ffi.FfiQuickDropStatus
import uniffi.blink_ffi.FfiTotpAlgorithm
import uniffi.blink_ffi.FfiTotpCodeView
import uniffi.blink_ffi.FfiTrustLevel

class BlinkControllersTest {

    private val strings = blinkStringsFor(BlinkLocale.EN_US)
    private val testScope = CoroutineScope(Dispatchers.Unconfined)

    @Test
    fun devicesControllerPairingQrAndSelfUpgradeLifecycle() {
        val fake = FakeBlinkEngineGateway()
        val peer = sampleDevice(id = 2, name = "MacBook", trust = FfiTrustLevel.UNVERIFIED)
        fake.devices.add(peer)
        val state = MutableStateFlow(BlinkUiState())
        val toasts = mutableListOf<String>()
        var convRefreshes = 0
        val controller = DevicesController(
            scope = testScope,
            uiState = state,
            gatewayProvider = { fake },
            strings = { strings },
            onRefreshConversations = { convRefreshes += 1 },
            onShowToast = { toasts += it },
            ioDispatcher = Dispatchers.Unconfined,
        )

        controller.refreshDevices()
        assertEquals(1, state.value.devices.size)

        controller.startPairing(peer)
        assertEquals("654321", state.value.outgoingPairing?.pin)
        controller.confirmPairing(peer.deviceId, " 654321 ", markAsSelf = true)
        assertEquals(listOf("654321" to true), fake.confirmedPairings)
        controller.dismissPairingDialogs()
        assertNull(state.value.outgoingPairing)
        assertEquals(1, fake.cancelledPairings.size)

        controller.openPairingQr(allowSelf = false)
        assertEquals("blinkim://pair?v=1&id=abc&pin=654321", state.value.pairingQrUri)
        assertFalse(state.value.pairingQrAllowSelf)
        controller.dismissPairingQr()
        assertNull(state.value.pairingQrUri)
        assertEquals(1, fake.cancelledPairingQrCount)

        assertNotNull(controller.pairViaScannedQrUri("https://example.com"))
        assertNull(controller.pairViaScannedQrUri("blinkim://pair?v=1&id=abc&pin=123456"))
        assertEquals(listOf("blinkim://pair?v=1&id=abc&pin=123456"), fake.pairedUris)
        assertEquals(1, convRefreshes)

        controller.requestSelfUpgrade(peer)
        assertEquals("MacBook", state.value.outgoingSelfUpgrade?.nickname)
        state.value = state.value.copy(
            incomingSelfUpgrade = SelfUpgradePrompt(peer.deviceId, peer.shortFingerprint, "MacBook"),
        )
        controller.respondSelfUpgrade(peer.deviceId, accept = false)
        assertNull(state.value.incomingSelfUpgrade)
        assertEquals(listOf(false), fake.selfUpgradeResponses)

        controller.removeDevice(peer.deviceId)
        assertTrue(state.value.devices.isEmpty())
        assertEquals(1, fake.removedDevices.size)
        assertTrue(toasts.isNotEmpty())
    }

    @Test
    fun clipboardControllerRefreshPushCopyAndAutoSync() {
        val fake = FakeBlinkEngineGateway()
        val selfConv = sampleConversation(id = 1, type = FfiConversationType.SELF_CLUSTER, title = "Self")
        val clipHash = byteArrayOf(9, 8, 7)
        fake.clipboardItems.add(
            FfiClipboardItemRecord(
                itemId = byteArrayOf(1),
                blake3Hash = clipHash,
                sourceDevice = byteArrayOf(2),
                sourceFingerprint = "FP2",
                contentType = FfiClipboardContentType.TEXT,
                previewText = "short preview",
                createdAt = 100u,
            ),
        )
        fake.clipboardFullTexts[cacheKey(clipHash)] = "full clipboard body"
        val state = MutableStateFlow(BlinkUiState(conversations = listOf(selfConv)))
        var persistedAuto: Boolean? = null
        val toasts = mutableListOf<String>()
        val controller = ClipboardController(
            scope = testScope,
            uiState = state,
            gatewayProvider = { fake },
            strings = { strings },
            persistAutoClipboardSync = { persistedAuto = it },
            onRefreshMessages = {},
            onRefreshConversations = {},
            onShowToast = { toasts += it },
            ioDispatcher = Dispatchers.Unconfined,
        )

        controller.refreshClipboard()
        assertEquals(1, state.value.clipboardItems.size)

        controller.pushClipboardToActiveChat()
        assertEquals(1, fake.pushedClipboardConvs.size)

        controller.copyClipboardFullText(clipHash, "fallback")
        assertEquals("full clipboard body", fake.writtenClipboardTexts.last())

        controller.copyClipboardFullText(byteArrayOf(4, 4), "fallback text")
        assertEquals("fallback text", fake.writtenClipboardTexts.last())

        controller.setAutoClipboardSync(true)
        assertEquals(true, persistedAuto)
        assertTrue(state.value.autoClipboardSync)
        assertTrue(fake.autoClipboardSyncValue)
        assertTrue(toasts.isNotEmpty())
    }

    @Test
    fun totpControllerPreviewConfirmCopySuppressionBatchImportAndDelete() {
        val fake = FakeBlinkEngineGateway()
        val entryId = byteArrayOf(7, 7, 7)
        fake.totpCodes.add(sampleTotp(id = entryId, issuer = "GitHub", code = "123456"))
        val state = MutableStateFlow(BlinkUiState())
        val callOrder = mutableListOf<String>()
        fake.onSuppressClipboard = { text -> callOrder += "suppress:$text" }
        val toasts = mutableListOf<String>()
        val controller = TotpController(
            scope = testScope,
            uiState = state,
            gatewayProvider = { fake },
            strings = { strings },
            writeSensitiveClipboard = { text -> callOrder += "write:$text" },
            writeUriBytes = { _, _ -> },
            readUriBytes = { ByteArray(0) },
            onShowToast = { toasts += it },
            ioDispatcher = Dispatchers.Unconfined,
            nowEpochSec = { 1700000000L },
        )

        controller.refreshTotpCodes()
        assertEquals(1, state.value.totpCodes.size)
        assertEquals(1700000000L, state.value.totpFetchedAtSec)

        assertNull(controller.previewTotpUri("otpauth://totp/Cloudflare:bob?secret=JBSWY3DPEHPK3PXP"))
        assertEquals("Cloudflare", state.value.totpPendingPreview?.preview?.issuer)
        controller.confirmTotpPreview("Cloudflare", "bob", "work", replaceDuplicate = false)
        assertNull(state.value.totpPendingPreview)
        assertEquals(2, state.value.totpCodes.size)

        controller.copyTotpCode("123456")
        assertEquals(listOf("suppress:123456", "write:123456"), callOrder)

        controller.importTotpBatchText(
            "otpauth://totp/A:u?secret=JBSWY3DPEHPK3PXP\notpauth-migration://offline?data=abc\ninvalid",
        )
        assertEquals(1, fake.importedUriBatches.size)
        assertEquals(1, fake.importedMigrationUris.size)

        controller.toggleTotpMask()
        assertTrue(state.value.totpMasked)

        controller.deleteTotpEntry(entryId)
        assertTrue(state.value.totpCodes.none { it.id.contentEquals(entryId) })
        assertTrue(toasts.isNotEmpty())
    }

    @Test
    fun quickDropControllerRefreshPolicyRespondCancelAndClear() {
        val fake = FakeBlinkEngineGateway()
        val sessionId = byteArrayOf(3, 3, 3)
        fake.quickDropSessions.add(sampleQuickDropSession(sessionId))
        val state = MutableStateFlow(BlinkUiState())
        val controller = QuickDropController(
            scope = testScope,
            uiState = state,
            gatewayProvider = { fake },
            strings = { strings },
            appProvider = { null },
            onOpenToolboxTool = {},
            onShowToast = {},
            ioDispatcher = Dispatchers.Unconfined,
        )

        controller.refreshQuickDrop()
        assertEquals(1, state.value.quickDropSessions.size)

        val targetId = byteArrayOf(9, 9)
        controller.selectQuickDropTarget(targetId)
        assertArrayEquals(targetId, state.value.quickDropTargetDeviceId)

        controller.setQuickDropPolicy(FfiQuickDropReceivePolicy.ALWAYS_ASK)
        assertEquals(FfiQuickDropReceivePolicy.ALWAYS_ASK, state.value.quickDropPolicy)

        controller.respondQuickDrop(sessionId, accept = true)
        assertEquals(listOf(true), fake.quickDropResponses)

        controller.cancelQuickDrop(sessionId)
        assertEquals(1, fake.cancelledQuickDropSessions.size)

        controller.clearQuickDropHistory()
        assertTrue(state.value.quickDropSessions.isEmpty())
    }

    @Test
    fun chatControllerOpenSendPinDeleteCreateGroupDraftAndFilter() {
        val fake = FakeBlinkEngineGateway()
        val selfConv = sampleConversation(id = 1, type = FfiConversationType.SELF_CLUSTER, title = "Self")
        val dmConv = sampleConversation(id = 2, type = FfiConversationType.CHAT, title = "Alice")
        fake.conversations.addAll(listOf(selfConv, dmConv))
        fake.messagesByConv[cacheKey(dmConv.convId)] = mutableListOf(
            sampleMessage(id = 10, convId = dmConv.convId, text = "hello", hlc = 100u),
        )
        val state = MutableStateFlow(BlinkUiState(conversations = fake.conversations.toList()))
        val persistedDrafts = mutableMapOf<String, String?>()
        val controller = ChatController(
            scope = testScope,
            uiState = state,
            gatewayProvider = { fake },
            strings = { strings },
            isForeground = { true },
            persistDraft = { k, v -> persistedDrafts[k] = v },
            readFileLocation = { null },
            cancelNotification = {},
            onRefreshDevices = {},
            onClearTypingConversation = {},
            sendUriToConversation = { _, _, _ -> },
            onShowToast = {},
            elapsedRealtimeMs = { 1000L },
            ioDispatcher = Dispatchers.Unconfined,
        )

        controller.openConversation(dmConv.convId)
        assertArrayEquals(dmConv.convId, state.value.activeConvId)
        assertEquals(1, state.value.messages.size)
        assertEquals(1, fake.markedReadCalls.size)

        val replyMsg = state.value.messages.first()
        controller.setReplyTarget(replyMsg)
        controller.updateDraft(dmConv.convId, "draft text")
        assertEquals("draft text", persistedDrafts[cacheKey(dmConv.convId)])

        controller.sendText("  reply body  ")
        assertNull(state.value.replyTarget)
        assertNull(state.value.drafts[cacheKey(dmConv.convId)])
        assertEquals("reply body", fake.sentTexts.last())
        assertEquals(2, state.value.messages.size)

        controller.setConversationPinned(dmConv.convId, true)
        assertTrue(fake.conversations.first { it.convId.contentEquals(dmConv.convId) }.pinned)

        controller.deleteConversation(selfConv.convId)
        assertTrue(fake.conversations.any { it.convId.contentEquals(selfConv.convId) })

        controller.deleteConversation(dmConv.convId)
        assertFalse(fake.conversations.any { it.convId.contentEquals(dmConv.convId) })
        assertNull(state.value.activeConvId)

        controller.createGroup("Design Team", listOf(byteArrayOf(2)))
        assertTrue(fake.conversations.any { it.title == "Design Team" })

        controller.setChatFilter(ChatFilter.GROUPS)
        assertEquals(ChatFilter.GROUPS, state.value.chatFilter)
    }

    @Test
    fun appBackupControllerValidationExportInspectMergeAndReplace() {
        val fake = FakeBlinkEngineGateway()
        val state = MutableStateFlow(BlinkUiState())
        val toasts = mutableListOf<String>()
        var afterMergeCount = 0
        val tempDir = kotlin.io.path.createTempDirectory("blink-backup-test").toFile()
        try {
            val mainDispatcherCalls = mutableListOf<String>()
            val recordingMain = object : kotlinx.coroutines.CoroutineDispatcher() {
                override fun dispatch(context: kotlin.coroutines.CoroutineContext, block: Runnable) {
                    mainDispatcherCalls += "main"
                    block.run()
                }
            }
            val controller = AppBackupController(
                scope = testScope,
                uiState = state,
                gatewayProvider = { fake },
                strings = { strings },
                dataDirProvider = { tempDir.absolutePath },
                cacheDirProvider = { tempDir },
                copyFromUri = { _, dst -> dst.writeBytes("BLINKBK2".toByteArray()) },
                copyToUri = { _, _ -> },
                resolveDisplayName = { "test.blinkbackup" },
                onAfterMerge = { afterMergeCount += 1 },
                onShowToast = { toasts += it },
                ioDispatcher = Dispatchers.Unconfined,
                mainDispatcher = recordingMain,
            )

            // UniFFI error cleanup strips raw reason= wrapper
            assertEquals(
                "wrong passphrase",
                formatAppBackupError(RuntimeException("reason=Crypto: wrong passphrase"), "fallback"),
            )
            assertEquals("fallback", formatAppBackupError(RuntimeException("   "), "fallback"))

            // Passphrase rules (trim + Unicode codepoint count >= 8)
            assertEquals(AppBackupPassphraseError.TOO_SHORT, validateAppBackupPassphrase("  1234567  "))
            assertEquals(AppBackupPassphraseError.MISMATCH, validateAppBackupPassphrase("12345678", "87654321"))
            assertNull(validateAppBackupPassphrase("12345678", "12345678"))
            assertNull(validateAppBackupPassphrase("你好世界一二三四"))

            // Export validation rejects short passphrase
            controller.exportBackupWith("short", true, true, true) {}
            assertTrue(fake.exportedBackupPaths.isEmpty())

            // Export succeeds and cleans temp file
            controller.exportBackupWith("correct-passphrase", true, true, true) {}
            assertEquals(1, fake.exportedBackupPaths.size)
            assertFalse(java.io.File(fake.exportedBackupPaths.first()).exists())

            // Wrong passphrase on inspect keeps selected file so retryInspect works without re-picking
            fake.inspectBackupError = RuntimeException("reason=wrong password")
            controller.inspectBackupWith(
                passphrase = "wrong-passphrase",
                displayName = { "test.blinkbackup" },
                readIn = { dst -> dst.writeBytes("BLINKBK2".toByteArray()) },
            )
            assertNull(state.value.appBackupSummary)
            assertEquals("test.blinkbackup", state.value.appBackupSelectedName)
            assertEquals("wrong password", toasts.last())
            fake.inspectBackupError = null
            controller.retryInspect("correct-passphrase")
            assertEquals(42u, state.value.appBackupSummary?.messageCount)
            assertEquals("test.blinkbackup", state.value.appBackupSelectedName)
            controller.clearInspection()

            controller.inspectBackupWith(
                passphrase = "correct-passphrase",
                displayName = { "test.blinkbackup" },
                readIn = { dst -> dst.writeBytes("BLINKBK2".toByteArray()) },
            )
            assertEquals(42u, state.value.appBackupSummary?.messageCount)
            assertEquals("test.blinkbackup", state.value.appBackupSelectedName)
            var mergeSuccessCalled = false
            controller.mergeInspected("correct-passphrase") { mergeSuccessCalled = true }
            assertTrue(mergeSuccessCalled)
            assertTrue(mainDispatcherCalls.isNotEmpty())
            assertEquals(1, fake.mergedBackupPaths.size)
            assertEquals(1, afterMergeCount)
            assertNull(state.value.appBackupSummary)
            assertFalse(state.value.appBackupRestartRequired)

            // ReplaceIdentity pre-validates BEFORE shutdown(): wrong passphrase must NOT shut down
            controller.inspectBackupWith(
                passphrase = "correct-passphrase",
                displayName = { "test.blinkbackup" },
                readIn = { dst -> dst.writeBytes("BLINKBK2".toByteArray()) },
            )
            fake.inspectBackupError = RuntimeException("reason=bad passphrase")
            controller.replaceIdentityWithInspected("wrong-passphrase")
            assertEquals(0, fake.shutdownCallCount)
            assertTrue(fake.replacedIdentityCalls.isEmpty())
            assertEquals("bad passphrase", toasts.last())
            fake.inspectBackupError = null

            // ReplaceIdentity rejects archive without identity WITHOUT shutting down
            fake.inspectIncludesIdentity = false
            controller.replaceIdentityWithInspected("correct-passphrase")
            assertEquals(0, fake.shutdownCallCount)
            assertTrue(fake.replacedIdentityCalls.isEmpty())
            fake.inspectIncludesIdentity = true

            // Inspect + valid ReplaceIdentity calls shutdown() after pre-validation and sets restartRequired
            var replaceSuccessCalled = false
            controller.replaceIdentityWithInspected("correct-passphrase") { replaceSuccessCalled = true }
            assertTrue(replaceSuccessCalled)
            assertEquals(1, fake.shutdownCallCount)
            assertEquals(1, fake.replacedIdentityCalls.size)
            assertTrue(state.value.appBackupRestartRequired)
            assertTrue(toasts.isNotEmpty())
        } finally {
            tempDir.deleteRecursively()
        }
    }

    private fun sampleDevice(id: Byte, name: String, trust: FfiTrustLevel) = FfiDeviceInfo(
        deviceId = byteArrayOf(id, id, id, id),
        directChatId = byteArrayOf(id),
        shortFingerprint = "FP-$id",
        nickname = name,
        trustLevel = trust,
        osName = "macos",
        lastIp = "192.168.1.10",
        port = 4433u,
        online = true,
    )

    private fun sampleConversation(id: Byte, type: FfiConversationType, title: String) = FfiConversationSummary(
        convId = byteArrayOf(id, id),
        convType = type,
        title = title,
        currentEpoch = 1u,
        pinned = false,
        unreadCount = 0u,
        lastMsgHlc = 100u,
        lastPreview = null,
    )

    private fun sampleMessage(id: Byte, convId: ByteArray, text: String, hlc: ULong) = FfiMessageView(
        msgId = byteArrayOf(id, id),
        convId = convId,
        senderId = byteArrayOf(1),
        senderFingerprint = "FP1",
        hlcTs = hlc,
        msgType = FfiMsgType.TEXT,
        replyToId = null,
        plainText = text,
        state = FfiDeliveryState.SENT,
        isRecalled = false,
        reactionsSummary = emptyList(),
        image = null,
        file = null,
    )

    private fun sampleTotp(id: ByteArray, issuer: String, code: String) = FfiTotpCodeView(
        id = id,
        issuer = issuer,
        account = "user@example.com",
        note = "",
        algorithm = FfiTotpAlgorithm.SHA1,
        digits = 6u,
        period = 30u,
        pinned = false,
        sortOrder = 0,
        code = code,
        nextCode = "654321",
        remainingSecs = 20u,
    )

    private fun sampleQuickDropSession(sessionId: ByteArray) = FfiQuickDropSessionView(
        sessionId = sessionId,
        peerId = byteArrayOf(2),
        peerName = "Mac",
        peerTrust = FfiTrustLevel.SELF_CLUSTER,
        direction = FfiQuickDropDirection.RECEIVING,
        status = FfiQuickDropStatus.PENDING_OFFER,
        files = emptyList(),
        totalBytes = 1024u,
        transferredBytes = 0u,
        completedFiles = 0u,
        saveDir = null,
        savedPaths = emptyList(),
        error = null,
        createdAtMs = 0u,
        updatedAtMs = 0u,
    )
}
