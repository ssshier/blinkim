import Combine
import Foundation

@MainActor
public final class ClipboardStore: ObservableObject {
    @Published public var items: [FfiClipboardItemRecord] = []
    @Published public var autoSync: Bool = false
    @Published public var deviceName: String = "iPhone"
    @Published public var storageStats: FfiBlobStorageStats?
    @Published public var isCleaningCache: Bool = false

    private let gatewayProvider: () -> BlinkEngineGateway?
    private let onCopyLocal: (String) -> Void
    private let onToast: (String) -> Void

    public init(
        gatewayProvider: @escaping () -> BlinkEngineGateway?,
        onCopyLocal: @escaping (String) -> Void,
        onToast: @escaping (String) -> Void
    ) {
        self.gatewayProvider = gatewayProvider
        self.onCopyLocal = onCopyLocal
        self.onToast = onToast
    }

    public func refresh() {
        guard let engine = gatewayProvider() else { return }
        items = (try? engine.listClipboardItems(limit: 200)) ?? items
        storageStats = try? engine.blobStorageStats()
    }

    public func loadInitialSettings() {
        guard let engine = gatewayProvider() else { return }
        autoSync = engine.autoClipboardSync()
        deviceName = engine.deviceName()
    }

    public func copyFullText(hash: Data?, fallback: String) {
        if let hash = hash,
           let full = try? gatewayProvider()?.readClipboardFullText(hash: hash),
           !full.isEmpty {
            onCopyLocal(full)
        } else {
            onCopyLocal(fallback)
        }
    }

    public func setAutoSync(_ enabled: Bool) {
        gatewayProvider()?.setAutoClipboardSync(enabled: enabled)
        autoSync = enabled
    }

    public func setDeviceName(_ newName: String?) {
        do {
            if let updated = try gatewayProvider()?.setDeviceName(name: newName) {
                deviceName = updated
            }
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func cleanCache() {
        guard let engine = gatewayProvider() else { return }
        isCleaningCache = true
        Task.detached {
            do {
                let report = try engine.runBlobGc(maxManagedBytes: 1024 * 1024 * 1024, minOrphanAgeSecs: 0)
                let stats = try engine.blobStorageStats()
                await MainActor.run {
                    self.storageStats = stats
                    self.isCleaningCache = false
                    self.onToast("Freed \(formatBlinkBytes(report.freedBytes))")
                }
            } catch {
                await MainActor.run {
                    self.isCleaningCache = false
                    self.onToast(error.localizedDescription)
                }
            }
        }
    }
}
