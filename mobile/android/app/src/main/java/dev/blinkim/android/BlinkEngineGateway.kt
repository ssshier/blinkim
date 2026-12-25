package dev.blinkim.android

import uniffi.blink_ffi.FfiAppLifecycleState
import uniffi.blink_ffi.FfiBlinkClient
import uniffi.blink_ffi.FfiBlinkEventListener
import uniffi.blink_ffi.FfiBlobGcReport
import uniffi.blink_ffi.FfiBlobRecord
import uniffi.blink_ffi.FfiBlobStorageStats
import uniffi.blink_ffi.FfiClipboardItemRecord
import uniffi.blink_ffi.FfiConversationSummary
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiPendingUpdate
import uniffi.blink_ffi.FfiQuickDropReceivePolicy
import uniffi.blink_ffi.FfiQuickDropSessionView
import uniffi.blink_ffi.FfiSearchHit
import uniffi.blink_ffi.FfiTotpAlgorithm
import uniffi.blink_ffi.FfiTotpCodeView
import uniffi.blink_ffi.FfiTotpImportReport
import uniffi.blink_ffi.FfiTotpParsedPreview
import uniffi.blink_ffi.FfiUpdateStatusSnapshot

/**
 * Abstraction over [FfiBlinkClient] so domain controllers can be unit-tested
 * on the JVM with fake implementations without loading native UniFFI libraries.
 */
interface BlinkEngineGateway {
    // Identity & lifecycle
    fun deviceName(): String
    fun setDeviceName(name: String?): String
    fun selfDeviceId(): ByteArray
    fun selfFingerprint(): String
    fun localPort(): UShort
    fun autoClipboardSync(): Boolean
    fun setAutoClipboardSync(enabled: Boolean)
    fun subscribeEvents(listener: FfiBlinkEventListener)
    fun onNetworkChanged()
    fun onAppLifecycle(state: FfiAppLifecycleState)
    fun shutdown()

    // Conversations & messages
    fun listConversations(): List<FfiConversationSummary>
    fun listMessages(convId: ByteArray, beforeHlc: ULong?, limit: UInt): List<FfiMessageView>
    fun markRead(convId: ByteArray, upToHlc: ULong)
    fun setConversationPinned(convId: ByteArray, pinned: Boolean): FfiConversationSummary
    fun deleteConversation(convId: ByteArray)
    fun openDirectChat(peerDeviceId: ByteArray): FfiConversationSummary
    fun createGroup(title: String, memberIds: List<ByteArray>): FfiConversationSummary
    fun listConversationMembers(convId: ByteArray): List<ByteArray>
    fun inviteToGroup(convId: ByteArray, memberIds: List<ByteArray>): List<ByteArray>
    fun removeGroupMember(convId: ByteArray, targetId: ByteArray): List<ByteArray>
    fun rotateGroupKey(convId: ByteArray): ULong
    fun leaveGroup(convId: ByteArray)
    fun forwardMessage(msgId: ByteArray, targetConvId: ByteArray): FfiMessageView
    fun sendTyping(convId: ByteArray, isTyping: Boolean)
    fun sendText(convId: ByteArray, text: String, replyTo: ByteArray?, mentions: List<ByteArray>): FfiMessageView
    fun sendFile(convId: ByteArray, filePath: String): FfiMessageView
    fun findBlob(hash: ByteArray): FfiBlobRecord?
    fun requestMessageDownload(msgId: ByteArray)
    fun cancelDownload(blake3Hash: ByteArray, keepPartial: Boolean): Boolean
    fun blobStorageStats(): FfiBlobStorageStats
    fun runBlobGc(maxManagedBytes: ULong, minOrphanAgeSecs: ULong): FfiBlobGcReport
    fun addReaction(msgId: ByteArray, emoji: String)
    fun recallMessage(msgId: ByteArray)
    fun searchMessages(query: String, limit: UInt): List<FfiSearchHit>

    // Devices & pairing
    fun listDiscoveredDevices(): List<FfiDeviceInfo>
    fun connectManualAddress(ipPort: String)
    fun createPairingQr(addrOverride: String?, allowSelf: Boolean): String
    fun cancelPairingQr()
    fun connectAndPairViaUri(uri: String, markAsSelf: Boolean): ByteArray
    fun removeDevice(deviceId: ByteArray)
    fun startPairing(deviceId: ByteArray): String
    fun confirmPairing(deviceId: ByteArray, pin: String, markAsSelf: Boolean)
    fun cancelPairing(deviceId: ByteArray)
    fun requestSelfUpgrade(deviceId: ByteArray)
    fun respondSelfUpgrade(deviceId: ByteArray, accept: Boolean)
    fun cancelSelfUpgrade(deviceId: ByteArray)

    // Clipboard
    fun listClipboardItems(limit: UInt): List<FfiClipboardItemRecord>
    fun pushClipboard(convId: ByteArray): FfiMessageView
    fun writeClipboardText(text: String)
    fun readClipboardFullText(hash: ByteArray): String?
    fun suppressClipboardSyncText(text: String)

    // Quick Drop
    fun listQuickDropSessions(): List<FfiQuickDropSessionView>
    fun quickDropReceivePolicy(): FfiQuickDropReceivePolicy
    fun setQuickDropReceivePolicy(policy: FfiQuickDropReceivePolicy)
    fun sendQuickDrop(targetDeviceId: ByteArray, paths: List<String>): FfiQuickDropSessionView
    fun respondQuickDrop(sessionId: ByteArray, accept: Boolean, saveDir: String?): FfiQuickDropSessionView
    fun cancelQuickDrop(sessionId: ByteArray)
    fun clearQuickDropHistory()

    // TOTP
    fun listTotpCodes(nowSecs: ULong): List<FfiTotpCodeView>
    fun previewTotpUri(uri: String, nowSecs: ULong): FfiTotpParsedPreview
    fun addTotpFromUri(uri: String, issuerOverride: String?, accountOverride: String?, note: String): FfiTotpCodeView
    fun addTotpManual(
        issuer: String,
        account: String,
        secretBase32: String,
        algorithm: FfiTotpAlgorithm,
        digits: UByte,
        period: UInt,
        note: String,
    ): FfiTotpCodeView
    fun updateTotpEntry(id: ByteArray, issuer: String, account: String, note: String, pinned: Boolean): FfiTotpCodeView
    fun deleteTotpEntry(id: ByteArray)
    fun syncTotpVaultNow()
    fun importTotpUris(uris: List<String>): FfiTotpImportReport
    fun importGoogleAuthenticatorMigration(uri: String): FfiTotpImportReport
    fun exportTotpUris(): List<String>

    // App-Level Backup & Restore
    fun exportAppBackupToFile(outputPath: String, passphrase: String, options: uniffi.blink_ffi.FfiAppBackupOptions): uniffi.blink_ffi.FfiAppBackupSummary
    fun inspectAppBackupFile(inputPath: String, passphrase: String): uniffi.blink_ffi.FfiAppBackupSummary
    fun mergeAppBackupFile(inputPath: String, passphrase: String): uniffi.blink_ffi.FfiAppRestoreReport
    fun restoreAppBackupReplaceIdentity(dataDir: String, archivePath: String, passphrase: String): uniffi.blink_ffi.FfiAppRestoreReport
    fun defaultAppBackupFilename(deviceName: String?, exportedAtMs: ULong): String

    // App Auto-Update
    fun getUpdateStatus(): FfiUpdateStatusSnapshot
    fun getPendingUpdate(): FfiPendingUpdate?
    fun setUpdateManifestUrl(url: String?)
    fun setUpdateLocale(locale: String)
    fun cleanupUpdatesOnStartup(currentVersion: String, currentVersionCode: UInt?)
    fun checkForUpdates(manual: Boolean, currentVersion: String, currentVersionCode: UInt?)
    fun startUpdateDownload()
    fun cancelUpdateDownload()
    fun prepareVerifiedUpdateInstall(currentVersion: String, currentVersionCode: UInt?): FfiPendingUpdate
    fun recordUpdateInstallError(err: String)
    fun clearPendingUpdate()
}

class FfiBlinkEngineGateway(
    private val client: FfiBlinkClient,
    private val adapters: uniffi.blink_ffi.FfiPlatformAdapters,
) : BlinkEngineGateway {
    override fun deviceName(): String = client.deviceName()
    override fun setDeviceName(name: String?): String = client.setDeviceName(name)
    override fun selfDeviceId(): ByteArray = client.selfDeviceId()
    override fun selfFingerprint(): String = client.selfFingerprint()
    override fun localPort(): UShort = client.localPort()
    override fun autoClipboardSync(): Boolean = client.autoClipboardSync()
    override fun setAutoClipboardSync(enabled: Boolean) = client.setAutoClipboardSync(enabled)
    override fun subscribeEvents(listener: FfiBlinkEventListener) = client.subscribeEvents(listener)
    override fun onNetworkChanged() = client.onNetworkChanged()
    override fun onAppLifecycle(state: FfiAppLifecycleState) = client.onAppLifecycle(state)
    override fun shutdown() = client.shutdown()

    override fun listConversations(): List<FfiConversationSummary> = client.listConversations()
    override fun listMessages(convId: ByteArray, beforeHlc: ULong?, limit: UInt): List<FfiMessageView> =
        client.listMessages(convId, beforeHlc, limit)
    override fun markRead(convId: ByteArray, upToHlc: ULong) = client.markRead(convId, upToHlc)
    override fun setConversationPinned(convId: ByteArray, pinned: Boolean): FfiConversationSummary =
        client.setConversationPinned(convId, pinned)
    override fun deleteConversation(convId: ByteArray) = client.deleteConversation(convId)
    override fun openDirectChat(peerDeviceId: ByteArray): FfiConversationSummary = client.openDirectChat(peerDeviceId)
    override fun createGroup(title: String, memberIds: List<ByteArray>): FfiConversationSummary =
        client.createGroup(title, memberIds)
    override fun listConversationMembers(convId: ByteArray): List<ByteArray> = client.listConversationMembers(convId)
    override fun inviteToGroup(convId: ByteArray, memberIds: List<ByteArray>): List<ByteArray> =
        client.inviteToGroup(convId, memberIds)
    override fun removeGroupMember(convId: ByteArray, targetId: ByteArray): List<ByteArray> =
        client.removeGroupMember(convId, targetId)
    override fun rotateGroupKey(convId: ByteArray): ULong = client.rotateGroupKey(convId)
    override fun leaveGroup(convId: ByteArray) = client.leaveGroup(convId)
    override fun forwardMessage(msgId: ByteArray, targetConvId: ByteArray): FfiMessageView =
        client.forwardMessage(msgId, targetConvId)
    override fun sendTyping(convId: ByteArray, isTyping: Boolean) = client.sendTyping(convId, isTyping)
    override fun sendText(convId: ByteArray, text: String, replyTo: ByteArray?, mentions: List<ByteArray>): FfiMessageView =
        client.sendText(convId, text, replyTo, mentions)
    override fun sendFile(convId: ByteArray, filePath: String): FfiMessageView = client.sendFile(convId, filePath)
    override fun findBlob(hash: ByteArray): FfiBlobRecord? = client.findBlob(hash)
    override fun requestMessageDownload(msgId: ByteArray) = client.requestMessageDownload(msgId)
    override fun cancelDownload(blake3Hash: ByteArray, keepPartial: Boolean): Boolean =
        client.cancelDownload(blake3Hash, keepPartial)
    override fun blobStorageStats(): FfiBlobStorageStats = client.blobStorageStats()
    override fun runBlobGc(maxManagedBytes: ULong, minOrphanAgeSecs: ULong): FfiBlobGcReport =
        client.runBlobGc(maxManagedBytes, minOrphanAgeSecs)
    override fun addReaction(msgId: ByteArray, emoji: String) = client.addReaction(msgId, emoji)
    override fun recallMessage(msgId: ByteArray) = client.recallMessage(msgId)
    override fun searchMessages(query: String, limit: UInt): List<FfiSearchHit> = client.searchMessages(query, limit)

    override fun listDiscoveredDevices(): List<FfiDeviceInfo> = client.listDiscoveredDevices()
    override fun connectManualAddress(ipPort: String) = client.connectManualAddress(ipPort)
    override fun createPairingQr(addrOverride: String?, allowSelf: Boolean): String =
        client.createPairingQr(addrOverride, allowSelf)
    override fun cancelPairingQr() = client.cancelPairingQr()
    override fun connectAndPairViaUri(uri: String, markAsSelf: Boolean): ByteArray =
        client.connectAndPairViaUri(uri, markAsSelf)
    override fun removeDevice(deviceId: ByteArray) = client.removeDevice(deviceId)
    override fun startPairing(deviceId: ByteArray): String = client.startPairing(deviceId)
    override fun confirmPairing(deviceId: ByteArray, pin: String, markAsSelf: Boolean) =
        client.confirmPairing(deviceId, pin, markAsSelf)
    override fun cancelPairing(deviceId: ByteArray) = client.cancelPairing(deviceId)
    override fun requestSelfUpgrade(deviceId: ByteArray) = client.requestSelfUpgrade(deviceId)
    override fun respondSelfUpgrade(deviceId: ByteArray, accept: Boolean) = client.respondSelfUpgrade(deviceId, accept)
    override fun cancelSelfUpgrade(deviceId: ByteArray) = client.cancelSelfUpgrade(deviceId)

    override fun listClipboardItems(limit: UInt): List<FfiClipboardItemRecord> = client.listClipboardItems(limit)
    override fun pushClipboard(convId: ByteArray): FfiMessageView = client.pushClipboard(convId)
    override fun writeClipboardText(text: String) = client.writeClipboardText(text)
    override fun readClipboardFullText(hash: ByteArray): String? = client.readClipboardFullText(hash)
    override fun suppressClipboardSyncText(text: String) = client.suppressClipboardSyncText(text)

    override fun listQuickDropSessions(): List<FfiQuickDropSessionView> = client.listQuickDropSessions()
    override fun quickDropReceivePolicy(): FfiQuickDropReceivePolicy = client.quickDropReceivePolicy()
    override fun setQuickDropReceivePolicy(policy: FfiQuickDropReceivePolicy) = client.setQuickDropReceivePolicy(policy)
    override fun sendQuickDrop(targetDeviceId: ByteArray, paths: List<String>): FfiQuickDropSessionView =
        client.sendQuickDrop(targetDeviceId, paths)
    override fun respondQuickDrop(sessionId: ByteArray, accept: Boolean, saveDir: String?): FfiQuickDropSessionView =
        client.respondQuickDrop(sessionId, accept, saveDir)
    override fun cancelQuickDrop(sessionId: ByteArray) = client.cancelQuickDrop(sessionId)
    override fun clearQuickDropHistory() = client.clearQuickDropHistory()

    override fun listTotpCodes(nowSecs: ULong): List<FfiTotpCodeView> = client.listTotpCodes(nowSecs)
    override fun previewTotpUri(uri: String, nowSecs: ULong): FfiTotpParsedPreview = client.previewTotpUri(uri, nowSecs)
    override fun addTotpFromUri(
        uri: String,
        issuerOverride: String?,
        accountOverride: String?,
        note: String,
    ): FfiTotpCodeView = client.addTotpFromUri(uri, issuerOverride, accountOverride, note)
    override fun addTotpManual(
        issuer: String,
        account: String,
        secretBase32: String,
        algorithm: FfiTotpAlgorithm,
        digits: UByte,
        period: UInt,
        note: String,
    ): FfiTotpCodeView = client.addTotpManual(issuer, account, secretBase32, algorithm, digits, period, note)
    override fun updateTotpEntry(
        id: ByteArray,
        issuer: String,
        account: String,
        note: String,
        pinned: Boolean,
    ): FfiTotpCodeView = client.updateTotpEntry(id, issuer, account, note, pinned)
    override fun deleteTotpEntry(id: ByteArray) = client.deleteTotpEntry(id)
    override fun syncTotpVaultNow() = client.syncTotpVaultNow()
    override fun importTotpUris(uris: List<String>): FfiTotpImportReport = client.importTotpUris(uris)
    override fun importGoogleAuthenticatorMigration(uri: String): FfiTotpImportReport =
        client.importGoogleAuthenticatorMigration(uri)
    override fun exportTotpUris(): List<String> = client.exportTotpUris()

    override fun exportAppBackupToFile(
        outputPath: String,
        passphrase: String,
        options: uniffi.blink_ffi.FfiAppBackupOptions,
    ): uniffi.blink_ffi.FfiAppBackupSummary = client.exportAppBackupToFile(outputPath, passphrase, options)

    override fun inspectAppBackupFile(
        inputPath: String,
        passphrase: String,
    ): uniffi.blink_ffi.FfiAppBackupSummary = client.inspectAppBackupFile(inputPath, passphrase)

    override fun mergeAppBackupFile(
        inputPath: String,
        passphrase: String,
    ): uniffi.blink_ffi.FfiAppRestoreReport = client.mergeAppBackupFile(inputPath, passphrase)

    override fun restoreAppBackupReplaceIdentity(
        dataDir: String,
        archivePath: String,
        passphrase: String,
    ): uniffi.blink_ffi.FfiAppRestoreReport = uniffi.blink_ffi.ffiRestoreAppBackupReplaceIdentity(
        dataDir = dataDir,
        archivePath = archivePath,
        passphrase = passphrase,
        adapters = adapters,
    )

    override fun defaultAppBackupFilename(deviceName: String?, exportedAtMs: ULong): String =
        uniffi.blink_ffi.ffiDefaultAppBackupFilename(deviceName, exportedAtMs)

    override fun getUpdateStatus(): FfiUpdateStatusSnapshot = client.getUpdateStatus()
    override fun getPendingUpdate(): FfiPendingUpdate? = client.getPendingUpdate()
    override fun setUpdateManifestUrl(url: String?) = client.setUpdateManifestUrl(url)
    override fun setUpdateLocale(locale: String) = client.setUpdateLocale(locale)
    override fun cleanupUpdatesOnStartup(currentVersion: String, currentVersionCode: UInt?) =
        client.cleanupUpdatesOnStartup(currentVersion, currentVersionCode)
    override fun checkForUpdates(manual: Boolean, currentVersion: String, currentVersionCode: UInt?) =
        client.checkForUpdates(manual, currentVersion, currentVersionCode)
    override fun startUpdateDownload() = client.startUpdateDownload()
    override fun cancelUpdateDownload() = client.cancelUpdateDownload()
    override fun prepareVerifiedUpdateInstall(currentVersion: String, currentVersionCode: UInt?): FfiPendingUpdate =
        client.prepareVerifiedUpdateInstall(currentVersion, currentVersionCode)
    override fun recordUpdateInstallError(err: String) = client.recordUpdateInstallError(err)
    override fun clearPendingUpdate() = client.clearPendingUpdate()
}
