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
        return blinkReadRichClipboardText()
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

/// Converts optional clipboard HTML or RTF payload into basic Markdown via Rust FFI,
/// falling back to `plainText` when no semantic rich formatting is present.
func blinkConvertRichPasteItem(htmlData: Data?, rtfData: Data?, plainText: String) -> String {
    if let htmlData, let html = String(data: htmlData, encoding: .utf8), !html.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
        return ffiHtmlToMarkdown(html: html, plainFallback: plainText)
    }
    if let rtfData, !rtfData.isEmpty,
       let attr = try? NSAttributedString(
           data: rtfData,
           options: [.documentType: NSAttributedString.DocumentType.rtf],
           documentAttributes: nil
       ),
       attr.length > 0 {
        let semanticHtml = blinkAttributedStringToSemanticHtml(attr)
        if !semanticHtml.isEmpty {
            return ffiHtmlToMarkdown(html: semanticHtml, plainFallback: plainText)
        }
    }
    return plainText
}

private func blinkEscapeHtml(_ raw: String) -> String {
    raw
        .replacingOccurrences(of: "&", with: "&amp;")
        .replacingOccurrences(of: "<", with: "&lt;")
        .replacingOccurrences(of: ">", with: "&gt;")
        .replacingOccurrences(of: "\"", with: "&quot;")
}

private func blinkAttributedStringToSemanticHtml(_ attr: NSAttributedString) -> String {
    let full = NSRange(location: 0, length: attr.length)
    var out = "<p>"
    attr.enumerateAttributes(in: full, options: []) { attrs, range, _ in
        let rawSlice = (attr.string as NSString).substring(with: range)
        guard !rawSlice.isEmpty else { return }
        var piece = blinkEscapeHtml(rawSlice).replacingOccurrences(of: "\n", with: "<br>")

        #if canImport(UIKit)
        if let font = attrs[.font] as? UIFont {
            let traits = font.fontDescriptor.symbolicTraits
            let lowerName = font.fontName.lowercased()
            let isMono = traits.contains(.traitMonoSpace) || lowerName.contains("mono") || lowerName.contains("courier") || lowerName.contains("menlo")
            let isBold = traits.contains(.traitBold) || lowerName.contains("bold")
            let isItalic = traits.contains(.traitItalic) || lowerName.contains("italic") || lowerName.contains("oblique")
            if isMono {
                piece = "<code>\(piece)</code>"
            } else {
                if isItalic { piece = "<em>\(piece)</em>" }
                if isBold { piece = "<strong>\(piece)</strong>" }
            }
        }
        #endif

        if let strike = attrs[.strikethroughStyle] as? Int, strike != 0 {
            piece = "<del>\(piece)</del>"
        }
        if let link = attrs[.link] {
            let urlStr: String? = (link as? URL)?.absoluteString ?? (link as? String)
            if let urlStr, !urlStr.isEmpty {
                piece = "<a href=\"\(blinkEscapeHtml(urlStr))\">\(piece)</a>"
            }
        }
        out += piece
    }
    out += "</p>"
    return out
}

#if canImport(UIKit)
private func blinkExtractPasteData(_ raw: Any?) -> Data? {
    if let data = raw as? Data { return data }
    if let str = raw as? String { return str.data(using: .utf8) }
    return nil
}

private func blinkExtractPasteString(_ raw: Any?) -> String? {
    if let str = raw as? String { return str }
    if let data = raw as? Data { return String(data: data, encoding: .utf8) }
    return nil
}

/// Reads `UIPasteboard` in a single access (avoiding duplicate iOS 16+ paste prompts)
/// and converts `public.html` / `public.rtf` into basic Markdown when semantic formatting exists.
func blinkReadRichClipboardText(from pasteboard: UIPasteboard = .general) -> String {
    guard let item = pasteboard.items.first else {
        return pasteboard.string ?? ""
    }
    let plain = blinkExtractPasteString(item["public.utf8-plain-text"])
        ?? blinkExtractPasteString(item["public.plain-text"])
        ?? ""
    let htmlData = blinkExtractPasteData(item["public.html"])
    let rtfData = htmlData == nil ? blinkExtractPasteData(item["public.rtf"]) : nil
    return blinkConvertRichPasteItem(htmlData: htmlData, rtfData: rtfData, plainText: plain)
}

/// Returns converted Markdown only when rich HTML/RTF on the pasteboard produced a richer result
/// than plain text; returns `nil` so standard `UITextView.paste(_:)` handles plain text natively.
func blinkReadRichPasteOverride(from pasteboard: UIPasteboard = .general) -> String? {
    guard let item = pasteboard.items.first else { return nil }
    let htmlData = blinkExtractPasteData(item["public.html"])
    let rtfData = htmlData == nil ? blinkExtractPasteData(item["public.rtf"]) : nil
    guard htmlData != nil || rtfData != nil else { return nil }
    let plain = blinkExtractPasteString(item["public.utf8-plain-text"])
        ?? blinkExtractPasteString(item["public.plain-text"])
        ?? ""
    let converted = blinkConvertRichPasteItem(htmlData: htmlData, rtfData: rtfData, plainText: plain)
    guard !converted.isEmpty, converted != plain else { return nil }
    return converted
}
#endif
