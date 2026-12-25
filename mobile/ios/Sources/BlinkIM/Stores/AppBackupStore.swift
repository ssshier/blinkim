import Combine
import Foundation

public enum AppBackupValidationError: Equatable {
    case tooShort
    case mismatch
}

/// Validates a backup passphrase using Unicode character count after trimming whitespace.
public func validateAppBackupPassphrase(_ passphrase: String, confirm: String? = nil) -> AppBackupValidationError? {
    let trimmed = passphrase.trimmingCharacters(in: .whitespacesAndNewlines)
    if trimmed.count < 8 {
        return .tooShort
    }
    if let confirm = confirm, passphrase != confirm {
        return .mismatch
    }
    return nil
}

private struct UncheckedSendableBox<T>: @unchecked Sendable {
    let value: T
}

/// Manages app-level `.blinkbackup` v2 (BLINKBK2) export, inspection, merge restore, and identity replacement.
/// Heavy PBKDF2 and streaming file I/O execute off the main actor so UI spinners stay responsive.
@MainActor
public final class AppBackupStore: ObservableObject {
    @Published public var isProcessing: Bool = false
    @Published public var lastSummary: FfiAppBackupSummary?
    @Published public var inspectedSummary: FfiAppBackupSummary?
    @Published public var inspectedFileName: String?
    @Published public var lastReport: FfiAppRestoreReport?
    @Published public var restartRequired: Bool = false
    @Published public var errorMessage: String?

    private let gatewayProvider: () -> BlinkEngineGateway?
    private let dataDirProvider: () -> String
    private let stringsProvider: () -> BlinkStrings
    private let onAfterMerge: () -> Void
    private let onWillShutdown: () -> Void
    private let onToast: (String) -> Void
    private var inspectedTempURL: URL?

    public init(
        gatewayProvider: @escaping () -> BlinkEngineGateway?,
        dataDirProvider: @escaping () -> String,
        stringsProvider: @escaping () -> BlinkStrings,
        onAfterMerge: @escaping () -> Void,
        onWillShutdown: @escaping () -> Void = {},
        onToast: @escaping (String) -> Void
    ) {
        self.gatewayProvider = gatewayProvider
        self.dataDirProvider = dataDirProvider
        self.stringsProvider = stringsProvider
        self.onAfterMerge = onAfterMerge
        self.onWillShutdown = onWillShutdown
        self.onToast = onToast
    }

    public func clearInspection() {
        cleanupTempFile()
        inspectedSummary = nil
        inspectedFileName = nil
        errorMessage = nil
    }

    public func exportBackupURL(
        passphrase: String,
        includeIdentity: Bool,
        includeBlobs: Bool,
        includeClipboard: Bool
    ) async -> URL? {
        guard let gw = gatewayProvider() else { return nil }
        let s = stringsProvider()
        if validateAppBackupPassphrase(passphrase) != nil {
            errorMessage = s.appBackupPassphraseShort
            return nil
        }
        isProcessing = true
        errorMessage = nil
        defer { isProcessing = false }

        let nowMs = UInt64(Date().timeIntervalSince1970 * 1000)
        let filename = gw.defaultAppBackupFilename(deviceName: gw.deviceName(), exportedAtMs: nowMs)
        let outURL = FileManager.default.temporaryDirectory.appendingPathComponent(filename)
        let options = FfiAppBackupOptions(
            includeIdentity: includeIdentity,
            includeBlobs: includeBlobs,
            includeClipboard: includeClipboard
        )
        let gwBox = UncheckedSendableBox(value: gw)
        let optBox = UncheckedSendableBox(value: options)
        do {
            let summary = try await Task.detached(priority: .userInitiated) {
                try? FileManager.default.removeItem(at: outURL)
                return try gwBox.value.exportAppBackupToFile(
                    outputPath: outURL.path,
                    passphrase: passphrase,
                    options: optBox.value
                )
            }.value
            lastSummary = summary
            onToast(s.appBackupExportSuccess)
            return outURL
        } catch {
            try? FileManager.default.removeItem(at: outURL)
            errorMessage = error.localizedDescription
            onToast(error.localizedDescription)
            return nil
        }
    }

    public func inspectBackup(url: URL, passphrase: String) async {
        guard let gw = gatewayProvider() else { return }
        let s = stringsProvider()
        if validateAppBackupPassphrase(passphrase) != nil {
            errorMessage = s.appBackupPassphraseShort
            return
        }
        isProcessing = true
        errorMessage = nil
        defer { isProcessing = false }

        let gwBox = UncheckedSendableBox(value: gw)
        let stagedResult = await Task.detached(priority: .userInitiated) { () -> URL? in
            Self.stageSecurityScopedCopy(of: url)
        }.value
        guard let staged = stagedResult else {
            errorMessage = s.appBackupReadFailed
            onToast(s.appBackupReadFailed)
            return
        }
        cleanupTempFile()
        inspectedTempURL = staged
        inspectedFileName = url.lastPathComponent
        do {
            let summary = try await Task.detached(priority: .userInitiated) {
                try gwBox.value.inspectAppBackupFile(inputPath: staged.path, passphrase: passphrase)
            }.value
            inspectedSummary = summary
        } catch {
            // Keep staged temp copy so the user can fix the passphrase and retry without re-picking.
            inspectedSummary = nil
            errorMessage = error.localizedDescription
            onToast(error.localizedDescription)
        }
    }

    public func retryInspect(passphrase: String) async {
        guard let gw = gatewayProvider(), let staged = inspectedTempURL else { return }
        let s = stringsProvider()
        if validateAppBackupPassphrase(passphrase) != nil {
            errorMessage = s.appBackupPassphraseShort
            return
        }
        isProcessing = true
        errorMessage = nil
        defer { isProcessing = false }

        let gwBox = UncheckedSendableBox(value: gw)
        do {
            let summary = try await Task.detached(priority: .userInitiated) {
                try gwBox.value.inspectAppBackupFile(inputPath: staged.path, passphrase: passphrase)
            }.value
            inspectedSummary = summary
        } catch {
            inspectedSummary = nil
            errorMessage = error.localizedDescription
            onToast(error.localizedDescription)
        }
    }

    public func mergeInspectedBackup(passphrase: String) async -> Bool {
        guard let gw = gatewayProvider(), let staged = inspectedTempURL else { return false }
        let s = stringsProvider()
        if validateAppBackupPassphrase(passphrase) != nil {
            errorMessage = s.appBackupPassphraseShort
            return false
        }
        isProcessing = true
        errorMessage = nil
        defer { isProcessing = false }

        let gwBox = UncheckedSendableBox(value: gw)
        do {
            let report = try await Task.detached(priority: .userInitiated) {
                try gwBox.value.mergeAppBackupFile(inputPath: staged.path, passphrase: passphrase)
            }.value
            lastReport = report
            clearInspection()
            onAfterMerge()
            onToast(s.appBackupMergeSuccess)
            return true
        } catch {
            errorMessage = error.localizedDescription
            onToast(error.localizedDescription)
            return false
        }
    }

    public func replaceIdentityWithInspectedBackup(passphrase: String) async -> Bool {
        guard let gw = gatewayProvider(), let staged = inspectedTempURL else { return false }
        let s = stringsProvider()
        if validateAppBackupPassphrase(passphrase) != nil {
            errorMessage = s.appBackupPassphraseShort
            return false
        }
        isProcessing = true
        errorMessage = nil
        defer { isProcessing = false }

        let gwBox = UncheckedSendableBox(value: gw)
        let dataDir = dataDirProvider()
        let readFailed = s.appBackupReadFailed
        do {
            // Re-validate archive, passphrase, and identity BEFORE shutting down the live engine.
            let summary = try await Task.detached(priority: .userInitiated) {
                try gwBox.value.inspectAppBackupFile(
                    inputPath: staged.path,
                    passphrase: passphrase
                )
            }.value
            guard summary.includesIdentity else {
                errorMessage = readFailed
                onToast(readFailed)
                return false
            }
            onWillShutdown()
            let report = try await Task.detached(priority: .userInitiated) {
                gwBox.value.shutdown()
                return try gwBox.value.restoreAppBackupReplaceIdentity(
                    dataDir: dataDir,
                    archivePath: staged.path,
                    passphrase: passphrase
                )
            }.value
            lastReport = report
            restartRequired = true
            clearInspection()
            onToast(s.appBackupRestartNotice)
            return true
        } catch {
            errorMessage = error.localizedDescription
            onToast(error.localizedDescription)
            return false
        }
    }

    nonisolated private static func stageSecurityScopedCopy(of url: URL) -> URL? {
        let accessed = url.startAccessingSecurityScopedResource()
        defer {
            if accessed { url.stopAccessingSecurityScopedResource() }
        }
        let tempName = "blink-restore-\(UUID().uuidString).blinkbackup"
        let dst = FileManager.default.temporaryDirectory.appendingPathComponent(tempName)
        do {
            if FileManager.default.fileExists(atPath: dst.path) {
                try FileManager.default.removeItem(at: dst)
            }
            try FileManager.default.copyItem(at: url, to: dst)
            return dst
        } catch {
            return nil
        }
    }

    private func cleanupTempFile() {
        if let old = inspectedTempURL {
            try? FileManager.default.removeItem(at: old)
            inspectedTempURL = nil
        }
    }
}
