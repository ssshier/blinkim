import Combine
import Foundation

@MainActor
public final class TotpStore: ObservableObject {
    @Published public var codes: [FfiTotpCodeView] = []

    private let gatewayProvider: () -> BlinkEngineGateway?
    private let stringsProvider: () -> BlinkStrings
    private let onCopyLocal: (String) -> Void
    private let onToast: (String) -> Void

    public init(
        gatewayProvider: @escaping () -> BlinkEngineGateway?,
        stringsProvider: @escaping () -> BlinkStrings = { .forLocale(.zhCN) },
        onCopyLocal: @escaping (String) -> Void,
        onToast: @escaping (String) -> Void
    ) {
        self.gatewayProvider = gatewayProvider
        self.stringsProvider = stringsProvider
        self.onCopyLocal = onCopyLocal
        self.onToast = onToast
    }

    public func refresh(nowSecs: UInt64 = UInt64(Date().timeIntervalSince1970)) {
        guard let engine = gatewayProvider() else { return }
        let latest = engine.listTotpCodes(nowSecs: nowSecs)
        if latest != codes {
            codes = latest
        }
    }

    public func refreshIfNonEmpty(nowSecs: UInt64 = UInt64(Date().timeIntervalSince1970)) {
        guard !codes.isEmpty else { return }
        refresh(nowSecs: nowSecs)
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
                onToast(stringsProvider().totpImportedToast(report?.imported ?? 0))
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

    public func exportUrisToClipboard() {
        guard let engine = gatewayProvider() else { return }
        do {
            let uris = try engine.exportTotpUris()
            if uris.isEmpty {
                onToast(stringsProvider().totpNoEntriesToast)
                return
            }
            let joined = uris.joined(separator: "\n")
            engine.suppressClipboardSyncText(text: joined)
            onCopyLocal(joined)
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
        onToast(stringsProvider().totpBatchImportToast(imported: imported, dup: dup, invalid: invalid))
    }
}
