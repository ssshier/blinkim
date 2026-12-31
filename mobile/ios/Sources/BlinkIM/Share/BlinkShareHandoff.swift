import Foundation
import SwiftUI

public enum BlinkShareConstants {
    public static let appGroupId = "group.dev.blinkim.ios"
    public static let urlScheme = "blinkim"
    public static let shareHost = "share"
    public static let batchQueryItem = "batch"
    public static let maxSharedFiles = 50
    public static let staleBatchTTLSeconds: TimeInterval = 3600
}

public enum BlinkSharedTrustLevel: String, Codable, Sendable {
    case selfCluster
    case verified
    case unverified
}

public struct BlinkSharedPeer: Codable, Identifiable, Equatable, Sendable {
    public let deviceIdHex: String
    public let nickname: String
    public let osName: String
    public let trustLevel: BlinkSharedTrustLevel
    public let online: Bool
    public let lastIp: String?

    public var id: String { deviceIdHex }

    public var deviceIdData: Data? {
        Data(blinkHexString: deviceIdHex)
    }

    public init(
        deviceIdHex: String,
        nickname: String,
        osName: String,
        trustLevel: BlinkSharedTrustLevel,
        online: Bool,
        lastIp: String?
    ) {
        self.deviceIdHex = deviceIdHex
        self.nickname = nickname
        self.osName = osName
        self.trustLevel = trustLevel
        self.online = online
        self.lastIp = lastIp
    }
}

public enum BlinkShareTargetMode: String, Codable, Hashable, Sendable {
    case quickDrop
    case myDevices
}

public enum BlinkShareItemKind: String, Codable, Sendable {
    case image
    case video
    case file
    case url
    case text
}

public struct BlinkShareItemMeta: Codable, Identifiable, Equatable, Sendable {
    public let id: String
    public let fileName: String
    public let byteSize: UInt64
    public let kind: BlinkShareItemKind

    public init(id: String = UUID().uuidString, fileName: String, byteSize: UInt64, kind: BlinkShareItemKind) {
        self.id = id
        self.fileName = fileName
        self.byteSize = byteSize
        self.kind = kind
    }
}

public struct BlinkShareManifest: Codable, Equatable, Sendable {
    public let batchId: String
    public let createdAtEpochMs: Int64
    public let mode: BlinkShareTargetMode
    public let targetDeviceIdHex: String?
    public let items: [BlinkShareItemMeta]
    public let textContent: String?

    public init(
        batchId: String,
        createdAtEpochMs: Int64 = Int64(Date().timeIntervalSince1970 * 1000),
        mode: BlinkShareTargetMode,
        targetDeviceIdHex: String? = nil,
        items: [BlinkShareItemMeta],
        textContent: String? = nil
    ) {
        self.batchId = batchId
        self.createdAtEpochMs = createdAtEpochMs
        self.mode = mode
        self.targetDeviceIdHex = targetDeviceIdHex
        self.items = items
        self.textContent = textContent
    }

    public var totalBytes: UInt64 {
        items.reduce(0) { $0 + $1.byteSize }
    }
}

public struct BlinkShareBatch: Identifiable, Equatable {
    public let manifest: BlinkShareManifest
    public let directoryURL: URL
    public let fileURLs: [URL]

    public var id: String { manifest.batchId }

    public init(manifest: BlinkShareManifest, directoryURL: URL, fileURLs: [URL]) {
        self.manifest = manifest
        self.directoryURL = directoryURL
        self.fileURLs = fileURLs
    }
}

// MARK: - App Group Shared Defaults

public enum BlinkSharedDefaults {
    private static let keyThemeMode = "blink.shared.themeMode"
    private static let keyAccent = "blink.shared.accent"
    private static let keyLocale = "blink.shared.locale"
    private static let keyPeers = "blink.shared.peers"

    public static var defaults: UserDefaults {
        UserDefaults(suiteName: BlinkShareConstants.appGroupId) ?? .standard
    }

    public static func savePreferences(themeMode: BlinkThemeMode, accent: BlinkAccent, locale: BlinkLocale) {
        let ud = defaults
        ud.set(themeMode.rawValue, forKey: keyThemeMode)
        ud.set(accent.rawValue, forKey: keyAccent)
        ud.set(locale.rawValue, forKey: keyLocale)
    }

    public static func loadPreferences() -> (themeMode: BlinkThemeMode, accent: BlinkAccent, locale: BlinkLocale) {
        let ud = defaults
        let mode = BlinkThemeMode(rawValue: ud.string(forKey: keyThemeMode) ?? "") ?? .system
        let accent = BlinkAccent(rawValue: ud.string(forKey: keyAccent) ?? "") ?? .daiqing
        let locale = BlinkLocale(rawValue: ud.string(forKey: keyLocale) ?? "") ?? .zhCN
        return (mode, accent, locale)
    }

    public static func savePeers(_ peers: [BlinkSharedPeer]) {
        guard let data = try? JSONEncoder().encode(peers) else { return }
        defaults.set(data, forKey: keyPeers)
    }

    public static func loadPeers() -> [BlinkSharedPeer] {
        guard let data = defaults.data(forKey: keyPeers),
              let peers = try? JSONDecoder().decode([BlinkSharedPeer].self, from: data) else {
            return []
        }
        return peers
    }
}

// MARK: - App Group Staged File Queue

public enum BlinkShareQueue {
    private static let queueDirName = "BlinkShareQueue"
    private static let manifestName = "manifest.json"
    private static let filesDirName = "files"

    public static func rootDirectory(baseURL: URL? = nil) -> URL {
        let base = baseURL
            ?? FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: BlinkShareConstants.appGroupId)
            ?? FileManager.default.temporaryDirectory
        let dir = base.appendingPathComponent(queueDirName, isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }

    public static func batchDirectory(batchId: String, baseURL: URL? = nil) -> URL {
        rootDirectory(baseURL: baseURL).appendingPathComponent(batchId, isDirectory: true)
    }

    public static func filesDirectory(batchId: String, baseURL: URL? = nil) -> URL {
        let dir = batchDirectory(batchId: batchId, baseURL: baseURL).appendingPathComponent(filesDirName, isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }

    public static func saveManifest(_ manifest: BlinkShareManifest, baseURL: URL? = nil) throws {
        let dir = batchDirectory(batchId: manifest.batchId, baseURL: baseURL)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let data = try JSONEncoder().encode(manifest)
        try data.write(to: dir.appendingPathComponent(manifestName), options: .atomic)
    }

    public static func loadBatch(batchId: String, baseURL: URL? = nil) -> BlinkShareBatch? {
        let dir = batchDirectory(batchId: batchId, baseURL: baseURL)
        let manifestURL = dir.appendingPathComponent(manifestName)
        guard let data = try? Data(contentsOf: manifestURL),
              let manifest = try? JSONDecoder().decode(BlinkShareManifest.self, from: data) else {
            return nil
        }
        let fDir = dir.appendingPathComponent(filesDirName, isDirectory: true)
        let fileURLs: [URL] = manifest.items.compactMap { item in
            let url = fDir.appendingPathComponent(item.fileName)
            return FileManager.default.fileExists(atPath: url.path) ? url : nil
        }
        return BlinkShareBatch(manifest: manifest, directoryURL: dir, fileURLs: fileURLs)
    }

    public static func loadLatestPendingBatch(baseURL: URL? = nil) -> BlinkShareBatch? {
        let root = rootDirectory(baseURL: baseURL)
        guard let entries = try? FileManager.default.contentsOfDirectory(
            at: root,
            includingPropertiesForKeys: [.isDirectoryKey],
            options: [.skipsHiddenFiles]
        ) else {
            return nil
        }
        let batches = entries.compactMap { loadBatch(batchId: $0.lastPathComponent, baseURL: baseURL) }
        return batches.sorted { $0.manifest.createdAtEpochMs > $1.manifest.createdAtEpochMs }.first
    }

    /// Removes `manifest.json` immediately so the batch is never consumed twice across
    /// `.onOpenURL` / `.active` / `.task`, while keeping staged files intact for in-flight
    /// async transfers until `pruneStaleBatches` removes the directory after TTL.
    public static func markBatchConsumed(batchId: String, baseURL: URL? = nil) {
        let manifestURL = batchDirectory(batchId: batchId, baseURL: baseURL)
            .appendingPathComponent(manifestName)
        try? FileManager.default.removeItem(at: manifestURL)
    }

    public static func deleteBatch(batchId: String, baseURL: URL? = nil) {
        let dir = batchDirectory(batchId: batchId, baseURL: baseURL)
        try? FileManager.default.removeItem(at: dir)
    }

    public static func pruneStaleBatches(
        olderThanSeconds ttl: TimeInterval = BlinkShareConstants.staleBatchTTLSeconds,
        now: Date = Date(),
        baseURL: URL? = nil
    ) {
        let root = rootDirectory(baseURL: baseURL)
        guard let entries = try? FileManager.default.contentsOfDirectory(
            at: root,
            includingPropertiesForKeys: [.contentModificationDateKey],
            options: [.skipsHiddenFiles]
        ) else {
            return
        }
        let cutoffMs = Int64((now.timeIntervalSince1970 - ttl) * 1000)
        for entry in entries {
            if let batch = loadBatch(batchId: entry.lastPathComponent, baseURL: baseURL) {
                if batch.manifest.createdAtEpochMs < cutoffMs {
                    try? FileManager.default.removeItem(at: entry)
                }
            } else if let attrs = try? entry.resourceValues(forKeys: [.contentModificationDateKey]),
                      let mod = attrs.contentModificationDate,
                      now.timeIntervalSince(mod) > ttl {
                try? FileManager.default.removeItem(at: entry)
            }
        }
    }

    public static func sanitizeFileName(_ raw: String, fallbackExtension: String = "bin") -> String {
        let illegal = CharacterSet(charactersIn: "/\\:*?\"<>|\0")
        let base = (raw as NSString).lastPathComponent
            .components(separatedBy: illegal)
            .joined(separator: "_")
            .trimmingCharacters(in: .whitespacesAndNewlines)
        if base.isEmpty || base == "." || base == ".." {
            return "shared-\(UUID().uuidString.prefix(8)).\(fallbackExtension)"
        }
        return base
    }

    public static func buildShareURL(batchId: String) -> URL? {
        var comps = URLComponents()
        comps.scheme = BlinkShareConstants.urlScheme
        comps.host = BlinkShareConstants.shareHost
        comps.queryItems = [URLQueryItem(name: BlinkShareConstants.batchQueryItem, value: batchId)]
        return comps.url
    }

    public static func parseBatchId(from url: URL) -> String? {
        guard url.scheme?.lowercased() == BlinkShareConstants.urlScheme,
              url.host?.lowercased() == BlinkShareConstants.shareHost,
              let comps = URLComponents(url: url, resolvingAgainstBaseURL: false),
              let batchId = comps.queryItems?.first(where: { $0.name == BlinkShareConstants.batchQueryItem })?.value,
              !batchId.isEmpty,
              !batchId.contains("/"),
              !batchId.contains("..") else {
            return nil
        }
        return batchId
    }
}

// MARK: - Hex Helpers

public extension Data {
    var blinkHexString: String {
        map { String(format: "%02x", $0) }.joined()
    }

    init?(blinkHexString: String) {
        let clean = blinkHexString.trimmingCharacters(in: .whitespacesAndNewlines)
        guard clean.count % 2 == 0, !clean.isEmpty else { return nil }
        var out = Data(capacity: clean.count / 2)
        var idx = clean.startIndex
        while idx < clean.endIndex {
            let next = clean.index(idx, offsetBy: 2)
            guard let byte = UInt8(clean[idx..<next], radix: 16) else { return nil }
            out.append(byte)
            idx = next
        }
        self = out
    }
}

// MARK: - Localized Copy for Share Extension & Handoff Sheet

public struct BlinkShareCopy {
    public let title: String
    public let subtitle: String
    public let preparing: String
    public let emptyPayload: String
    public let modeQuickDrop: String
    public let modeMyDevices: String
    public let selectTargetHeader: String
    public let noCachedDevicesHint: String
    public let myDevicesHint: String
    public let sendNow: String
    public let continueInApp: String
    public let sentToMyDevicesToast: String
    public let startedQuickDropToast: (String) -> String
    public let itemCountLabel: (Int) -> String
    public let sendToDevice: (String) -> String

    public static func forLocale(_ locale: BlinkLocale) -> BlinkShareCopy {
        switch locale {
        case .zhCN:
            return BlinkShareCopy(
                title: "BlinkIM 快传",
                subtitle: "局域网端到端加密直传",
                preparing: "正在准备分享内容...",
                emptyPayload: "未检测到可分享的文件或文本",
                modeQuickDrop: "局域网快传",
                modeMyDevices: "我的设备",
                selectTargetHeader: "选择接收设备",
                noCachedDevicesHint: "点击下方按钮将自动打开 BlinkIM 并搜索局域网在线设备",
                myDevicesHint: "将加密发送到你的「我的设备」专属会话，并自动同步到你的其他设备",
                sendNow: "立即发送",
                continueInApp: "在 BlinkIM 中选择设备",
                sentToMyDevicesToast: "已发送到我的设备",
                startedQuickDropToast: { "已开始快传给 \($0)" },
                itemCountLabel: { "\($0) 项内容" },
                sendToDevice: { "发送给 \($0)" }
            )
        case .enUS:
            return BlinkShareCopy(
                title: "BlinkIM Drop",
                subtitle: "Encrypted LAN direct transfer",
                preparing: "Preparing shared items...",
                emptyPayload: "No shareable files or text found",
                modeQuickDrop: "Quick Drop",
                modeMyDevices: "My Devices",
                selectTargetHeader: "Select Target Device",
                noCachedDevicesHint: "Continue to open BlinkIM and discover online LAN devices",
                myDevicesHint: "Send encrypted directly to your personal My Devices channel across your devices",
                sendNow: "Send Now",
                continueInApp: "Continue in BlinkIM",
                sentToMyDevicesToast: "Sent to My Devices",
                startedQuickDropToast: { "Sending via Quick Drop to \($0)" },
                itemCountLabel: { $0 == 1 ? "1 item" : "\($0) items" },
                sendToDevice: { "Send to \($0)" }
            )
        case .jaJP:
            return BlinkShareCopy(
                title: "BlinkIM クイック送信",
                subtitle: "LAN 暗号化ダイレクト転送",
                preparing: "共有アイテムを準備中...",
                emptyPayload: "共有可能なファイルまたはテキストがありません",
                modeQuickDrop: "クイック送信",
                modeMyDevices: "自分の端末",
                selectTargetHeader: "送信先デバイスを選択",
                noCachedDevicesHint: "BlinkIM を開いてオンラインの LAN デバイスを検索します",
                myDevicesHint: "暗号化して「自分の端末」チャンネルへ送信し、他の端末と同期します",
                sendNow: "今すぐ送信",
                continueInApp: "BlinkIM でデバイスを選択",
                sentToMyDevicesToast: "自分の端末に送信しました",
                startedQuickDropToast: { "\($0) へクイック送信を開始しました" },
                itemCountLabel: { "\($0) 件のアイテム" },
                sendToDevice: { "\($0) に送信" }
            )
        case .koKR:
            return BlinkShareCopy(
                title: "BlinkIM 빠른 전송",
                subtitle: "LAN 종단간 암호화 직접 전송",
                preparing: "공유 항목 준비 중...",
                emptyPayload: "공유할 파일이나 텍스트가 없습니다",
                modeQuickDrop: "빠른 전송",
                modeMyDevices: "내 기기",
                selectTargetHeader: "받는 기기 선택",
                noCachedDevicesHint: "BlinkIM을 열어 온라인 LAN 기기를 검색합니다",
                myDevicesHint: "암호화하여 내 기기 전용 채널로 보내고 다른 기기와 동기화합니다",
                sendNow: "지금 보내기",
                continueInApp: "BlinkIM에서 기기 선택",
                sentToMyDevicesToast: "내 기기로 보냈습니다",
                startedQuickDropToast: { "\($0) 기기로 빠른 전송을 시작했습니다" },
                itemCountLabel: { "\($0)개 항목" },
                sendToDevice: { "\($0)에게 보내기" }
            )
        }
    }
}
