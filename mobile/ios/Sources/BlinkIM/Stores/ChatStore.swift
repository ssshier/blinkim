import Combine
import Foundation

public enum ChatScrollAnchor: Hashable, Equatable {
    case message(Data)
    case bottom
}

@MainActor
public final class ChatStore: ObservableObject {
    @Published public var conversations: [FfiConversationSummary] = []
    @Published public var activeConvId: Data?
    @Published public var activeMessages: [FfiMessageView] = []
    @Published public var activeTypingSender: Data?
    @Published public var transferProgress: [Data: (UInt32, UInt32)] = [:]
    @Published public var transferSpeed: [Data: Double] = [:]
    @Published public var activeDownloads: Set<Data> = []

    private var savedScrollAnchors: [Data: ChatScrollAnchor] = [:]
    private var lastTransferSample: [Data: (UInt32, Date)] = [:]
    private let gatewayProvider: () -> BlinkEngineGateway?
    private let stringsProvider: () -> BlinkStrings
    private let onToast: (String) -> Void

    public init(
        gatewayProvider: @escaping () -> BlinkEngineGateway?,
        stringsProvider: @escaping () -> BlinkStrings,
        onToast: @escaping (String) -> Void
    ) {
        self.gatewayProvider = gatewayProvider
        self.stringsProvider = stringsProvider
        self.onToast = onToast
    }

    public func refreshConversations() {
        guard let engine = gatewayProvider() else { return }
        conversations = (try? engine.listConversations()) ?? conversations
    }

    public func refreshMessages(convId: Data) {
        guard let engine = gatewayProvider() else { return }
        activeMessages = (try? engine.listMessages(convId: convId, beforeHlc: nil, limit: 100)) ?? []
    }

    public func openConversation(_ convId: Data) {
        activeConvId = convId
        activeTypingSender = nil
        refreshMessages(convId: convId)
        if let last = activeMessages.last {
            try? gatewayProvider()?.markRead(convId: convId, upToHlc: last.hlcTs)
        }
        refreshConversations()
    }

    public func closeConversation() {
        activeConvId = nil
        activeMessages = []
        activeTypingSender = nil
    }

    public func savedScrollAnchor(for convId: Data) -> ChatScrollAnchor {
        savedScrollAnchors[convId] ?? .bottom
    }

    public func saveScrollAnchor(_ anchor: ChatScrollAnchor, for convId: Data) {
        savedScrollAnchors[convId] = anchor
    }

    public static func normalizedScrollAnchor(
        scrolledMessageId: Data?,
        isAtBottom: Bool,
        messages: [FfiMessageView]
    ) -> ChatScrollAnchor {
        if isAtBottom { return .bottom }
        guard let id = scrolledMessageId else { return .bottom }
        if messages.last?.msgId == id { return .bottom }
        return messages.contains(where: { $0.msgId == id }) ? .message(id) : .bottom
    }

    public static func resolvedRestoreAnchor(
        saved: ChatScrollAnchor,
        messages: [FfiMessageView]
    ) -> ChatScrollAnchor? {
        guard !messages.isEmpty else { return nil }
        guard case .message(let id) = saved else { return .bottom }
        if messages.last?.msgId == id { return .bottom }
        return messages.contains(where: { $0.msgId == id }) ? .message(id) : .bottom
    }

    public func openDirectChat(peerId: Data) -> FfiConversationSummary? {
        guard let engine = gatewayProvider() else { return nil }
        do {
            let conv = try engine.openDirectChat(peerDeviceId: peerId)
            refreshConversations()
            openConversation(conv.convId)
            return conv
        } catch {
            onToast(error.localizedDescription)
            return nil
        }
    }

    public func sendText(convId: Data, text: String, replyTo: Data? = nil) {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, let engine = gatewayProvider() else { return }
        do {
            _ = try engine.sendText(convId: convId, text: trimmed, replyTo: replyTo, mentions: [])
            savedScrollAnchors[convId] = .bottom
            refreshMessages(convId: convId)
            refreshConversations()
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func sendFile(convId: Data, url: URL) {
        guard let engine = gatewayProvider() else { return }
        Task.detached {
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            do {
                _ = try engine.sendFile(convId: convId, filePath: url.path)
                await MainActor.run {
                    self.savedScrollAnchors[convId] = .bottom
                    self.refreshMessages(convId: convId)
                    self.refreshConversations()
                }
            } catch {
                await MainActor.run { self.onToast(error.localizedDescription) }
            }
        }
    }

    public func recallMessage(_ msgId: Data, convId: Data) {
        do {
            try gatewayProvider()?.recallMessage(msgId: msgId)
            refreshMessages(convId: convId)
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func addReaction(msgId: Data, emoji: String, convId: Data) {
        do {
            try gatewayProvider()?.addReaction(msgId: msgId, emoji: emoji)
            refreshMessages(convId: convId)
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func forwardMessage(msgId: Data, targetConvId: Data) {
        do {
            _ = try gatewayProvider()?.forwardMessage(msgId: msgId, targetConvId: targetConvId)
            onToast(stringsProvider().forwardedToast)
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func forwardMessage(_ msgId: Data, to targetConvId: Data) {
        do {
            _ = try gatewayProvider()?.forwardMessage(msgId: msgId, targetConvId: targetConvId)
            onToast(stringsProvider().forwardedToast)
            if activeConvId == targetConvId { refreshMessages(convId: targetConvId) }
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func forwardText(_ text: String, to targetConvId: Data) {
        do {
            _ = try gatewayProvider()?.sendText(convId: targetConvId, text: text, replyTo: nil, mentions: [])
            onToast(stringsProvider().forwardedToast)
            if activeConvId == targetConvId { refreshMessages(convId: targetConvId) }
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func togglePin(_ conv: FfiConversationSummary) {
        togglePinConversation(convId: conv.convId, pinned: !conv.pinned)
    }

    public func togglePinConversation(convId: Data, pinned: Bool) {
        guard let engine = gatewayProvider() else { return }
        do {
            _ = try engine.setConversationPinned(convId: convId, pinned: pinned)
            refreshConversations()
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func markConversationRead(_ conv: FfiConversationSummary) {
        guard let engine = gatewayProvider() else { return }
        let upToHlc: UInt64
        if conv.lastMsgHlc > 0 {
            upToHlc = conv.lastMsgHlc
        } else if let last = (try? engine.listMessages(convId: conv.convId, beforeHlc: nil, limit: 1))?.last {
            upToHlc = last.hlcTs
        } else {
            return
        }
        do {
            try engine.markRead(convId: conv.convId, upToHlc: upToHlc)
            refreshConversations()
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func deleteConversation(_ convId: Data) {
        do {
            try gatewayProvider()?.deleteConversation(convId: convId)
            savedScrollAnchors.removeValue(forKey: convId)
            if activeConvId == convId {
                activeConvId = nil
                activeMessages = []
            }
            refreshConversations()
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func createGroup(title: String, memberIds: [Data]) {
        guard let engine = gatewayProvider(), !title.trimmingCharacters(in: .whitespaces).isEmpty else { return }
        do {
            let conv = try engine.createGroup(title: title, memberIds: memberIds)
            refreshConversations()
            openConversation(conv.convId)
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func requestMessageDownload(_ msgId: Data) {
        if let hash = activeMessages.first(where: { $0.msgId == msgId })?.file?.blake3Hash {
            activeDownloads.insert(hash)
        }
        do {
            try gatewayProvider()?.requestMessageDownload(msgId: msgId)
        } catch {
            if let hash = activeMessages.first(where: { $0.msgId == msgId })?.file?.blake3Hash {
                activeDownloads.remove(hash)
            }
            onToast(error.localizedDescription)
        }
    }

    public func cancelDownload(_ hash: Data) {
        do {
            _ = try gatewayProvider()?.cancelDownload(blake3Hash: hash, keepPartial: true)
            transferProgress.removeValue(forKey: hash)
            transferSpeed.removeValue(forKey: hash)
            activeDownloads.remove(hash)
            lastTransferSample.removeValue(forKey: hash)
            if let cid = activeConvId { refreshMessages(convId: cid) }
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func pushClipboard(convId: Data) {
        do {
            _ = try gatewayProvider()?.pushClipboard(convId: convId)
            savedScrollAnchors[convId] = .bottom
            refreshMessages(convId: convId)
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func onMessageReceived(_ msg: FfiMessageView) {
        refreshConversations()
        if activeConvId == msg.convId {
            refreshMessages(convId: msg.convId)
            try? gatewayProvider()?.markRead(convId: msg.convId, upToHlc: msg.hlcTs)
        }
    }

    public func onTransferProgress(hash: Data, receivedChunks recv: UInt32, totalChunks total: UInt32, now: Date = Date()) {
        if recv >= total && total > 0 {
            transferProgress.removeValue(forKey: hash)
            transferSpeed.removeValue(forKey: hash)
            activeDownloads.remove(hash)
            lastTransferSample.removeValue(forKey: hash)
            if let cid = activeConvId { refreshMessages(convId: cid) }
        } else {
            if let prev = lastTransferSample[hash], recv > prev.0 {
                let dt = now.timeIntervalSince(prev.1)
                if dt >= 0.25 {
                    let chunkDelta = Double(recv - prev.0)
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
    }

    public func onTypingIndicator(convId: Data, senderId: Data, isTyping: Bool) {
        if activeConvId == convId {
            activeTypingSender = isTyping ? senderId : nil
        }
    }
}
