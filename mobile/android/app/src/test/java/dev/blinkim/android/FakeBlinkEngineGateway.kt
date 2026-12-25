package dev.blinkim.android

import uniffi.blink_ffi.FfiAppLifecycleState
import uniffi.blink_ffi.FfiBlinkEventListener
import uniffi.blink_ffi.FfiBlobGcReport
import uniffi.blink_ffi.FfiBlobRecord
import uniffi.blink_ffi.FfiBlobStorageStats
import uniffi.blink_ffi.FfiClipboardItemRecord
import uniffi.blink_ffi.FfiConversationSummary
import uniffi.blink_ffi.FfiConversationType
import uniffi.blink_ffi.FfiDeliveryState
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiMsgType
import uniffi.blink_ffi.FfiPendingUpdate
import uniffi.blink_ffi.FfiQuickDropReceivePolicy
import uniffi.blink_ffi.FfiQuickDropSessionView
import uniffi.blink_ffi.FfiSearchHit
import uniffi.blink_ffi.FfiTotpAlgorithm
import uniffi.blink_ffi.FfiTotpCodeView
import uniffi.blink_ffi.FfiTotpImportReport
import uniffi.blink_ffi.FfiTotpParsedPreview
import uniffi.blink_ffi.FfiUpdatePlatform
import uniffi.blink_ffi.FfiUpdateStatusSnapshot

internal class FakeBlinkEngineGateway : BlinkEngineGateway {
    val devices = mutableListOf<FfiDeviceInfo>()
    val conversations = mutableListOf<FfiConversationSummary>()
    val messagesByConv = mutableMapOf<String, MutableList<FfiMessageView>>()
    val clipboardItems = mutableListOf<FfiClipboardItemRecord>()
    val clipboardFullTexts = mutableMapOf<String, String>()
    val totpCodes = mutableListOf<FfiTotpCodeView>()
    val quickDropSessions = mutableListOf<FfiQuickDropSessionView>()
    var quickDropPolicy = FfiQuickDropReceivePolicy.AUTO_ACCEPT_SELF
    var autoClipboardSyncValue = false

    val confirmedPairings = mutableListOf<Pair<String, Boolean>>()
    val cancelledPairings = mutableListOf<ByteArray>()
    var cancelledPairingQrCount = 0
    val pairedUris = mutableListOf<String>()
    val removedDevices = mutableListOf<ByteArray>()
    val selfUpgradeResponses = mutableListOf<Boolean>()
    val pushedClipboardConvs = mutableListOf<ByteArray>()
    val writtenClipboardTexts = mutableListOf<String>()
    val importedUriBatches = mutableListOf<List<String>>()
    val importedMigrationUris = mutableListOf<String>()
    val quickDropResponses = mutableListOf<Boolean>()
    val cancelledQuickDropSessions = mutableListOf<ByteArray>()
    val markedReadCalls = mutableListOf<ULong>()
    val sentTexts = mutableListOf<String>()
    var onSuppressClipboard: ((String) -> Unit)? = null

    override fun deviceName(): String = "TestAndroid"
    override fun setDeviceName(name: String?): String = name ?: "TestAndroid"
    override fun selfDeviceId(): ByteArray = byteArrayOf(1, 1, 1, 1)
    override fun selfFingerprint(): String = "SELF-FP"
    override fun localPort(): UShort = 4433u
    override fun autoClipboardSync(): Boolean = autoClipboardSyncValue
    override fun setAutoClipboardSync(enabled: Boolean) { autoClipboardSyncValue = enabled }
    override fun subscribeEvents(listener: FfiBlinkEventListener) {}
    override fun onNetworkChanged() {}
    override fun onAppLifecycle(state: FfiAppLifecycleState) {}
    override fun shutdown() { shutdownCallCount += 1 }

    override fun listConversations(): List<FfiConversationSummary> = conversations.toList()
    override fun listMessages(convId: ByteArray, beforeHlc: ULong?, limit: UInt): List<FfiMessageView> =
        messagesByConv[cacheKey(convId)].orEmpty().toList()
    override fun markRead(convId: ByteArray, upToHlc: ULong) { markedReadCalls += upToHlc }
    override fun setConversationPinned(convId: ByteArray, pinned: Boolean): FfiConversationSummary {
        val idx = conversations.indexOfFirst { it.convId.contentEquals(convId) }
        val updated = conversations[idx].copy(pinned = pinned)
        conversations[idx] = updated
        return updated
    }
    override fun deleteConversation(convId: ByteArray) {
        conversations.removeAll { it.convId.contentEquals(convId) }
    }
    override fun openDirectChat(peerDeviceId: ByteArray): FfiConversationSummary = conversations.first()
    override fun createGroup(title: String, memberIds: List<ByteArray>): FfiConversationSummary {
        val created = FfiConversationSummary(
            convId = byteArrayOf(9, 9),
            convType = FfiConversationType.GROUP,
            title = title,
            currentEpoch = 1u,
            pinned = false,
            unreadCount = 0u,
            lastMsgHlc = 200u,
            lastPreview = null,
        )
        conversations += created
        return created
    }
    override fun listConversationMembers(convId: ByteArray): List<ByteArray> = emptyList()
    override fun inviteToGroup(convId: ByteArray, memberIds: List<ByteArray>): List<ByteArray> = memberIds
    override fun removeGroupMember(convId: ByteArray, targetId: ByteArray): List<ByteArray> = emptyList()
    override fun rotateGroupKey(convId: ByteArray): ULong = 2u
    override fun leaveGroup(convId: ByteArray) { deleteConversation(convId) }
    override fun forwardMessage(msgId: ByteArray, targetConvId: ByteArray): FfiMessageView =
        sendText(targetConvId, "forwarded", null, emptyList())
    override fun sendTyping(convId: ByteArray, isTyping: Boolean) {}
    override fun sendText(
        convId: ByteArray,
        text: String,
        replyTo: ByteArray?,
        mentions: List<ByteArray>,
    ): FfiMessageView {
        sentTexts += text
        val msg = FfiMessageView(
            msgId = byteArrayOf((sentTexts.size + 20).toByte()),
            convId = convId,
            senderId = selfDeviceId(),
            senderFingerprint = selfFingerprint(),
            hlcTs = (200 + sentTexts.size).toULong(),
            msgType = FfiMsgType.TEXT,
            replyToId = replyTo,
            plainText = text,
            state = FfiDeliveryState.SENT,
            isRecalled = false,
            reactionsSummary = emptyList(),
            image = null,
            file = null,
        )
        messagesByConv.getOrPut(cacheKey(convId)) { mutableListOf() }.add(msg)
        return msg
    }
    override fun sendFile(convId: ByteArray, filePath: String): FfiMessageView =
        sendText(convId, filePath, null, emptyList())
    override fun findBlob(hash: ByteArray): FfiBlobRecord? = null
    override fun requestMessageDownload(msgId: ByteArray) {}
    override fun cancelDownload(blake3Hash: ByteArray, keepPartial: Boolean): Boolean = true
    override fun blobStorageStats(): FfiBlobStorageStats = FfiBlobStorageStats(0u, 0u, 0u, 0u, 0u, 0u, 0u)
    override fun runBlobGc(maxManagedBytes: ULong, minOrphanAgeSecs: ULong): FfiBlobGcReport =
        FfiBlobGcReport(0u, 0u, 0u, 0u, 0u)
    override fun addReaction(msgId: ByteArray, emoji: String) {}
    override fun recallMessage(msgId: ByteArray) {}
    override fun searchMessages(query: String, limit: UInt): List<FfiSearchHit> = emptyList()

    override fun listDiscoveredDevices(): List<FfiDeviceInfo> = devices.toList()
    override fun connectManualAddress(ipPort: String) {}
    override fun createPairingQr(addrOverride: String?, allowSelf: Boolean): String =
        "blinkim://pair?v=1&id=abc&pin=654321"
    override fun cancelPairingQr() { cancelledPairingQrCount += 1 }
    override fun connectAndPairViaUri(uri: String, markAsSelf: Boolean): ByteArray {
        pairedUris += uri
        return byteArrayOf(5, 5)
    }
    override fun removeDevice(deviceId: ByteArray) {
        removedDevices += deviceId
        devices.removeAll { it.deviceId.contentEquals(deviceId) }
    }
    override fun startPairing(deviceId: ByteArray): String = "654321"
    override fun confirmPairing(deviceId: ByteArray, pin: String, markAsSelf: Boolean) {
        confirmedPairings += pin to markAsSelf
    }
    override fun cancelPairing(deviceId: ByteArray) { cancelledPairings += deviceId }
    override fun requestSelfUpgrade(deviceId: ByteArray) {}
    override fun respondSelfUpgrade(deviceId: ByteArray, accept: Boolean) { selfUpgradeResponses += accept }
    override fun cancelSelfUpgrade(deviceId: ByteArray) {}

    override fun listClipboardItems(limit: UInt): List<FfiClipboardItemRecord> = clipboardItems.toList()
    override fun pushClipboard(convId: ByteArray): FfiMessageView {
        pushedClipboardConvs += convId
        return sendText(convId, "clip", null, emptyList())
    }
    override fun writeClipboardText(text: String) { writtenClipboardTexts += text }
    override fun readClipboardFullText(hash: ByteArray): String? = clipboardFullTexts[cacheKey(hash)]
    override fun suppressClipboardSyncText(text: String) { onSuppressClipboard?.invoke(text) }

    override fun listQuickDropSessions(): List<FfiQuickDropSessionView> = quickDropSessions.toList()
    override fun quickDropReceivePolicy(): FfiQuickDropReceivePolicy = quickDropPolicy
    override fun setQuickDropReceivePolicy(policy: FfiQuickDropReceivePolicy) { quickDropPolicy = policy }
    override fun sendQuickDrop(targetDeviceId: ByteArray, paths: List<String>): FfiQuickDropSessionView =
        quickDropSessions.first()
    override fun respondQuickDrop(sessionId: ByteArray, accept: Boolean, saveDir: String?): FfiQuickDropSessionView {
        quickDropResponses += accept
        return quickDropSessions.first()
    }
    override fun cancelQuickDrop(sessionId: ByteArray) { cancelledQuickDropSessions += sessionId }
    override fun clearQuickDropHistory() { quickDropSessions.clear() }

    override fun listTotpCodes(nowSecs: ULong): List<FfiTotpCodeView> = totpCodes.toList()
    override fun previewTotpUri(uri: String, nowSecs: ULong): FfiTotpParsedPreview = FfiTotpParsedPreview(
        issuer = "Cloudflare",
        account = "bob",
        algorithm = FfiTotpAlgorithm.SHA1,
        digits = 6u,
        period = 30u,
        currentCode = "999999",
        remainingSecs = 25u,
        duplicateEntryId = null,
        duplicateLabel = null,
    )
    override fun addTotpFromUri(
        uri: String,
        issuerOverride: String?,
        accountOverride: String?,
        note: String,
    ): FfiTotpCodeView {
        val added = FfiTotpCodeView(
            id = byteArrayOf((totpCodes.size + 10).toByte()),
            issuer = issuerOverride ?: "Cloudflare",
            account = accountOverride ?: "bob",
            note = note,
            algorithm = FfiTotpAlgorithm.SHA1,
            digits = 6u,
            period = 30u,
            pinned = false,
            sortOrder = totpCodes.size,
            code = "999999",
            nextCode = "111111",
            remainingSecs = 25u,
        )
        totpCodes += added
        return added
    }
    override fun addTotpManual(
        issuer: String,
        account: String,
        secretBase32: String,
        algorithm: FfiTotpAlgorithm,
        digits: UByte,
        period: UInt,
        note: String,
    ): FfiTotpCodeView = addTotpFromUri("otpauth://totp/$issuer:$account", issuer, account, note)
    override fun updateTotpEntry(
        id: ByteArray,
        issuer: String,
        account: String,
        note: String,
        pinned: Boolean,
    ): FfiTotpCodeView = totpCodes.first()
    override fun deleteTotpEntry(id: ByteArray) { totpCodes.removeAll { it.id.contentEquals(id) } }
    override fun syncTotpVaultNow() {}
    override fun importTotpUris(uris: List<String>): FfiTotpImportReport {
        importedUriBatches += uris
        return FfiTotpImportReport(uris.size.toUInt(), 0u, 0u, false)
    }
    override fun importGoogleAuthenticatorMigration(uri: String): FfiTotpImportReport {
        importedMigrationUris += uri
        return FfiTotpImportReport(1u, 0u, 0u, false)
    }
    override fun exportTotpUris(): List<String> = emptyList()

    var shutdownCallCount = 0
    var inspectBackupError: Throwable? = null
    var inspectIncludesIdentity: Boolean = true
    val exportedBackupPaths = mutableListOf<String>()
    val inspectedBackupPaths = mutableListOf<String>()
    val mergedBackupPaths = mutableListOf<String>()
    val replacedIdentityCalls = mutableListOf<Triple<String, String, String>>()

    override fun exportAppBackupToFile(
        outputPath: String,
        passphrase: String,
        options: uniffi.blink_ffi.FfiAppBackupOptions,
    ): uniffi.blink_ffi.FfiAppBackupSummary {
        exportedBackupPaths += outputPath
        java.io.File(outputPath).writeBytes("BLINKBK2".toByteArray())
        return uniffi.blink_ffi.FfiAppBackupSummary(
            formatVersion = 2u, exportedAtMs = 1_700_000_000_000uL,
            sourceDeviceId = selfDeviceId(), sourceNickname = deviceName(), sourceOs = "Android",
            includesIdentity = options.includeIdentity, includesBlobs = options.includeBlobs,
            deviceCount = 2u, conversationCount = 3u, messageCount = 42u,
            totpCount = 5u, clipboardCount = 6u, blobCount = 1u, blobTotalBytes = 1024uL, archiveSizeBytes = 2048uL,
        )
    }

    override fun inspectAppBackupFile(
        inputPath: String,
        passphrase: String,
    ): uniffi.blink_ffi.FfiAppBackupSummary {
        inspectedBackupPaths += inputPath
        inspectBackupError?.let { throw it }
        return uniffi.blink_ffi.FfiAppBackupSummary(
            formatVersion = 2u, exportedAtMs = 1_700_000_000_000uL,
            sourceDeviceId = selfDeviceId(), sourceNickname = deviceName(), sourceOs = "Android",
            includesIdentity = inspectIncludesIdentity, includesBlobs = true,
            deviceCount = 2u, conversationCount = 3u, messageCount = 42u,
            totpCount = 5u, clipboardCount = 6u, blobCount = 1u, blobTotalBytes = 1024uL, archiveSizeBytes = 2048uL,
        )
    }

    override fun mergeAppBackupFile(
        inputPath: String,
        passphrase: String,
    ): uniffi.blink_ffi.FfiAppRestoreReport {
        mergedBackupPaths += inputPath
        return uniffi.blink_ffi.FfiAppRestoreReport(
            mode = uniffi.blink_ffi.FfiAppRestoreMode.MERGE_INTO_CURRENT, identityReplaced = false,
            devicesImported = 2u, conversationsImported = 3u, messagesImported = 42u,
            totpImported = 5u, totpSkippedDuplicates = 0u, clipboardImported = 6u,
            blobsRestored = 1u, restartRequired = false,
        )
    }

    override fun restoreAppBackupReplaceIdentity(
        dataDir: String,
        archivePath: String,
        passphrase: String,
    ): uniffi.blink_ffi.FfiAppRestoreReport {
        replacedIdentityCalls += Triple(dataDir, archivePath, passphrase)
        return uniffi.blink_ffi.FfiAppRestoreReport(
            mode = uniffi.blink_ffi.FfiAppRestoreMode.REPLACE_IDENTITY, identityReplaced = true,
            devicesImported = 2u, conversationsImported = 3u, messagesImported = 42u,
            totpImported = 5u, totpSkippedDuplicates = 0u, clipboardImported = 6u,
            blobsRestored = 1u, restartRequired = true,
        )
    }

    override fun defaultAppBackupFilename(deviceName: String?, exportedAtMs: ULong): String =
        "blinkim-backup-test.blinkbackup"

    var updateStatusValue: FfiUpdateStatusSnapshot = idleUpdateStatusSnapshot()
    var pendingUpdateValue: FfiPendingUpdate? = null
    var updateManifestUrlValue: String? = null
    val updateLocaleCalls = mutableListOf<String>()
    val startupCleanupCalls = mutableListOf<Pair<String, UInt?>>()
    val checkForUpdatesCalls = mutableListOf<Triple<Boolean, String, UInt?>>()
    var checkForUpdatesError: Throwable? = null
    var startUpdateDownloadCount = 0
    var startUpdateDownloadError: Throwable? = null
    var cancelUpdateDownloadCount = 0
    val prepareInstallCalls = mutableListOf<Pair<String, UInt?>>()
    var prepareInstallResult: FfiPendingUpdate? = null
    var prepareInstallError: Throwable? = null
    val recordedInstallErrors = mutableListOf<String>()
    var clearPendingUpdateCount = 0

    override fun getUpdateStatus(): FfiUpdateStatusSnapshot = updateStatusValue
    override fun getPendingUpdate(): FfiPendingUpdate? = pendingUpdateValue
    override fun setUpdateManifestUrl(url: String?) { updateManifestUrlValue = url }
    override fun setUpdateLocale(locale: String) { updateLocaleCalls += locale }
    override fun cleanupUpdatesOnStartup(currentVersion: String, currentVersionCode: UInt?) {
        startupCleanupCalls += currentVersion to currentVersionCode
    }
    override fun checkForUpdates(manual: Boolean, currentVersion: String, currentVersionCode: UInt?) {
        checkForUpdatesCalls += Triple(manual, currentVersion, currentVersionCode)
        checkForUpdatesError?.let { throw it }
    }
    override fun startUpdateDownload() {
        startUpdateDownloadCount += 1
        startUpdateDownloadError?.let { throw it }
    }
    override fun cancelUpdateDownload() { cancelUpdateDownloadCount += 1 }
    override fun prepareVerifiedUpdateInstall(
        currentVersion: String,
        currentVersionCode: UInt?,
    ): FfiPendingUpdate {
        prepareInstallCalls += currentVersion to currentVersionCode
        prepareInstallError?.let { throw it }
        return prepareInstallResult ?: pendingUpdateValue ?: FfiPendingUpdate(
            version = "0.3.0",
            versionCode = 3u,
            platform = FfiUpdatePlatform.ANDROID_UNIVERSAL,
            artifactPath = "/tmp/BlinkIM-0.3.0-android-universal.apk",
            sha256Hex = "a".repeat(64),
            sizeBytes = 51_200_000uL,
            attempts = 1u,
            createdAtMs = 1_700_000_000_000uL,
            lastError = null,
        )
    }
    override fun recordUpdateInstallError(err: String) { recordedInstallErrors += err }
    override fun clearPendingUpdate() {
        clearPendingUpdateCount += 1
        pendingUpdateValue = null
        updateStatusValue = idleUpdateStatusSnapshot()
    }
}
