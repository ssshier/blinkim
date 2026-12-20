import Combine
import Foundation

@MainActor
public final class QuickDropStore: ObservableObject {
    @Published public var sessions: [FfiQuickDropSessionView] = []
    @Published public var policy: FfiQuickDropReceivePolicy = .autoAcceptSelf
    @Published public var targetDeviceId: Data?
    @Published public var isSending: Bool = false

    private let gatewayProvider: () -> BlinkEngineGateway?
    private let onToast: (String) -> Void

    public init(
        gatewayProvider: @escaping () -> BlinkEngineGateway?,
        onToast: @escaping (String) -> Void
    ) {
        self.gatewayProvider = gatewayProvider
        self.onToast = onToast
    }

    public func refresh() {
        guard let engine = gatewayProvider() else { return }
        sessions = engine.listQuickDropSessions()
        policy = engine.quickDropReceivePolicy()
    }

    public func setPolicy(_ newPolicy: FfiQuickDropReceivePolicy) {
        gatewayProvider()?.setQuickDropReceivePolicy(policy: newPolicy)
        policy = newPolicy
    }

    public func send(targetDeviceId: Data, urls: [URL]) {
        guard let engine = gatewayProvider(), !urls.isEmpty else { return }
        isSending = true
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
                    self.isSending = false
                    self.refresh()
                }
            } catch {
                await MainActor.run {
                    self.isSending = false
                    self.onToast(error.localizedDescription)
                }
            }
        }
    }

    public func respond(sessionId: Data, accept: Bool) {
        do {
            _ = try gatewayProvider()?.respondQuickDrop(sessionId: sessionId, accept: accept, saveDir: nil)
            refresh()
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func cancel(sessionId: Data) {
        try? gatewayProvider()?.cancelQuickDrop(sessionId: sessionId)
        refresh()
    }

    public func clearHistory() {
        gatewayProvider()?.clearQuickDropHistory()
        refresh()
    }
}
