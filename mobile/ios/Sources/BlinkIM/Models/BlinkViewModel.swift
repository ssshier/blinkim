import Combine
import Foundation
import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

public enum BlinkTab: Int, CaseIterable, Identifiable {
    case messages = 0
    case devices = 1
    case toolbox = 2
    case settings = 3

    public var id: Int { rawValue }
}

extension FfiDeviceInfo: @retroactive Identifiable {
    public var id: Data { deviceId }
}

extension FfiTotpCodeView: @retroactive Identifiable {}

public struct IncomingPairingPrompt: Identifiable {
    public let deviceId: Data
    public let shortFingerprint: String
    public var id: Data { deviceId }
}

public struct OutgoingPairingPrompt: Identifiable {
    public let deviceId: Data
    public let pin: String
    public var id: Data { deviceId }
}

public struct SelfUpgradePrompt: Identifiable {
    public let deviceId: Data
    public let shortFingerprint: String
    public let incoming: Bool
    public var id: Data { deviceId }
}

private final class BlinkEventProxy: FfiBlinkEventListener {
    private weak var owner: BlinkViewModel?

    init(owner: BlinkViewModel) {
        self.owner = owner
    }

    func onEvent(event: FfiBlinkEvent) {
        Task { @MainActor [weak self] in
            self?.owner?.handleEvent(event)
        }
    }
}

@MainActor
public final class BlinkViewModel: ObservableObject {
    // Preferences
    @Published public var themeMode: BlinkThemeMode {
        didSet { UserDefaults.standard.set(themeMode.rawValue, forKey: "blink.themeMode") }
    }
    @Published public var accent: BlinkAccent {
        didSet { UserDefaults.standard.set(accent.rawValue, forKey: "blink.accent") }
    }
    @Published public var locale: BlinkLocale {
        didSet { UserDefaults.standard.set(locale.rawValue, forKey: "blink.locale") }
    }
    @Published public var systemIsDark: Bool = false

    // Navigation & UI state
    @Published public var selectedTab: BlinkTab = .messages
    @Published public var isReady: Bool = false
    @Published public var toastMessage: String?

    // Identity & Engine info
    @Published public var selfDeviceId: Data = Data()
    @Published public var selfFingerprint: String = "----"
    @Published public var deviceName: String = "iPhone"
    @Published public var listenPort: UInt16 = 0
    @Published public var autoClipboardSync: Bool = false
    @Published public var storageStats: FfiBlobStorageStats?
    @Published public var isCleaningCache: Bool = false

    // Domain collections
    @Published public var conversations: [FfiConversationSummary] = []
    @Published public var devices: [FfiDeviceInfo] = []
    @Published public var activeConvId: Data?
    @Published public var hideTabBar: Bool = false
    @Published public var activeMessages: [FfiMessageView] = []
    @Published public var activeTypingSender: Data?
    @Published public var transferProgress: [Data: (UInt32, UInt32)] = [:]
    @Published public var transferSpeed: [Data: Double] = [:]
    @Published public var activeDownloads: Set<Data> = []
    private var lastTransferSample: [Data: (UInt32, Date)] = [:]
    @Published public var clipboardItems: [FfiClipboardItemRecord] = []
    @Published public var totpCodes: [FfiTotpCodeView] = []

    // Pairing & Upgrades
    @Published public var incomingPairing: IncomingPairingPrompt?
    @Published public var outgoingPairing: OutgoingPairingPrompt?
    @Published public var incomingUpgrade: SelfUpgradePrompt?
    @Published public var outgoingUpgrade: SelfUpgradePrompt?

    // Quick Drop
    @Published public var quickDropSessions: [FfiQuickDropSessionView] = []
    @Published public var quickDropPolicy: FfiQuickDropReceivePolicy = .autoAcceptSelf
    @Published public var quickDropTargetDeviceId: Data?
    @Published public var isSendingQuickDrop: Bool = false

    private var client: FfiBlinkClient?
    private var eventProxy: BlinkEventProxy?
    private var toastTask: Task<Void, Never>?
    private var totpTicker: AnyCancellable?

    public var palette: BlinkPalette {
        let dark: Bool
        switch themeMode {
        case .light: dark = false
        case .dark: dark = true
        case .system: dark = systemIsDark
        }
        return BlinkPalette.make(dark: dark, accent: accent)
    }

    public var preferredColorScheme: ColorScheme? {
        switch themeMode {
        case .light: return .light
        case .dark: return .dark
        case .system: return nil
        }
    }

    public var strings: BlinkStrings {
        BlinkStrings.forLocale(locale)
    }

    public var onlinePeerCount: Int {
        devices.filter { $0.online && $0.deviceId != selfDeviceId }.count
    }

    public var onlinePeersSorted: [FfiDeviceInfo] {
        devices
            .filter { $0.online && $0.deviceId != selfDeviceId }
            .sorted { a, b in
                if a.trustLevel != b.trustLevel {
                    let rank: (FfiTrustLevel) -> Int = { level in
                        switch level {
                        case .selfCluster: return 2
                        case .verified: return 1
                        case .unverified: return 0
                        }
                    }
                    return rank(a.trustLevel) > rank(b.trustLevel)
                }
                return a.nickname.localizedCaseInsensitiveCompare(b.nickname) == .orderedAscending
            }
    }

    public init() {
        let savedMode = UserDefaults.standard.string(forKey: "blink.themeMode")
        self.themeMode = BlinkThemeMode(rawValue: savedMode ?? "") ?? .system

        let savedAccent = UserDefaults.standard.string(forKey: "blink.accent")
        self.accent = BlinkAccent(rawValue: savedAccent ?? "") ?? .daiqing

        let savedLocale = UserDefaults.standard.string(forKey: "blink.locale")
        self.locale = BlinkLocale(rawValue: savedLocale ?? "") ?? .zhCN
    }

    public func startIfNeeded() {
        guard client == nil else { return }
        let fm = FileManager.default
        let appSupport = (try? fm.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true))
            ?? fm.temporaryDirectory
        let dataDir = appSupport.appendingPathComponent("BlinkIM", isDirectory: true)
        try? fm.createDirectory(at: dataDir, withIntermediateDirectories: true)

        let docsDir = (try? fm.url(for: .documentDirectory, in: .userDomainMask, appropriateFor: nil, create: true))
            ?? dataDir
        let quickDropDir = docsDir.appendingPathComponent("BlinkIM", isDirectory: true)
        try? fm.createDirectory(at: quickDropDir, withIntermediateDirectories: true)

        #if canImport(UIKit)
        let defaultName = UIDevice.current.name
        #else
        let defaultName = "BlinkIM iOS"
        #endif

        let cfg = FfiBlinkConfig(
            dataDir: dataDir.path,
            deviceName: defaultName,
            listenPort: 0,
            autoDownloadLimit: 5 * 1024 * 1024
        )
        let adapters = BlinkIosAdapters()

        do {
            let engine = try FfiBlinkClient.start(config: cfg, adapters: adapters)
            engine.setQuickDropSaveDir(dir: quickDropDir.path)
            let proxy = BlinkEventProxy(owner: self)
            engine.subscribeEvents(listener: proxy)
            self.client = engine
            self.eventProxy = proxy
            self.selfDeviceId = engine.selfDeviceId()
            self.selfFingerprint = engine.selfFingerprint()
            self.deviceName = engine.deviceName()
            self.listenPort = engine.localPort()
            self.autoClipboardSync = engine.autoClipboardSync()
            self.isReady = true
            NSLog("[BlinkIM] started fp=%@ port=%u", self.selfFingerprint, self.listenPort)
            refreshAll()
            startTotpTicker()
        } catch {
            showToast(error.localizedDescription)
        }
    }

    public func handleLifecycle(_ state: FfiAppLifecycleState) {
        client?.onAppLifecycle(state: state)
        if state == .foreground {
            refreshAll()
        }
    }

    private func startTotpTicker() {
        totpTicker?.cancel()
        totpTicker = Timer.publish(every: 1.0, on: .main, in: .common)
            .autoconnect()
            .sink { [weak self] _ in
                self?.refreshTotp()
            }
    }

    public func showToast(_ message: String) {
        toastTask?.cancel()
        toastMessage = message
        toastTask = Task {
            try? await Task.sleep(nanoseconds: 2_400_000_000)
            if !Task.isCancelled {
                toastMessage = nil
            }
        }
    }

    public func refreshAll() {
        guard let engine = client else { return }
        devices = engine.listDiscoveredDevices()
        conversations = (try? engine.listConversations()) ?? []
        clipboardItems = (try? engine.listClipboardItems(limit: 200)) ?? []
        quickDropSessions = engine.listQuickDropSessions()
        quickDropPolicy = engine.quickDropReceivePolicy()
        storageStats = try? engine.blobStorageStats()
        refreshTotp()
        if let cid = activeConvId {
            refreshMessages(convId: cid)
        }
    }

    public func refreshMessages(convId: Data) {
        guard let engine = client else { return }
        activeMessages = (try? engine.listMessages(convId: convId, beforeHlc: nil, limit: 100)) ?? []
    }

    public func refreshTotp() {
        guard let engine = client else { return }
        let now = UInt64(Date().timeIntervalSince1970)
        totpCodes = engine.listTotpCodes(nowSecs: now)
    }

    public func refreshQuickDrop() {
        guard let engine = client else { return }
        quickDropSessions = engine.listQuickDropSessions()
        quickDropPolicy = engine.quickDropReceivePolicy()
    }

    // MARK: - Event Handling

    fileprivate func handleEvent(_ event: FfiBlinkEvent) {
        guard let engine = client else { return }
        switch event {
        case .deviceDiscovered, .deviceOffline, .deviceVerified:
            devices = engine.listDiscoveredDevices()
            if case .deviceVerified(let id, _) = event {
                if incomingPairing?.deviceId == id { incomingPairing = nil }
                if outgoingPairing?.deviceId == id { outgoingPairing = nil }
                if incomingUpgrade?.deviceId == id { incomingUpgrade = nil }
                if outgoingUpgrade?.deviceId == id { outgoingUpgrade = nil }
            }
        case .pairingRequested(let deviceId, let shortFp):
            incomingPairing = IncomingPairingPrompt(deviceId: deviceId, shortFingerprint: shortFp)
            selectedTab = .devices
        case .pairingFailed(let deviceId):
            if incomingPairing?.deviceId == deviceId { incomingPairing = nil }
            if outgoingPairing?.deviceId == deviceId { outgoingPairing = nil }
            showToast("Pairing failed")
        case .selfUpgradeRequested(let deviceId, let shortFp):
            incomingUpgrade = SelfUpgradePrompt(deviceId: deviceId, shortFingerprint: shortFp, incoming: true)
            selectedTab = .devices
        case .selfUpgradeDeclined(let deviceId):
            if outgoingUpgrade?.deviceId == deviceId { outgoingUpgrade = nil }
            showToast("Upgrade declined")
        case .conversationUpdated:
            conversations = (try? engine.listConversations()) ?? conversations
        case .messageReceived(let msg):
            conversations = (try? engine.listConversations()) ?? conversations
            if activeConvId == msg.convId {
                refreshMessages(convId: msg.convId)
                try? engine.markRead(convId: msg.convId, upToHlc: msg.hlcTs)
            }
        case .messageStateChanged(let convId, _, _), .messageRecalled(let convId, _), .reactionUpdated(let convId, _, _, _):
            if activeConvId == convId {
                refreshMessages(convId: convId)
            }
        case .clipboardSynced:
            clipboardItems = (try? engine.listClipboardItems(limit: 200)) ?? clipboardItems
        case .transferProgress(let hash, let recv, let total):
            if recv >= total && total > 0 {
                transferProgress.removeValue(forKey: hash)
                transferSpeed.removeValue(forKey: hash)
                activeDownloads.remove(hash)
                lastTransferSample.removeValue(forKey: hash)
                if let cid = activeConvId { refreshMessages(convId: cid) }
            } else {
                let now = Date()
                if let prev = lastTransferSample[hash], recv > prev.0 {
                    let dt = now.timeIntervalSince(prev.1)
                    if dt >= 0.25 {
                        let chunkDelta = Double(recv - prev.0)
                        // Assume 1 MiB chunk size default for live speed estimation on mobile UI.
                        let inst = (chunkDelta * 1_048_576.0) / dt
                        if let old = transferSpeed[hash] {
                            transferSpeed[hash] = old * 0.65 + inst * 0.35
                        } else {
                            transferSpeed[hash] = inst
                        }
                        lastTransferSample[hash] = (recv, now)
                    }
                } else if lastTransferSample[hash] == nil {
                    lastTransferSample[hash] = (recv, now)
                }
                transferProgress[hash] = (recv, total)
                activeDownloads.insert(hash)
            }
        case .typingIndicator(let convId, let senderId, let isTyping):
            if activeConvId == convId {
                activeTypingSender = isTyping ? senderId : nil
            }
        case .totpVaultUpdated:
            refreshTotp()
        case .quickDropOffered(let session):
            refreshQuickDrop()
            showToast("\(strings.qdIncomingTitle) · \(session.peerName)")
        case .quickDropUpdated:
            refreshQuickDrop()
        case .selfClusterAutoLinked(_, let devName, _, _):
            devices = engine.listDiscoveredDevices()
            showToast("Auto-linked \(devName)")
        case .selfClusterMemberRevoked(_, let devName, _, _):
            devices = engine.listDiscoveredDevices()
            showToast("Removed \(devName)")
        }
    }

    // MARK: - Conversations & Messages

    public func openConversation(_ convId: Data) {
        activeConvId = convId
        activeTypingSender = nil
        refreshMessages(convId: convId)
        if let last = activeMessages.last {
            try? client?.markRead(convId: convId, upToHlc: last.hlcTs)
        }
        conversations = (try? client?.listConversations()) ?? conversations
    }

    public func openDirectChat(peerId: Data) -> FfiConversationSummary? {
        guard let engine = client else { return nil }
        do {
            let conv = try engine.openDirectChat(peerDeviceId: peerId)
            conversations = (try? engine.listConversations()) ?? conversations
            openConversation(conv.convId)
            selectedTab = .messages
            return conv
        } catch {
            showToast(error.localizedDescription)
            return nil
        }
    }

    public func sendText(convId: Data, text: String, replyTo: Data? = nil) {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, let engine = client else { return }
        do {
            _ = try engine.sendText(convId: convId, text: trimmed, replyTo: replyTo, mentions: [])
            refreshMessages(convId: convId)
            conversations = (try? engine.listConversations()) ?? conversations
        } catch {
            showToast(error.localizedDescription)
        }
    }

    public func sendFile(convId: Data, url: URL) {
        guard let engine = client else { return }
        Task.detached {
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            do {
                _ = try engine.sendFile(convId: convId, filePath: url.path)
                await MainActor.run {
                    self.refreshMessages(convId: convId)
                    self.conversations = (try? engine.listConversations()) ?? self.conversations
                }
            } catch {
                await MainActor.run { self.showToast(error.localizedDescription) }
            }
        }
    }

    public func recallMessage(_ msgId: Data, convId: Data) {
        do {
            try client?.recallMessage(msgId: msgId)
            refreshMessages(convId: convId)
        } catch { showToast(error.localizedDescription) }
    }

    public func addReaction(msgId: Data, emoji: String, convId: Data) {
        do {
            try client?.addReaction(msgId: msgId, emoji: emoji)
            refreshMessages(convId: convId)
        } catch { showToast(error.localizedDescription) }
    }

    public func forwardMessage(msgId: Data, targetConvId: Data) {
        do {
            _ = try client?.forwardMessage(msgId: msgId, targetConvId: targetConvId)
            showToast(strings.actionForward)
        } catch { showToast(error.localizedDescription) }
    }

    public func togglePin(_ conv: FfiConversationSummary) {
        do {
            _ = try client?.setConversationPinned(convId: conv.convId, pinned: !conv.pinned)
            conversations = (try? client?.listConversations()) ?? conversations
        } catch { showToast(error.localizedDescription) }
    }

    public func deleteConversation(_ convId: Data) {
        do {
            try client?.deleteConversation(convId: convId)
            if activeConvId == convId { activeConvId = nil; activeMessages = [] }
            conversations = (try? client?.listConversations()) ?? conversations
        } catch { showToast(error.localizedDescription) }
    }

    public func createGroup(title: String, memberIds: [Data]) {
        guard let engine = client, !title.trimmingCharacters(in: .whitespaces).isEmpty else { return }
        do {
            let conv = try engine.createGroup(title: title, memberIds: memberIds)
            conversations = (try? engine.listConversations()) ?? conversations
            openConversation(conv.convId)
        } catch { showToast(error.localizedDescription) }
    }

    public func connectManualAddress(_ addr: String) {
        do {
            try client?.connectManualAddress(ipPort: addr.trimmingCharacters(in: .whitespacesAndNewlines))
            showToast("Connecting \(addr)")
        } catch { showToast(error.localizedDescription) }
    }

    public func requestMessageDownload(_ msgId: Data) {
        if let hash = activeMessages.first(where: { $0.msgId == msgId })?.file?.blake3Hash {
            activeDownloads.insert(hash)
        }
        do { try client?.requestMessageDownload(msgId: msgId) }
        catch {
            if let hash = activeMessages.first(where: { $0.msgId == msgId })?.file?.blake3Hash {
                activeDownloads.remove(hash)
            }
            showToast(error.localizedDescription)
        }
    }

    public func cancelDownload(_ hash: Data) {
        do {
            _ = try client?.cancelDownload(blake3Hash: hash, keepPartial: true)
            transferProgress.removeValue(forKey: hash)
            transferSpeed.removeValue(forKey: hash)
            activeDownloads.remove(hash)
            lastTransferSample.removeValue(forKey: hash)
            if let cid = activeConvId { refreshMessages(convId: cid) }
        } catch { showToast(error.localizedDescription) }
    }

    public func forwardMessage(_ msgId: Data, to targetConvId: Data) {
        do {
            _ = try client?.forwardMessage(msgId: msgId, targetConvId: targetConvId)
            showToast(strings.copiedToast == "已复制" ? "已转发" : "Forwarded")
            if activeConvId == targetConvId { refreshMessages(convId: targetConvId) }
        } catch { showToast(error.localizedDescription) }
    }

    public func forwardText(_ text: String, to targetConvId: Data) {
        do {
            _ = try client?.sendText(convId: targetConvId, text: text, replyTo: nil, mentions: [])
            showToast(strings.copiedToast == "已复制" ? "已转发" : "Forwarded")
            if activeConvId == targetConvId { refreshMessages(convId: targetConvId) }
        } catch { showToast(error.localizedDescription) }
    }

    public func copyClipboardFullText(hash: Data?, fallback: String) {
        if let hash = hash, let full = try? client?.readClipboardFullText(hash: hash), !full.isEmpty {
            copyLocal(full)
        } else {
            copyLocal(fallback)
        }
    }

    public func syncKeysNow() {
        refreshAll()
        showToast(strings.actionSyncKeys)
    }

    public func pushClipboard(convId: Data) {
        do {
            _ = try client?.pushClipboard(convId: convId)
            refreshMessages(convId: convId)
        } catch { showToast(error.localizedDescription) }
    }

    // MARK: - Pairing & Devices

    public func startPairing(deviceId: Data) {
        do {
            if let pin = try client?.startPairing(deviceId: deviceId) {
                outgoingPairing = OutgoingPairingPrompt(deviceId: deviceId, pin: pin)
            }
        } catch { showToast(error.localizedDescription) }
    }

    public func confirmPairing(deviceId: Data, pin: String, markAsSelf: Bool) {
        do {
            try client?.confirmPairing(deviceId: deviceId, pin: pin, markAsSelf: markAsSelf)
            incomingPairing = nil
            outgoingPairing = nil
            devices = client?.listDiscoveredDevices() ?? devices
        } catch { showToast(error.localizedDescription) }
    }

    public func cancelPairing(deviceId: Data) {
        try? client?.cancelPairing(deviceId: deviceId)
        incomingPairing = nil
        outgoingPairing = nil
    }

    public func createPairingQr(allowSelf: Bool) -> String? {
        try? client?.createPairingQr(addrOverride: nil, allowSelf: allowSelf)
    }

    public func cancelPairingQr() {
        client?.cancelPairingQr()
    }

    public func connectAndPairViaQr(uri: String, markAsSelf: Bool) {
        do {
            _ = try client?.connectAndPairViaUri(uri: uri, markAsSelf: markAsSelf)
            showToast("Pairing started")
        } catch { showToast(error.localizedDescription) }
    }

    public func requestSelfUpgrade(deviceId: Data, shortFp: String) {
        do {
            try client?.requestSelfUpgrade(deviceId: deviceId)
            outgoingUpgrade = SelfUpgradePrompt(deviceId: deviceId, shortFingerprint: shortFp, incoming: false)
        } catch { showToast(error.localizedDescription) }
    }

    public func respondSelfUpgrade(deviceId: Data, accept: Bool) {
        do {
            try client?.respondSelfUpgrade(deviceId: deviceId, accept: accept)
            incomingUpgrade = nil
            devices = client?.listDiscoveredDevices() ?? devices
        } catch { showToast(error.localizedDescription) }
    }

    public func cancelSelfUpgrade(deviceId: Data) {
        try? client?.cancelSelfUpgrade(deviceId: deviceId)
        outgoingUpgrade = nil
    }

    public func removeDevice(deviceId: Data) {
        do {
            try client?.removeDevice(deviceId: deviceId)
            devices = client?.listDiscoveredDevices() ?? devices
        } catch { showToast(error.localizedDescription) }
    }

    // MARK: - Quick Drop

    public func setQuickDropPolicy(_ policy: FfiQuickDropReceivePolicy) {
        client?.setQuickDropReceivePolicy(policy: policy)
        quickDropPolicy = policy
    }

    public func sendQuickDrop(targetDeviceId: Data, urls: [URL]) {
        guard let engine = client, !urls.isEmpty else { return }
        isSendingQuickDrop = true
        Task.detached {
            var scopedUrls: [URL] = []
            defer {
                for u in scopedUrls { u.stopAccessingSecurityScopedResource() }
            }
            var paths: [String] = []
            for u in urls {
                if u.startAccessingSecurityScopedResource() { scopedUrls.append(u) }
                paths.append(u.path)
            }
            do {
                _ = try engine.sendQuickDrop(targetDeviceId: targetDeviceId, paths: paths)
                await MainActor.run {
                    self.isSendingQuickDrop = false
                    self.refreshQuickDrop()
                }
            } catch {
                await MainActor.run {
                    self.isSendingQuickDrop = false
                    self.showToast(error.localizedDescription)
                }
            }
        }
    }

    public func respondQuickDrop(sessionId: Data, accept: Bool) {
        do {
            _ = try client?.respondQuickDrop(sessionId: sessionId, accept: accept, saveDir: nil)
            refreshQuickDrop()
        } catch { showToast(error.localizedDescription) }
    }

    public func cancelQuickDrop(sessionId: Data) {
        try? client?.cancelQuickDrop(sessionId: sessionId)
        refreshQuickDrop()
    }

    public func clearQuickDropHistory() {
        client?.clearQuickDropHistory()
        refreshQuickDrop()
    }

    // MARK: - TOTP

    public func addTotpManual(issuer: String, account: String, secret: String, note: String) {
        do {
            _ = try client?.addTotpManual(
                issuer: issuer,
                account: account,
                secretBase32: secret,
                algorithm: .sha1,
                digits: 6,
                period: 30,
                note: note
            )
            refreshTotp()
        } catch { showToast(error.localizedDescription) }
    }

    public func addTotpFromUri(_ uri: String) {
        do {
            if uri.lowercased().hasPrefix("otpauth-migration://") {
                let report = try client?.importGoogleAuthenticatorMigration(uri: uri)
                showToast("Imported \(report?.imported ?? 0)")
            } else {
                _ = try client?.addTotpFromUri(uri: uri, issuerOverride: nil, accountOverride: nil, note: "")
            }
            refreshTotp()
        } catch { showToast(error.localizedDescription) }
    }

    public func deleteTotp(id: Data) {
        do {
            try client?.deleteTotpEntry(id: id)
            refreshTotp()
        } catch { showToast(error.localizedDescription) }
    }

    public func togglePinTotp(_ item: FfiTotpCodeView) {
        do {
            _ = try client?.updateTotpEntry(
                id: item.id,
                issuer: item.issuer,
                account: item.account,
                note: item.note,
                pinned: !item.pinned
            )
            refreshTotp()
        } catch { showToast(error.localizedDescription) }
    }

    public func copySensitiveTotpCode(_ code: String) {
        client?.suppressClipboardSyncText(text: code)
        copyLocal(code)
    }

    public func syncTotpNow() {
        client?.syncTotpVaultNow()
        refreshTotp()
    }

    public func togglePinConversation(convId: Data, pinned: Bool) {
        guard let engine = client else { return }
        do {
            _ = try engine.setConversationPinned(convId: convId, pinned: pinned)
            conversations = (try? engine.listConversations()) ?? conversations
        } catch {
            showToast(error.localizedDescription)
        }
    }

    public func exportTotpBackupURL(passphrase: String, includeIdentity: Bool) -> URL? {
        guard let engine = client else { return nil }
        do {
            let data = try engine.exportTotpBackup(passphrase: passphrase, includeIdentity: includeIdentity)
            let url = FileManager.default.temporaryDirectory
                .appendingPathComponent("blinkim-2fa-backup.blinkbackup")
            try data.write(to: url, options: .atomic)
            return url
        } catch {
            showToast(error.localizedDescription)
            return nil
        }
    }

    public func importTotpBackupFile(url: URL, passphrase: String) {
        guard let engine = client else { return }
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        do {
            let data = try Data(contentsOf: url)
            let report = try engine.importTotpBackup(archive: data, passphrase: passphrase)
            refreshTotp()
            showToast("Imported \(report.imported) · dup \(report.skippedDuplicates) · invalid \(report.skippedInvalid)")
        } catch {
            showToast(error.localizedDescription)
        }
    }

    public func exportTotpUrisToClipboard() {
        guard let engine = client else { return }
        do {
            let uris = try engine.exportTotpUris()
            if uris.isEmpty {
                showToast("No TOTP entries")
                return
            }
            copyLocal(uris.joined(separator: "\n"))
        } catch {
            showToast(error.localizedDescription)
        }
    }

    public func importTotpBatchText(_ raw: String) {
        guard let engine = client else { return }
        let lines = raw
            .split(whereSeparator: { $0.isNewline || $0.isWhitespace })
            .map(String.init)
            .filter { !$0.isEmpty }
        guard !lines.isEmpty else { return }
        var imported: UInt32 = 0
        var dup: UInt32 = 0
        var invalid: UInt32 = 0
        var plainUris: [String] = []
        for line in lines {
            if line.lowercased().hasPrefix("otpauth-migration://") {
                if let r = try? engine.importGoogleAuthenticatorMigration(uri: line) {
                    imported += r.imported
                    dup += r.skippedDuplicates
                    invalid += r.skippedInvalid
                } else {
                    invalid += 1
                }
            } else {
                plainUris.append(line)
            }
        }
        if !plainUris.isEmpty {
            if let r = try? engine.importTotpUris(uris: plainUris) {
                imported += r.imported
                dup += r.skippedDuplicates
                invalid += r.skippedInvalid
            } else {
                invalid += UInt32(plainUris.count)
            }
        }
        refreshTotp()
        showToast("Imported \(imported) · dup \(dup) · invalid \(invalid)")
    }

    // MARK: - Clipboard & Settings

    public func setAutoClipboardSync(_ enabled: Bool) {
        client?.setAutoClipboardSync(enabled: enabled)
        autoClipboardSync = enabled
    }

    public func setDeviceName(_ newName: String?) {
        do {
            if let updated = try client?.setDeviceName(name: newName) {
                deviceName = updated
            }
        } catch { showToast(error.localizedDescription) }
    }

    public func cleanCache() {
        guard let engine = client else { return }
        isCleaningCache = true
        Task.detached {
            do {
                let report = try engine.runBlobGc(maxManagedBytes: 1024 * 1024 * 1024, minOrphanAgeSecs: 0)
                let stats = try engine.blobStorageStats()
                await MainActor.run {
                    self.storageStats = stats
                    self.isCleaningCache = false
                    self.showToast("Freed \(formatBlinkBytes(report.freedBytes))")
                }
            } catch {
                await MainActor.run {
                    self.isCleaningCache = false
                    self.showToast(error.localizedDescription)
                }
            }
        }
    }

    public func copyLocal(_ text: String) {
        #if canImport(UIKit)
        UIPasteboard.general.string = text
        #endif
        showToast(strings.copiedToast)
    }
}
