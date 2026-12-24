import Foundation

/// Gateway protocol abstracting the UniFFI `FfiBlinkClient` so iOS domain stores and
/// `BlinkViewModel` can be unit-tested with an in-memory mock without a live Rust engine.
public protocol BlinkEngineGateway: AnyObject {
    // Identity & Lifecycle
    func selfDeviceId() -> Data
    func selfFingerprint() -> String
    func deviceName() -> String
    func localPort() -> UInt16
    func autoClipboardSync() -> Bool
    func setAutoClipboardSync(enabled: Bool)
    func setDeviceName(name: String?) throws -> String
    func setQuickDropSaveDir(dir: String?)
    func subscribeEvents(listener: FfiBlinkEventListener)
    func onAppLifecycle(state: FfiAppLifecycleState)

    // Storage & Cache
    func blobStorageStats() throws -> FfiBlobStorageStats
    func runBlobGc(maxManagedBytes: UInt64, minOrphanAgeSecs: UInt64) throws -> FfiBlobGcReport

    // Devices & Pairing
    func listDiscoveredDevices() -> [FfiDeviceInfo]
    func connectManualAddress(ipPort: String) throws
    func startPairing(deviceId: Data) throws -> String
    func confirmPairing(deviceId: Data, pin: String, markAsSelf: Bool) throws
    func cancelPairing(deviceId: Data) throws
    func createPairingQr(addrOverride: String?, allowSelf: Bool) throws -> String
    func cancelPairingQr()
    func connectAndPairViaUri(uri: String, markAsSelf: Bool) throws -> Data
    func requestSelfUpgrade(deviceId: Data) throws
    func respondSelfUpgrade(deviceId: Data, accept: Bool) throws
    func cancelSelfUpgrade(deviceId: Data) throws
    func removeDevice(deviceId: Data) throws

    // Conversations & Messages
    func listConversations() throws -> [FfiConversationSummary]
    func listMessages(convId: Data, beforeHlc: UInt64?, limit: UInt32) throws -> [FfiMessageView]
    func openDirectChat(peerDeviceId: Data) throws -> FfiConversationSummary
    func createGroup(title: String, memberIds: [Data]) throws -> FfiConversationSummary
    func setConversationPinned(convId: Data, pinned: Bool) throws -> FfiConversationSummary
    func deleteConversation(convId: Data) throws
    func markRead(convId: Data, upToHlc: UInt64) throws
    func sendText(convId: Data, text: String, replyTo: Data?, mentions: [Data]) throws -> FfiMessageView
    func sendFile(convId: Data, filePath: String) throws -> FfiMessageView
    func recallMessage(msgId: Data) throws
    func addReaction(msgId: Data, emoji: String) throws
    func forwardMessage(msgId: Data, targetConvId: Data) throws -> FfiMessageView
    func requestMessageDownload(msgId: Data) throws
    func cancelDownload(blake3Hash: Data, keepPartial: Bool) throws -> Bool
    func pushClipboard(convId: Data) throws -> FfiMessageView

    // Clipboard
    func listClipboardItems(limit: UInt32) throws -> [FfiClipboardItemRecord]
    func readClipboardFullText(hash: Data) throws -> String?
    func suppressClipboardSyncText(text: String)

    // Quick Drop
    func listQuickDropSessions() -> [FfiQuickDropSessionView]
    func quickDropReceivePolicy() -> FfiQuickDropReceivePolicy
    func setQuickDropReceivePolicy(policy: FfiQuickDropReceivePolicy)
    func sendQuickDrop(targetDeviceId: Data, paths: [String]) throws -> FfiQuickDropSessionView
    func respondQuickDrop(sessionId: Data, accept: Bool, saveDir: String?) throws -> FfiQuickDropSessionView
    func cancelQuickDrop(sessionId: Data) throws
    func clearQuickDropHistory()

    // TOTP
    func listTotpCodes(nowSecs: UInt64) -> [FfiTotpCodeView]
    func addTotpManual(
        issuer: String,
        account: String,
        secretBase32: String,
        algorithm: FfiTotpAlgorithm,
        digits: UInt8,
        period: UInt32,
        note: String
    ) throws -> FfiTotpCodeView
    func addTotpFromUri(uri: String, issuerOverride: String?, accountOverride: String?, note: String) throws -> FfiTotpCodeView
    func updateTotpEntry(id: Data, issuer: String, account: String, note: String, pinned: Bool) throws -> FfiTotpCodeView
    func deleteTotpEntry(id: Data) throws
    func syncTotpVaultNow()
    func exportTotpBackup(passphrase: String, includeIdentity: Bool) throws -> Data
    func importTotpBackup(archive: Data, passphrase: String) throws -> FfiTotpImportReport
    func exportTotpUris() throws -> [String]
    func importTotpUris(uris: [String]) throws -> FfiTotpImportReport
    func importGoogleAuthenticatorMigration(uri: String) throws -> FfiTotpImportReport

    // App-Level Backup & Restore
    func shutdown()
    func exportAppBackupToFile(outputPath: String, passphrase: String, options: FfiAppBackupOptions) throws -> FfiAppBackupSummary
    func inspectAppBackupFile(inputPath: String, passphrase: String) throws -> FfiAppBackupSummary
    func mergeAppBackupFile(inputPath: String, passphrase: String) throws -> FfiAppRestoreReport
    func restoreAppBackupReplaceIdentity(dataDir: String, archivePath: String, passphrase: String) throws -> FfiAppRestoreReport
    func defaultAppBackupFilename(deviceName: String?, exportedAtMs: UInt64) -> String
}

/// Production gateway backed by the UniFFI `FfiBlinkClient`.
public final class UniFfiBlinkGateway: BlinkEngineGateway {
    private let client: FfiBlinkClient

    public init(client: FfiBlinkClient) {
        self.client = client
    }

    public func selfDeviceId() -> Data { client.selfDeviceId() }
    public func selfFingerprint() -> String { client.selfFingerprint() }
    public func deviceName() -> String { client.deviceName() }
    public func localPort() -> UInt16 { client.localPort() }
    public func autoClipboardSync() -> Bool { client.autoClipboardSync() }
    public func setAutoClipboardSync(enabled: Bool) { client.setAutoClipboardSync(enabled: enabled) }
    public func setDeviceName(name: String?) throws -> String { try client.setDeviceName(name: name) }
    public func setQuickDropSaveDir(dir: String?) { client.setQuickDropSaveDir(dir: dir) }
    public func subscribeEvents(listener: FfiBlinkEventListener) { client.subscribeEvents(listener: listener) }
    public func onAppLifecycle(state: FfiAppLifecycleState) { client.onAppLifecycle(state: state) }

    public func blobStorageStats() throws -> FfiBlobStorageStats { try client.blobStorageStats() }
    public func runBlobGc(maxManagedBytes: UInt64, minOrphanAgeSecs: UInt64) throws -> FfiBlobGcReport {
        try client.runBlobGc(maxManagedBytes: maxManagedBytes, minOrphanAgeSecs: minOrphanAgeSecs)
    }

    public func listDiscoveredDevices() -> [FfiDeviceInfo] { client.listDiscoveredDevices() }
    public func connectManualAddress(ipPort: String) throws { try client.connectManualAddress(ipPort: ipPort) }
    public func startPairing(deviceId: Data) throws -> String { try client.startPairing(deviceId: deviceId) }
    public func confirmPairing(deviceId: Data, pin: String, markAsSelf: Bool) throws {
        try client.confirmPairing(deviceId: deviceId, pin: pin, markAsSelf: markAsSelf)
    }
    public func cancelPairing(deviceId: Data) throws { try client.cancelPairing(deviceId: deviceId) }
    public func createPairingQr(addrOverride: String?, allowSelf: Bool) throws -> String {
        try client.createPairingQr(addrOverride: addrOverride, allowSelf: allowSelf)
    }
    public func cancelPairingQr() { client.cancelPairingQr() }
    public func connectAndPairViaUri(uri: String, markAsSelf: Bool) throws -> Data {
        try client.connectAndPairViaUri(uri: uri, markAsSelf: markAsSelf)
    }
    public func requestSelfUpgrade(deviceId: Data) throws { try client.requestSelfUpgrade(deviceId: deviceId) }
    public func respondSelfUpgrade(deviceId: Data, accept: Bool) throws {
        try client.respondSelfUpgrade(deviceId: deviceId, accept: accept)
    }
    public func cancelSelfUpgrade(deviceId: Data) throws { try client.cancelSelfUpgrade(deviceId: deviceId) }
    public func removeDevice(deviceId: Data) throws { try client.removeDevice(deviceId: deviceId) }

    public func listConversations() throws -> [FfiConversationSummary] { try client.listConversations() }
    public func listMessages(convId: Data, beforeHlc: UInt64?, limit: UInt32) throws -> [FfiMessageView] {
        try client.listMessages(convId: convId, beforeHlc: beforeHlc, limit: limit)
    }
    public func openDirectChat(peerDeviceId: Data) throws -> FfiConversationSummary {
        try client.openDirectChat(peerDeviceId: peerDeviceId)
    }
    public func createGroup(title: String, memberIds: [Data]) throws -> FfiConversationSummary {
        try client.createGroup(title: title, memberIds: memberIds)
    }
    public func setConversationPinned(convId: Data, pinned: Bool) throws -> FfiConversationSummary {
        try client.setConversationPinned(convId: convId, pinned: pinned)
    }
    public func deleteConversation(convId: Data) throws { try client.deleteConversation(convId: convId) }
    public func markRead(convId: Data, upToHlc: UInt64) throws { try client.markRead(convId: convId, upToHlc: upToHlc) }
    public func sendText(convId: Data, text: String, replyTo: Data?, mentions: [Data]) throws -> FfiMessageView {
        try client.sendText(convId: convId, text: text, replyTo: replyTo, mentions: mentions)
    }
    public func sendFile(convId: Data, filePath: String) throws -> FfiMessageView {
        try client.sendFile(convId: convId, filePath: filePath)
    }
    public func recallMessage(msgId: Data) throws { try client.recallMessage(msgId: msgId) }
    public func addReaction(msgId: Data, emoji: String) throws { try client.addReaction(msgId: msgId, emoji: emoji) }
    public func forwardMessage(msgId: Data, targetConvId: Data) throws -> FfiMessageView {
        try client.forwardMessage(msgId: msgId, targetConvId: targetConvId)
    }
    public func requestMessageDownload(msgId: Data) throws { try client.requestMessageDownload(msgId: msgId) }
    public func cancelDownload(blake3Hash: Data, keepPartial: Bool) throws -> Bool {
        try client.cancelDownload(blake3Hash: blake3Hash, keepPartial: keepPartial)
    }
    public func pushClipboard(convId: Data) throws -> FfiMessageView { try client.pushClipboard(convId: convId) }

    public func listClipboardItems(limit: UInt32) throws -> [FfiClipboardItemRecord] {
        try client.listClipboardItems(limit: limit)
    }
    public func readClipboardFullText(hash: Data) throws -> String? { try client.readClipboardFullText(hash: hash) }
    public func suppressClipboardSyncText(text: String) { client.suppressClipboardSyncText(text: text) }

    public func listQuickDropSessions() -> [FfiQuickDropSessionView] { client.listQuickDropSessions() }
    public func quickDropReceivePolicy() -> FfiQuickDropReceivePolicy { client.quickDropReceivePolicy() }
    public func setQuickDropReceivePolicy(policy: FfiQuickDropReceivePolicy) { client.setQuickDropReceivePolicy(policy: policy) }
    public func sendQuickDrop(targetDeviceId: Data, paths: [String]) throws -> FfiQuickDropSessionView {
        try client.sendQuickDrop(targetDeviceId: targetDeviceId, paths: paths)
    }
    public func respondQuickDrop(sessionId: Data, accept: Bool, saveDir: String?) throws -> FfiQuickDropSessionView {
        try client.respondQuickDrop(sessionId: sessionId, accept: accept, saveDir: saveDir)
    }
    public func cancelQuickDrop(sessionId: Data) throws { try client.cancelQuickDrop(sessionId: sessionId) }
    public func clearQuickDropHistory() { client.clearQuickDropHistory() }

    public func listTotpCodes(nowSecs: UInt64) -> [FfiTotpCodeView] { client.listTotpCodes(nowSecs: nowSecs) }
    public func addTotpManual(
        issuer: String,
        account: String,
        secretBase32: String,
        algorithm: FfiTotpAlgorithm,
        digits: UInt8,
        period: UInt32,
        note: String
    ) throws -> FfiTotpCodeView {
        try client.addTotpManual(
            issuer: issuer,
            account: account,
            secretBase32: secretBase32,
            algorithm: algorithm,
            digits: digits,
            period: period,
            note: note
        )
    }
    public func addTotpFromUri(uri: String, issuerOverride: String?, accountOverride: String?, note: String) throws -> FfiTotpCodeView {
        try client.addTotpFromUri(uri: uri, issuerOverride: issuerOverride, accountOverride: accountOverride, note: note)
    }
    public func updateTotpEntry(id: Data, issuer: String, account: String, note: String, pinned: Bool) throws -> FfiTotpCodeView {
        try client.updateTotpEntry(id: id, issuer: issuer, account: account, note: note, pinned: pinned)
    }
    public func deleteTotpEntry(id: Data) throws { try client.deleteTotpEntry(id: id) }
    public func syncTotpVaultNow() { client.syncTotpVaultNow() }
    public func exportTotpBackup(passphrase: String, includeIdentity: Bool) throws -> Data {
        try client.exportTotpBackup(passphrase: passphrase, includeIdentity: includeIdentity)
    }
    public func importTotpBackup(archive: Data, passphrase: String) throws -> FfiTotpImportReport {
        try client.importTotpBackup(archive: archive, passphrase: passphrase)
    }
    public func exportTotpUris() throws -> [String] { try client.exportTotpUris() }
    public func importTotpUris(uris: [String]) throws -> FfiTotpImportReport { try client.importTotpUris(uris: uris) }
    public func importGoogleAuthenticatorMigration(uri: String) throws -> FfiTotpImportReport {
        try client.importGoogleAuthenticatorMigration(uri: uri)
    }

    public func shutdown() { client.shutdown() }
    public func exportAppBackupToFile(
        outputPath: String,
        passphrase: String,
        options: FfiAppBackupOptions
    ) throws -> FfiAppBackupSummary {
        try client.exportAppBackupToFile(outputPath: outputPath, passphrase: passphrase, options: options)
    }
    public func inspectAppBackupFile(inputPath: String, passphrase: String) throws -> FfiAppBackupSummary {
        try client.inspectAppBackupFile(inputPath: inputPath, passphrase: passphrase)
    }
    public func mergeAppBackupFile(inputPath: String, passphrase: String) throws -> FfiAppRestoreReport {
        try client.mergeAppBackupFile(inputPath: inputPath, passphrase: passphrase)
    }
    public func restoreAppBackupReplaceIdentity(
        dataDir: String,
        archivePath: String,
        passphrase: String
    ) throws -> FfiAppRestoreReport {
        try ffiRestoreAppBackupReplaceIdentity(
            dataDir: dataDir,
            archivePath: archivePath,
            passphrase: passphrase,
            adapters: BlinkIosAdapters()
        )
    }
    public func defaultAppBackupFilename(deviceName: String?, exportedAtMs: UInt64) -> String {
        ffiDefaultAppBackupFilename(deviceName: deviceName, exportedAtMs: exportedAtMs)
    }
}
