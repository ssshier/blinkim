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
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne
        ]
        var result: AnyObject?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        return status == errSecSuccess ? (result as? Data) : nil
    }

    public func saveIdentitySecret(bytes: Data) throws {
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
        guard status == errSecSuccess else {
            throw FfiBlinkError.Failure(reason: "Keychain save failed: \(status)")
        }
    }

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
