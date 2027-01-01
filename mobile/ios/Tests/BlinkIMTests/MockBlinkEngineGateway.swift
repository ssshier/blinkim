import Foundation
#if canImport(BlinkIM)
@testable import BlinkIM
#endif

/// In-memory test double implementing `BlinkEngineGateway` for deterministic iOS store & ViewModel unit tests.
final class MockBlinkEngineGateway: BlinkEngineGateway {
    var stubSelfDeviceId = Data([0xAA, 0xBB, 0xCC, 0xDD])
    var stubSelfFingerprint = "ABCD-1234"
    var stubDeviceName = "Test iPhone"
    var stubLocalPort: UInt16 = 4433
    var stubAutoClipboardSync = false

    var devices: [FfiDeviceInfo] = []
    var conversations: [FfiConversationSummary] = []
    var messagesByConv: [Data: [FfiMessageView]] = [:]
    var clipboardItems: [FfiClipboardItemRecord] = []
    var clipboardFullTextByHash: [Data: String] = [:]
    var quickDropSessions: [FfiQuickDropSessionView] = []
    var quickDropPolicyValue: FfiQuickDropReceivePolicy = .autoAcceptSelf
    var totpCodes: [FfiTotpCodeView] = []
    var storageStatsValue = FfiBlobStorageStats(
        totalBlobs: 2, managedBlobs: 2, managedBytes: 2048,
        externalBlobs: 0, externalBytes: 0, orphanManagedBlobs: 1, orphanManagedBytes: 1024
    )

    // Recorded calls
    var subscribedListener: FfiBlinkEventListener?
    var lastLifecycleState: FfiAppLifecycleState?
    var onNetworkChangedCount = 0
    var portAfterLifecycleRecovery: UInt16?
    var connectedManualAddresses: [String] = []
    var confirmedPairings: [(Data, String, Bool)] = []
    var cancelledPairings: [Data] = []
    var suppressedClipboardTexts: [String] = []
    var syncedTotpCount = 0
    var cancelledDownloads: [(Data, Bool)] = []
    var requestedDownloads: [Data] = []
    var markedRead: [(Data, UInt64)] = []
    var clearQuickDropCount = 0
    var stubPairingPin = "654321"
    var stubPairingQr = "blinkim://pair?id=test"
    var shutdownCallCount = 0
    var inspectBackupError: Error?
    var inspectIncludesIdentity: Bool = true
    var exportedBackupPaths: [String] = []
    var inspectedBackupPaths: [String] = []
    var mergedBackupPaths: [String] = []
    var replacedIdentityCalls: [(String, String, String)] = []

    func selfDeviceId() -> Data { stubSelfDeviceId }
    func selfFingerprint() -> String { stubSelfFingerprint }
    func deviceName() -> String { stubDeviceName }
    func localPort() -> UInt16 { stubLocalPort }
    func autoClipboardSync() -> Bool { stubAutoClipboardSync }
    func setAutoClipboardSync(enabled: Bool) { stubAutoClipboardSync = enabled }
    func setDeviceName(name: String?) throws -> String {
        stubDeviceName = name ?? "iPhone"
        return stubDeviceName
    }
    func setQuickDropSaveDir(dir: String?) {}
    func subscribeEvents(listener: FfiBlinkEventListener) { subscribedListener = listener }
    func onAppLifecycle(state: FfiAppLifecycleState) {
        lastLifecycleState = state
        if state == .foreground, let newPort = portAfterLifecycleRecovery {
            stubLocalPort = newPort
        }
    }
    func onNetworkChanged() {
        onNetworkChangedCount += 1
        if let newPort = portAfterLifecycleRecovery {
            stubLocalPort = newPort
        }
    }

    func blobStorageStats() throws -> FfiBlobStorageStats { storageStatsValue }
    func runBlobGc(maxManagedBytes: UInt64, minOrphanAgeSecs: UInt64) throws -> FfiBlobGcReport {
        FfiBlobGcReport(removedOrphanBlobs: 1, evictedQuotaBlobs: 0, removedPartFiles: 0, removedThumbFiles: 0, freedBytes: 1024)
    }

    func listDiscoveredDevices() -> [FfiDeviceInfo] { devices }
    func connectManualAddress(ipPort: String) throws { connectedManualAddresses.append(ipPort) }
    func startPairing(deviceId: Data) throws -> String { stubPairingPin }
    func confirmPairing(deviceId: Data, pin: String, markAsSelf: Bool) throws {
        confirmedPairings.append((deviceId, pin, markAsSelf))
    }
    func cancelPairing(deviceId: Data) throws { cancelledPairings.append(deviceId) }
    func createPairingQr(addrOverride: String?, allowSelf: Bool) throws -> String { stubPairingQr }
    func cancelPairingQr() {}
    func connectAndPairViaUri(uri: String, markAsSelf: Bool) throws -> Data { Data([0x11]) }
    func requestSelfUpgrade(deviceId: Data) throws {}
    func respondSelfUpgrade(deviceId: Data, accept: Bool) throws {}
    func cancelSelfUpgrade(deviceId: Data) throws {}
    func removeDevice(deviceId: Data) throws { devices.removeAll { $0.deviceId == deviceId } }

    func listConversations() throws -> [FfiConversationSummary] { conversations }
    func listMessages(convId: Data, beforeHlc: UInt64?, limit: UInt32) throws -> [FfiMessageView] {
        messagesByConv[convId] ?? []
    }
    func openDirectChat(peerDeviceId: Data) throws -> FfiConversationSummary {
        if let existing = conversations.first(where: { $0.convId == peerDeviceId }) { return existing }
        let conv = FfiConversationSummary(
            convId: peerDeviceId, convType: .chat, title: "Peer",
            currentEpoch: 1, pinned: false, unreadCount: 0, lastMsgHlc: 1, lastPreview: nil
        )
        conversations.append(conv)
        return conv
    }
    func createGroup(title: String, memberIds: [Data]) throws -> FfiConversationSummary {
        let conv = FfiConversationSummary(
            convId: Data(title.utf8), convType: .group, title: title,
            currentEpoch: 1, pinned: false, unreadCount: 0, lastMsgHlc: 1, lastPreview: nil
        )
        conversations.append(conv)
        return conv
    }
    func setConversationPinned(convId: Data, pinned: Bool) throws -> FfiConversationSummary {
        if let idx = conversations.firstIndex(where: { $0.convId == convId }) {
            let old = conversations[idx]
            let updated = FfiConversationSummary(
                convId: old.convId, convType: old.convType, title: old.title,
                currentEpoch: old.currentEpoch, pinned: pinned,
                unreadCount: old.unreadCount, lastMsgHlc: old.lastMsgHlc, lastPreview: old.lastPreview
            )
            conversations[idx] = updated
            return updated
        }
        throw FfiBlinkError.NotFound(reason: "conv not found")
    }
    func deleteConversation(convId: Data) throws {
        conversations.removeAll { $0.convId == convId }
        messagesByConv.removeValue(forKey: convId)
    }
    func markRead(convId: Data, upToHlc: UInt64) throws { markedRead.append((convId, upToHlc)) }
    func sendText(convId: Data, text: String, replyTo: Data?, mentions: [Data]) throws -> FfiMessageView {
        let msg = FfiMessageView(
            msgId: Data([UInt8((messagesByConv[convId]?.count ?? 0) + 1)]),
            convId: convId, senderId: stubSelfDeviceId, senderFingerprint: stubSelfFingerprint,
            hlcTs: UInt64((messagesByConv[convId]?.count ?? 0) + 100),
            msgType: .text, replyToId: replyTo, plainText: text,
            state: .sent, isRecalled: false, reactionsSummary: [], image: nil, file: nil
        )
        messagesByConv[convId, default: []].append(msg)
        return msg
    }
    func sendFile(convId: Data, filePath: String) throws -> FfiMessageView {
        try sendText(convId: convId, text: filePath, replyTo: nil, mentions: [])
    }
    func recallMessage(msgId: Data) throws {
        for (cid, msgs) in messagesByConv {
            messagesByConv[cid] = msgs.map { m in
                guard m.msgId == msgId else { return m }
                return FfiMessageView(
                    msgId: m.msgId, convId: m.convId, senderId: m.senderId,
                    senderFingerprint: m.senderFingerprint, hlcTs: m.hlcTs,
                    msgType: m.msgType, replyToId: m.replyToId, plainText: "",
                    state: m.state, isRecalled: true, reactionsSummary: m.reactionsSummary,
                    image: m.image, file: m.file
                )
            }
        }
    }
    func addReaction(msgId: Data, emoji: String) throws {
        for (cid, msgs) in messagesByConv {
            messagesByConv[cid] = msgs.map { m in
                guard m.msgId == msgId else { return m }
                return FfiMessageView(
                    msgId: m.msgId, convId: m.convId, senderId: m.senderId,
                    senderFingerprint: m.senderFingerprint, hlcTs: m.hlcTs,
                    msgType: m.msgType, replyToId: m.replyToId, plainText: m.plainText,
                    state: m.state, isRecalled: m.isRecalled,
                    reactionsSummary: m.reactionsSummary + [emoji],
                    image: m.image, file: m.file
                )
            }
        }
    }
    func forwardMessage(msgId: Data, targetConvId: Data) throws -> FfiMessageView {
        try sendText(convId: targetConvId, text: "forwarded", replyTo: nil, mentions: [])
    }
    func requestMessageDownload(msgId: Data) throws { requestedDownloads.append(msgId) }
    func cancelDownload(blake3Hash: Data, keepPartial: Bool) throws -> Bool {
        cancelledDownloads.append((blake3Hash, keepPartial))
        return true
    }
    func pushClipboard(convId: Data) throws -> FfiMessageView {
        try sendText(convId: convId, text: "clipboard-pushed", replyTo: nil, mentions: [])
    }

    func listClipboardItems(limit: UInt32) throws -> [FfiClipboardItemRecord] { clipboardItems }
    func readClipboardFullText(hash: Data) throws -> String? { clipboardFullTextByHash[hash] }
    func suppressClipboardSyncText(text: String) { suppressedClipboardTexts.append(text) }

    func listQuickDropSessions() -> [FfiQuickDropSessionView] { quickDropSessions }
    func quickDropReceivePolicy() -> FfiQuickDropReceivePolicy { quickDropPolicyValue }
    func setQuickDropReceivePolicy(policy: FfiQuickDropReceivePolicy) { quickDropPolicyValue = policy }
    func sendQuickDrop(targetDeviceId: Data, paths: [String]) throws -> FfiQuickDropSessionView {
        let s = FfiQuickDropSessionView(
            sessionId: Data([0x99]), peerId: targetDeviceId, peerName: "Mac",
            peerTrust: .selfCluster, direction: .sending, status: .transferring,
            files: [], totalBytes: 100, transferredBytes: 0, completedFiles: 0,
            saveDir: nil, savedPaths: [], error: nil, createdAtMs: 1, updatedAtMs: 1
        )
        quickDropSessions.append(s)
        return s
    }
    func respondQuickDrop(sessionId: Data, accept: Bool, saveDir: String?) throws -> FfiQuickDropSessionView {
        let s = FfiQuickDropSessionView(
            sessionId: sessionId, peerId: Data([0x01]), peerName: "Mac",
            peerTrust: .selfCluster, direction: .receiving,
            status: accept ? .transferring : .declined,
            files: [], totalBytes: 100, transferredBytes: 0, completedFiles: 0,
            saveDir: saveDir, savedPaths: [], error: nil, createdAtMs: 1, updatedAtMs: 2
        )
        quickDropSessions = quickDropSessions.filter { $0.sessionId != sessionId } + [s]
        return s
    }
    func cancelQuickDrop(sessionId: Data) throws {
        quickDropSessions.removeAll { $0.sessionId == sessionId }
    }
    func clearQuickDropHistory() {
        clearQuickDropCount += 1
        quickDropSessions.removeAll()
    }

    func listTotpCodes(nowSecs: UInt64) -> [FfiTotpCodeView] { totpCodes }
    func addTotpManual(
        issuer: String, account: String, secretBase32: String,
        algorithm: FfiTotpAlgorithm, digits: UInt8, period: UInt32, note: String
    ) throws -> FfiTotpCodeView {
        let item = FfiTotpCodeView(
            id: Data(issuer.utf8), issuer: issuer, account: account, note: note,
            algorithm: algorithm, digits: digits, period: period, pinned: false,
            sortOrder: 0, code: "123456", nextCode: "654321", remainingSecs: 20
        )
        totpCodes.append(item)
        return item
    }
    func addTotpFromUri(uri: String, issuerOverride: String?, accountOverride: String?, note: String) throws -> FfiTotpCodeView {
        try addTotpManual(issuer: issuerOverride ?? "URI", account: accountOverride ?? "user", secretBase32: "JBSWY3DPEHPK3PXP", algorithm: .sha1, digits: 6, period: 30, note: note)
    }
    func updateTotpEntry(id: Data, issuer: String, account: String, note: String, pinned: Bool) throws -> FfiTotpCodeView {
        if let idx = totpCodes.firstIndex(where: { $0.id == id }) {
            let old = totpCodes[idx]
            let updated = FfiTotpCodeView(
                id: old.id, issuer: issuer, account: account, note: note,
                algorithm: old.algorithm, digits: old.digits, period: old.period,
                pinned: pinned, sortOrder: old.sortOrder, code: old.code,
                nextCode: old.nextCode, remainingSecs: old.remainingSecs
            )
            totpCodes[idx] = updated
            return updated
        }
        throw FfiBlinkError.NotFound(reason: "totp not found")
    }
    func deleteTotpEntry(id: Data) throws { totpCodes.removeAll { $0.id == id } }
    func syncTotpVaultNow() { syncedTotpCount += 1 }
    func exportTotpUris() throws -> [String] { ["otpauth://totp/GitHub:dev?secret=JBSWY3DPEHPK3PXP"] }
    func importTotpUris(uris: [String]) throws -> FfiTotpImportReport {
        FfiTotpImportReport(imported: UInt32(uris.count), skippedDuplicates: 0, skippedInvalid: 0, hasIdentity: false)
    }
    func importGoogleAuthenticatorMigration(uri: String) throws -> FfiTotpImportReport {
        FfiTotpImportReport(imported: 3, skippedDuplicates: 0, skippedInvalid: 0, hasIdentity: false)
    }

    func shutdown() { shutdownCallCount += 1 }
    func exportAppBackupToFile(
        outputPath: String,
        passphrase: String,
        options: FfiAppBackupOptions
    ) throws -> FfiAppBackupSummary {
        exportedBackupPaths.append(outputPath)
        FileManager.default.createFile(atPath: outputPath, contents: Data("BLINKBK2".utf8))
        return FfiAppBackupSummary(
            formatVersion: 2, exportedAtMs: 1_700_000_000_000,
            sourceDeviceId: stubSelfDeviceId, sourceNickname: stubDeviceName, sourceOs: "iOS",
            includesIdentity: options.includeIdentity, includesBlobs: options.includeBlobs,
            deviceCount: 2, conversationCount: 3, messageCount: 42,
            totpCount: 5, clipboardCount: 6, blobCount: 1, blobTotalBytes: 1024, archiveSizeBytes: 2048
        )
    }
    func inspectAppBackupFile(inputPath: String, passphrase: String) throws -> FfiAppBackupSummary {
        inspectedBackupPaths.append(inputPath)
        if let err = inspectBackupError {
            throw err
        }
        return FfiAppBackupSummary(
            formatVersion: 2, exportedAtMs: 1_700_000_000_000,
            sourceDeviceId: stubSelfDeviceId, sourceNickname: stubDeviceName, sourceOs: "iOS",
            includesIdentity: inspectIncludesIdentity, includesBlobs: true,
            deviceCount: 2, conversationCount: 3, messageCount: 42,
            totpCount: 5, clipboardCount: 6, blobCount: 1, blobTotalBytes: 1024, archiveSizeBytes: 2048
        )
    }
    func mergeAppBackupFile(inputPath: String, passphrase: String) throws -> FfiAppRestoreReport {
        mergedBackupPaths.append(inputPath)
        return FfiAppRestoreReport(
            mode: .mergeIntoCurrent, identityReplaced: false,
            devicesImported: 2, conversationsImported: 3, messagesImported: 42,
            totpImported: 5, totpSkippedDuplicates: 0, clipboardImported: 6,
            blobsRestored: 1, restartRequired: false
        )
    }
    func restoreAppBackupReplaceIdentity(
        dataDir: String,
        archivePath: String,
        passphrase: String
    ) throws -> FfiAppRestoreReport {
        replacedIdentityCalls.append((dataDir, archivePath, passphrase))
        return FfiAppRestoreReport(
            mode: .replaceIdentity, identityReplaced: true,
            devicesImported: 2, conversationsImported: 3, messagesImported: 42,
            totpImported: 5, totpSkippedDuplicates: 0, clipboardImported: 6,
            blobsRestored: 1, restartRequired: true
        )
    }
    func defaultAppBackupFilename(deviceName: String?, exportedAtMs: UInt64) -> String {
        "blinkim-backup-test.blinkbackup"
    }
}
