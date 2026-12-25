import Foundation

/// Declarative Toolbox registry aligned with Desktop `toolbox/registry.rs` and Android `ToolboxRegistry.kt`.
public enum BlinkToolId: String, CaseIterable, Identifiable, Hashable {
    case quickDrop = "quickdrop"
    case totp = "totp"
    case clipboard = "clipboard"

    public var id: String { rawValue }
}

public struct BlinkToolStatusSummary: Equatable {
    public let badgeCount: Int
    public let badge: String?
    public let badgeGreen: Bool
    public let footer: String

    public init(badgeCount: Int = 0, badge: String? = nil, badgeGreen: Bool, footer: String) {
        self.badgeCount = badgeCount
        self.badge = badge
        self.badgeGreen = badgeGreen
        self.footer = footer
    }
}

public struct BlinkToolDescriptor: Identifiable {
    public let id: BlinkToolId
    public let icon: String
    public let title: (BlinkStrings) -> String
    public let desc: (BlinkStrings) -> String
    public let status: (Int, Int, Int, Bool, BlinkStrings) -> BlinkToolStatusSummary

    public init(
        id: BlinkToolId,
        icon: String,
        title: @escaping (BlinkStrings) -> String,
        desc: @escaping (BlinkStrings) -> String,
        status: @escaping (Int, Int, Int, Bool, BlinkStrings) -> BlinkToolStatusSummary
    ) {
        self.id = id
        self.icon = icon
        self.title = title
        self.desc = desc
        self.status = status
    }
}

public enum BlinkToolboxRegistry {
    public static let tools: [BlinkToolDescriptor] = [
        BlinkToolDescriptor(
            id: .quickDrop,
            icon: "bolt",
            title: { $0.toolQuickDropTitle },
            desc: { $0.toolQuickDropDesc },
            status: { onlinePeers, _, _, _, strings in
                BlinkToolStatusSummary(
                    badgeCount: onlinePeers,
                    badgeGreen: onlinePeers > 0,
                    footer: onlinePeers > 0 ? "\(onlinePeers) \(strings.onlineSuffix)" : strings.noOnlineLabel
                )
            }
        ),
        BlinkToolDescriptor(
            id: .totp,
            icon: "key.fill",
            title: { $0.toolTotpTitle },
            desc: { $0.toolTotpDesc },
            status: { _, totpCount, _, _, _ in
                BlinkToolStatusSummary(
                    badgeCount: totpCount,
                    badgeGreen: totpCount > 0,
                    footer: "\(totpCount)"
                )
            }
        ),
        BlinkToolDescriptor(
            id: .clipboard,
            icon: "doc.on.clipboard",
            title: { $0.toolClipboardTitle },
            desc: { $0.toolClipboardDesc },
            status: { _, _, clipCount, autoSync, _ in
                BlinkToolStatusSummary(
                    badgeCount: clipCount,
                    badgeGreen: autoSync,
                    footer: "\(clipCount)"
                )
            }
        )
    ]

    public static func descriptor(for rawId: String) -> BlinkToolDescriptor? {
        guard let toolId = BlinkToolId(rawValue: rawId) else { return nil }
        return tools.first { $0.id == toolId }
    }
}
