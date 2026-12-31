import Foundation
import Security
#if canImport(UIKit)
import UIKit
#endif

/// iOS PlatformAdapters implementation:
/// - Stores Ed25519/X25519 identity secret in iOS Keychain (`kSecClassGenericPassword`)
/// - Uses manual-trigger UIPasteboard access to avoid iOS 16+ unsolicited paste banners
public final class BlinkIosAdapters: FfiPlatformAdapters, @unchecked Sendable {
    private let service = "dev.blinkim.identity"
    private let account = "device_secret_v1"

    public init() {}

    public func loadIdentitySecret() -> Data? {
        #if targetEnvironment(simulator)
        // Prefer the container-local simulator key file when present so adding/changing
        // entitlements (e.g. App Groups for Share Extension) never strands an existing
        // simulator `blinkim.db` behind a newly created Keychain identity.
        if let url = simulatorFallbackKeyURL(),
           let data = try? Data(contentsOf: url),
           !data.isEmpty {
            return data
        }
        #endif

        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne
        ]
        var result: AnyObject?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        if status == errSecSuccess, let data = result as? Data {
            return data
        }
        return nil
    }

    public func saveIdentitySecret(bytes: Data) throws {
        #if targetEnvironment(simulator)
        if let url = simulatorFallbackKeyURL() {
            try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            try bytes.write(to: url, options: [.atomic])
            try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
        }
        #endif

        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account
        ]
        SecItemDelete(query as CFDictionary)
        var add = query
        add[kSecValueData as String] = bytes
        add[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        let status = SecItemAdd(add as CFDictionary, nil)
        if status == errSecSuccess {
            return
        }
        #if targetEnvironment(simulator)
        // Unsigned simulator builds return -34018 (errSecMissingEntitlement) without Keychain entitlements.
        if status == errSecMissingEntitlement {
            return
        }
        #endif
        throw FfiBlinkError.Failure(reason: "Keychain save failed: \(status)")
    }

    #if targetEnvironment(simulator)
    private func simulatorFallbackKeyURL() -> URL? {
        let fm = FileManager.default
        guard let appSupport = try? fm.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true) else {
            return nil
        }
        return appSupport.appendingPathComponent("BlinkIM", isDirectory: true)
            .appendingPathComponent("sim_identity_secret.key")
    }
    #endif

    public func readClipboardText() throws -> String {
        #if canImport(UIKit)
        return UIPasteboard.general.string ?? ""
        #else
        return ""
        #endif
    }

    public func writeClipboardText(text: String) throws {
        #if canImport(UIKit)
        UIPasteboard.general.string = text
        #endif
    }
}
