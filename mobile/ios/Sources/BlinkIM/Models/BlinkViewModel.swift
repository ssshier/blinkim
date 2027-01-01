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

extension FfiConversationSummary: @retroactive Identifiable {
    public var id: Data { convId }
}

extension FfiTotpCodeView: @retroactive Identifiable {}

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

/// Thin `@MainActor` coordinator composing the 5 domain stores and `BlinkEngineGateway`.
@MainActor
public final class BlinkViewModel: ObservableObject {
    // Preferences
    @Published public var themeMode: BlinkThemeMode {
        didSet { UserDefaults.standard.set(themeMode.rawValue, forKey: "blink.themeMode"); syncSharedPreferencesToAppGroup() }
    }
    @Published public var accent: BlinkAccent {
        didSet { UserDefaults.standard.set(accent.rawValue, forKey: "blink.accent"); syncSharedPreferencesToAppGroup() }
    }
    @Published public var locale: BlinkLocale {
        didSet { UserDefaults.standard.set(locale.rawValue, forKey: "blink.locale"); syncSharedPreferencesToAppGroup() }
    }
    @Published public var systemIsDark: Bool = false

    // Navigation & UI state
    @Published public var selectedTab: BlinkTab = .messages
    @Published public var isReady: Bool = false
    @Published public var toastMessage: String?
    @Published public var hideTabBar: Bool = false
    @Published public var pendingOpenConvId: Data?
    @Published public var pendingShareBatch: BlinkShareBatch?

    // Identity & Engine info
    @Published public var selfDeviceId: Data = Data()
    @Published public var selfFingerprint: String = "----"
    @Published public var listenPort: UInt16 = 0

    // Domain Stores
    public private(set) var devicesStore: DevicesStore!
    public private(set) var chatStore: ChatStore!
    public private(set) var quickDropStore: QuickDropStore!
    public private(set) var totpStore: TotpStore!
    public private(set) var clipboardStore: ClipboardStore!
    public private(set) var appBackupStore: AppBackupStore!

    private var gateway: BlinkEngineGateway?
    private var activeDataDir: String = ""
    private var eventProxy: BlinkEventProxy?
    private var toastTask: Task<Void, Never>?
    private var totpTicker: AnyCancellable?
    private var isTotpViewVisible: Bool = false
    private var isInForeground: Bool = true
    private var isEngineShutDown: Bool = false
    private var storeCancellables: Set<AnyCancellable> = []
    private var bonjourDiscovery: BlinkBonjourDiscovery?

    public var isTotpTickerActive: Bool { totpTicker != nil }

    // MARK: - Computed Theme & I18n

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

    public var strings: BlinkStrings { BlinkStrings.forLocale(locale) }

    // MARK: - Store-Backed State Forwarding (preserves existing SwiftUI View API)

    public var deviceName: String {
        get { clipboardStore.deviceName }
        set { clipboardStore.deviceName = newValue }
    }
    public var autoClipboardSync: Bool {
        get { clipboardStore.autoSync }
        set { clipboardStore.autoSync = newValue }
    }
    public var storageStats: FfiBlobStorageStats? { clipboardStore.storageStats }
    public var isCleaningCache: Bool { clipboardStore.isCleaningCache }
    public var clipboardItems: [FfiClipboardItemRecord] { clipboardStore.items }

    public var conversations: [FfiConversationSummary] { chatStore.conversations }
    public var activeConvId: Data? {
        get { chatStore.activeConvId }
        set { chatStore.activeConvId = newValue }
    }
    public var activeMessages: [FfiMessageView] { chatStore.activeMessages }
    public var activeTypingSender: Data? { chatStore.activeTypingSender }
    public var transferProgress: [Data: (UInt32, UInt32)] { chatStore.transferProgress }
    public var transferSpeed: [Data: Double] { chatStore.transferSpeed }
    public var activeDownloads: Set<Data> { chatStore.activeDownloads }

    public var devices: [FfiDeviceInfo] { devicesStore.devices }
    public var incomingPairing: IncomingPairingPrompt? {
        get { devicesStore.incomingPairing }
        set { devicesStore.incomingPairing = newValue }
    }
    public var outgoingPairing: OutgoingPairingPrompt? {
        get { devicesStore.outgoingPairing }
        set { devicesStore.outgoingPairing = newValue }
    }
    public var incomingUpgrade: SelfUpgradePrompt? {
        get { devicesStore.incomingUpgrade }
        set { devicesStore.incomingUpgrade = newValue }
    }
    public var outgoingUpgrade: SelfUpgradePrompt? {
        get { devicesStore.outgoingUpgrade }
        set { devicesStore.outgoingUpgrade = newValue }
    }

    public var totpCodes: [FfiTotpCodeView] { totpStore.codes }

    public var quickDropSessions: [FfiQuickDropSessionView] { quickDropStore.sessions }
    public var quickDropPolicy: FfiQuickDropReceivePolicy { quickDropStore.policy }
    public var quickDropTargetDeviceId: Data? {
        get { quickDropStore.targetDeviceId }
        set { quickDropStore.targetDeviceId = newValue }
    }
    public var isSendingQuickDrop: Bool { quickDropStore.isSending }

    public var onlinePeerCount: Int { devicesStore.onlinePeerCount(selfDeviceId: selfDeviceId) }
    public var onlinePeersSorted: [FfiDeviceInfo] { devicesStore.onlinePeersSorted(selfDeviceId: selfDeviceId) }

    // MARK: - Init & Lifecycle

    public init(gateway: BlinkEngineGateway? = nil) {
        let savedMode = UserDefaults.standard.string(forKey: "blink.themeMode")
        self.themeMode = BlinkThemeMode(rawValue: savedMode ?? "") ?? .system

        let savedAccent = UserDefaults.standard.string(forKey: "blink.accent")
        self.accent = BlinkAccent(rawValue: savedAccent ?? "") ?? .daiqing

        let savedLocale = UserDefaults.standard.string(forKey: "blink.locale")
        self.locale = BlinkLocale(rawValue: savedLocale ?? "") ?? .zhCN

        let gw: () -> BlinkEngineGateway? = { [weak self] in self?.gateway }
        let str: () -> BlinkStrings = { [weak self] in self?.strings ?? .zhCN }
        let toast: (String) -> Void = { [weak self] msg in self?.showToast(msg) }
        let copy: (String) -> Void = { [weak self] text in self?.copyLocal(text) }

        self.devicesStore = DevicesStore(gatewayProvider: gw, stringsProvider: str, onToast: toast)
        self.chatStore = ChatStore(gatewayProvider: gw, stringsProvider: str, onToast: toast)
        self.quickDropStore = QuickDropStore(gatewayProvider: gw, onToast: toast)
        self.totpStore = TotpStore(gatewayProvider: gw, stringsProvider: str, onCopyLocal: copy, onToast: toast)
        self.clipboardStore = ClipboardStore(gatewayProvider: gw, stringsProvider: str, onCopyLocal: copy, onToast: toast)
        self.appBackupStore = AppBackupStore(
            gatewayProvider: gw,
            dataDirProvider: { [weak self] in self?.activeDataDir ?? "" },
            stringsProvider: str,
            onAfterMerge: { [weak self] in self?.refreshAll() },
            onWillShutdown: { [weak self] in
                self?.isEngineShutDown = true
                self?.stopTotpTicker()
                self?.bonjourDiscovery?.stop()
            },
            onToast: toast
        )

        bindStoreChanges()
        syncSharedPreferencesToAppGroup()
        if let injected = gateway { attachGateway(injected) }
    }

    private func bindStoreChanges() {
        let forward: () -> Void = { [weak self] in self?.objectWillChange.send() }
        devicesStore.objectWillChange.sink { _ in forward() }.store(in: &storeCancellables)
        chatStore.objectWillChange.sink { _ in forward() }.store(in: &storeCancellables)
        quickDropStore.objectWillChange.sink { _ in forward() }.store(in: &storeCancellables)
        totpStore.objectWillChange.sink { _ in forward() }.store(in: &storeCancellables)
        clipboardStore.objectWillChange.sink { _ in forward() }.store(in: &storeCancellables)
        appBackupStore.objectWillChange.sink { _ in forward() }.store(in: &storeCancellables)
    }

    private func attachGateway(_ engine: BlinkEngineGateway) {
        let proxy = BlinkEventProxy(owner: self)
        engine.subscribeEvents(listener: proxy)
        self.gateway = engine
        self.eventProxy = proxy
        self.isEngineShutDown = false
        self.selfDeviceId = engine.selfDeviceId()
        self.selfFingerprint = engine.selfFingerprint()
        self.listenPort = engine.localPort()
        self.clipboardStore.loadInitialSettings()
        self.isReady = true
        startBonjourDiscovery()
        refreshAll()
        updateTotpTickerState()
    }

    private func startBonjourDiscovery() {
        guard listenPort > 0, !selfDeviceId.isEmpty else { return }
        if bonjourDiscovery == nil {
            bonjourDiscovery = BlinkBonjourDiscovery { [weak self] in self?.connectManualAddress($0, silent: true) }
        }
        bonjourDiscovery?.start(deviceId: selfDeviceId, fingerprint: selfFingerprint, deviceName: deviceName, port: listenPort)
    }

    public func startIfNeeded() {
        guard gateway == nil else { return }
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

        self.activeDataDir = dataDir.path
        let cfg = FfiBlinkConfig(
            dataDir: dataDir.path,
            deviceName: defaultName,
            listenPort: 0,
            autoDownloadLimit: 5 * 1024 * 1024
        )
        do {
            let client = try FfiBlinkClient.start(config: cfg, adapters: BlinkIosAdapters())
            client.setQuickDropSaveDir(dir: quickDropDir.path)
            attachGateway(UniFfiBlinkGateway(client: client))
            NSLog("[BlinkIM] started fp=%@ port=%u", self.selfFingerprint, self.listenPort)
        } catch {
            showToast(error.localizedDescription)
        }
    }

    private func syncTransportAndDiscovery() {
        guard let gw = gateway, !isEngineShutDown else { return }
        let port = gw.localPort()
        if port > 0 && port != listenPort { listenPort = port; startBonjourDiscovery() }
        else { bonjourDiscovery?.restartBrowsing() }
    }

    public func handleLifecycle(_ state: FfiAppLifecycleState) {
        isInForeground = (state == .foreground)
        gateway?.onAppLifecycle(state: state)
        if state == .foreground && !isEngineShutDown {
            syncTransportAndDiscovery()
            refreshAll()
        } else if state == .background || state == .suspended {
            bonjourDiscovery?.stop()
        }
        updateTotpTickerState()
    }

    public func setTotpViewVisible(_ visible: Bool) {
        isTotpViewVisible = visible
        if visible && !isEngineShutDown { totpStore.refresh() }
        updateTotpTickerState()
    }

    public func stopTotpTicker() {
        totpTicker?.cancel()
        totpTicker = nil
    }

    private func updateTotpTickerState() {
        if isTotpViewVisible && isInForeground && !isEngineShutDown && gateway != nil {
            guard totpTicker == nil else { return }
            totpTicker = Timer.publish(every: 1.0, on: .main, in: .common)
                .autoconnect()
                .sink { [weak self] _ in
                    guard let self else { return }
                    guard self.isTotpViewVisible && self.isInForeground && !self.isEngineShutDown else {
                        self.stopTotpTicker()
                        return
                    }
                    self.totpStore.refreshIfNonEmpty()
                }
        } else {
            stopTotpTicker()
        }
    }

    public func showToast(_ message: String) {
        toastTask?.cancel()
        toastMessage = message
        toastTask = Task {
            try? await Task.sleep(nanoseconds: 2_400_000_000)
            if !Task.isCancelled { toastMessage = nil }
        }
    }

    public func dismissToast() {
        toastTask?.cancel()
        toastTask = nil
        toastMessage = nil
    }

    public func refreshAll() {
        guard gateway != nil else { return }
        devicesStore.refresh()
        syncSharedPeersToAppGroup()
        chatStore.refreshConversations()
        clipboardStore.refresh()
        quickDropStore.refresh()
        totpStore.refresh()
        if let cid = chatStore.activeConvId { chatStore.refreshMessages(convId: cid) }
    }

    public func refreshDiscovery() {
        gateway?.onNetworkChanged()
        syncTransportAndDiscovery()
        refreshAll()
    }

    public func refreshMessages(convId: Data) { chatStore.refreshMessages(convId: convId) }
    public func refreshTotp() { totpStore.refresh() }
    public func refreshQuickDrop() { quickDropStore.refresh() }

    // MARK: - Event Dispatch

    public func handleEvent(_ event: FfiBlinkEvent) {
        guard gateway != nil else { return }
        switch event {
        case .deviceDiscovered, .deviceOffline:
            devicesStore.refresh(); syncSharedPeersToAppGroup()
        case .deviceVerified(let id, _):
            devicesStore.onDeviceVerified(deviceId: id); syncSharedPeersToAppGroup()
        case .pairingRequested(let deviceId, let shortFp):
            devicesStore.onPairingRequested(deviceId: deviceId, shortFp: shortFp)
            selectedTab = .devices
        case .pairingFailed(let deviceId):
            devicesStore.onPairingFailed(deviceId: deviceId)
        case .selfUpgradeRequested(let deviceId, let shortFp):
            devicesStore.onSelfUpgradeRequested(deviceId: deviceId, shortFp: shortFp)
            selectedTab = .devices
        case .selfUpgradeDeclined(let deviceId):
            devicesStore.onSelfUpgradeDeclined(deviceId: deviceId)
        case .conversationUpdated:
            chatStore.refreshConversations()
        case .messageReceived(let msg):
            chatStore.onMessageReceived(msg)
        case .messageStateChanged(let convId, _, _), .messageRecalled(let convId, _), .reactionUpdated(let convId, _, _, _):
            if chatStore.activeConvId == convId { chatStore.refreshMessages(convId: convId) }
        case .clipboardSynced:
            clipboardStore.refresh()
        case .transferProgress(let hash, let recv, let total):
            chatStore.onTransferProgress(hash: hash, receivedChunks: recv, totalChunks: total)
        case .typingIndicator(let convId, let senderId, let isTyping):
            chatStore.onTypingIndicator(convId: convId, senderId: senderId, isTyping: isTyping)
        case .totpVaultUpdated:
            totpStore.refresh()
        case .quickDropOffered(let session):
            quickDropStore.refresh()
            showToast("\(strings.qdIncomingTitle) · \(session.peerName)")
        case .quickDropUpdated:
            quickDropStore.refresh()
        case .selfClusterAutoLinked(_, let devName, _, _):
            devicesStore.refresh(); syncSharedPeersToAppGroup()
            showToast(strings.autoLinkedToast(devName))
        case .selfClusterMemberRevoked(_, let devName, _, _):
            devicesStore.refresh(); syncSharedPeersToAppGroup()
            showToast(strings.removedDeviceToast(devName))
        case .appBackupRestored(let report):
            if report.restartRequired {
                appBackupStore.restartRequired = true
                showToast(strings.appBackupRestartNotice)
            } else {
                refreshAll()
                showToast(strings.appBackupMergeSuccess)
            }
        case .updateStatusChanged:
            break
        }
    }

    // MARK: - Action Forwarding

    public func openConversation(_ convId: Data) { chatStore.openConversation(convId) }
    public func closeActiveConversation() { chatStore.closeConversation(); hideTabBar = false }
    public func openDirectChat(peerId: Data) -> FfiConversationSummary? {
        let conv = chatStore.openDirectChat(peerId: peerId)
        if let conv { pendingOpenConvId = conv.convId; selectedTab = .messages }
        return conv
    }
    public func sendText(convId: Data, text: String, replyTo: Data? = nil) { chatStore.sendText(convId: convId, text: text, replyTo: replyTo) }
    public func sendFile(convId: Data, url: URL) { chatStore.sendFile(convId: convId, url: url) }
    public func recallMessage(_ msgId: Data, convId: Data) { chatStore.recallMessage(msgId, convId: convId) }
    public func addReaction(msgId: Data, emoji: String, convId: Data) { chatStore.addReaction(msgId: msgId, emoji: emoji, convId: convId) }
    public func forwardMessage(msgId: Data, targetConvId: Data) { chatStore.forwardMessage(msgId: msgId, targetConvId: targetConvId) }
    public func forwardMessage(_ msgId: Data, to targetConvId: Data) { chatStore.forwardMessage(msgId, to: targetConvId) }
    public func forwardText(_ text: String, to targetConvId: Data) { chatStore.forwardText(text, to: targetConvId) }
    public func togglePin(_ conv: FfiConversationSummary) { chatStore.togglePin(conv) }
    public func togglePinConversation(convId: Data, pinned: Bool) { chatStore.togglePinConversation(convId: convId, pinned: pinned) }
    public func markConversationRead(_ conv: FfiConversationSummary) { chatStore.markConversationRead(conv) }
    public func deleteConversation(_ convId: Data) { chatStore.deleteConversation(convId) }
    public func createGroup(title: String, memberIds: [Data]) {
        chatStore.createGroup(title: title, memberIds: memberIds)
        if let cid = chatStore.activeConvId { pendingOpenConvId = cid }
    }
    public func requestMessageDownload(_ msgId: Data) { chatStore.requestMessageDownload(msgId) }
    public func cancelDownload(_ hash: Data) { chatStore.cancelDownload(hash) }
    public func pushClipboard(convId: Data) { chatStore.pushClipboard(convId: convId) }

    public func connectManualAddress(_ addr: String, silent: Bool = false) { devicesStore.connectManualAddress(addr, silent: silent) }
    public func startPairing(deviceId: Data) { devicesStore.startPairing(deviceId: deviceId) }
    public func confirmPairing(deviceId: Data, pin: String, markAsSelf: Bool) { devicesStore.confirmPairing(deviceId: deviceId, pin: pin, markAsSelf: markAsSelf) }
    public func cancelPairing(deviceId: Data) { devicesStore.cancelPairing(deviceId: deviceId) }
    public func createPairingQr(allowSelf: Bool) -> String? { devicesStore.createPairingQr(allowSelf: allowSelf) }
    public func cancelPairingQr() { devicesStore.cancelPairingQr() }
    public func connectAndPairViaQr(uri: String, markAsSelf: Bool) { devicesStore.connectAndPairViaQr(uri: uri, markAsSelf: markAsSelf) }
    public func requestSelfUpgrade(deviceId: Data, shortFp: String) { devicesStore.requestSelfUpgrade(deviceId: deviceId, shortFp: shortFp) }
    public func respondSelfUpgrade(deviceId: Data, accept: Bool) { devicesStore.respondSelfUpgrade(deviceId: deviceId, accept: accept) }
    public func cancelSelfUpgrade(deviceId: Data) { devicesStore.cancelSelfUpgrade(deviceId: deviceId) }
    public func removeDevice(deviceId: Data) { devicesStore.removeDevice(deviceId: deviceId); syncSharedPeersToAppGroup() }

    public func setQuickDropPolicy(_ policy: FfiQuickDropReceivePolicy) { quickDropStore.setPolicy(policy) }
    public func sendQuickDrop(targetDeviceId: Data, urls: [URL]) { quickDropStore.send(targetDeviceId: targetDeviceId, urls: urls) }
    public func respondQuickDrop(sessionId: Data, accept: Bool) { quickDropStore.respond(sessionId: sessionId, accept: accept) }
    public func cancelQuickDrop(sessionId: Data) { quickDropStore.cancel(sessionId: sessionId) }
    public func clearQuickDropHistory() { quickDropStore.clearHistory() }

    public func addTotpManual(issuer: String, account: String, secret: String, note: String) { totpStore.addManual(issuer: issuer, account: account, secret: secret, note: note) }
    public func addTotpFromUri(_ uri: String) { totpStore.addFromUri(uri) }
    public func deleteTotp(id: Data) { totpStore.delete(id: id) }
    public func togglePinTotp(_ item: FfiTotpCodeView) { totpStore.togglePin(item) }
    public func copySensitiveTotpCode(_ code: String) { totpStore.copySensitiveCode(code) }
    public func syncTotpNow() { totpStore.syncNow() }
    public func exportTotpUrisToClipboard() { totpStore.exportUrisToClipboard() }
    public func importTotpBatchText(_ raw: String) { totpStore.importBatchText(raw) }

    public func readClipboardFullText(hash: Data?, fallback: String) -> String { clipboardStore.readFullText(hash: hash, fallback: fallback) }
    public func copyClipboardFullText(hash: Data?, fallback: String) { clipboardStore.copyFullText(hash: hash, fallback: fallback) }
    public func setAutoClipboardSync(_ enabled: Bool) { clipboardStore.setAutoSync(enabled) }
    public func setDeviceName(_ newName: String?) {
        clipboardStore.setDeviceName(newName)
        bonjourDiscovery?.updateDeviceName(deviceName)
    }
    public func cleanCache() { clipboardStore.cleanCache() }

    public func syncKeysNow() {
        refreshAll()
        showToast(strings.actionSyncKeys)
    }

    public func copySensitiveLocal(_ text: String) {
        gateway?.suppressClipboardSyncText(text: text)
        copyLocal(text)
    }

    public func copyLocal(_ text: String) {
        #if canImport(UIKit)
        UIPasteboard.general.string = text
        #endif
        showToast(strings.copiedToast)
    }
}
