import Combine
import Foundation

@MainActor
public final class TotpStore: ObservableObject {
    @Published public var codes: [FfiTotpCodeView] = []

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

    public func refresh(nowSecs: UInt64 = UInt64(Date().timeIntervalSince1970)) {
        guard let engine = gatewayProvider() else { return }
        codes = engine.listTotpCodes(nowSecs: nowSecs)
    }

    public func addManual(issuer: String, account: String, secret: String, note: String) {
        do {
            _ = try gatewayProvider()?.addTotpManual(
                issuer: issuer,
                account: account,
                secretBase32: secret,
                algorithm: .sha1,
                digits: 6,
                period: 30,
                note: note
            )
            refresh()
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func addFromUri(_ uri: String) {
        do {
            if uri.lowercased().hasPrefix("otpauth-migration://") {
                let report = try gatewayProvider()?.importGoogleAuthenticatorMigration(uri: uri)
                onToast("Imported \(report?.imported ?? 0)")
            } else {
                _ = try gatewayProvider()?.addTotpFromUri(uri: uri, issuerOverride: nil, accountOverride: nil, note: "")
            }
            refresh()
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func delete(id: Data) {
        do {
            try gatewayProvider()?.deleteTotpEntry(id: id)
            refresh()
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func togglePin(_ item: FfiTotpCodeView) {
        do {
            _ = try gatewayProvider()?.updateTotpEntry(
                id: item.id,
                issuer: item.issuer,
                account: item.account,
                note: item.note,
                pinned: !item.pinned
            )
            refresh()
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func copySensitiveCode(_ code: String) {
        gatewayProvider()?.suppressClipboardSyncText(text: code)
        onCopyLocal(code)
    }

    public func syncNow() {
        gatewayProvider()?.syncTotpVaultNow()
        refresh()
    }

    public func exportBackupURL(passphrase: String, includeIdentity: Bool) -> URL? {
        guard let engine = gatewayProvider() else { return nil }
        do {
            let data = try engine.exportTotpBackup(passphrase: passphrase, includeIdentity: includeIdentity)
            let url = FileManager.default.temporaryDirectory
                .appendingPathComponent("blinkim-2fa-backup.blinkbackup")
            try data.write(to: url, options: .atomic)
            return url
        } catch {
            onToast(error.localizedDescription)
            return nil
        }
    }

    public func importBackupFile(url: URL, passphrase: String) {
        guard let engine = gatewayProvider() else { return }
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        do {
            let data = try Data(contentsOf: url)
            let report = try engine.importTotpBackup(archive: data, passphrase: passphrase)
            refresh()
            onToast("Imported \(report.imported) · dup \(report.skippedDuplicates) · invalid \(report.skippedInvalid)")
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func exportUrisToClipboard() {
        guard let engine = gatewayProvider() else { return }
        do {
            let uris = try engine.exportTotpUris()
            if uris.isEmpty {
                onToast("No TOTP entries")
                return
            }
            onCopyLocal(uris.joined(separator: "\n"))
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func importBatchText(_ raw: String) {
        guard let engine = gatewayProvider() else { return }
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
        refresh()
        onToast("Imported \(imported) · dup \(dup) · invalid \(invalid)")
    }
}
