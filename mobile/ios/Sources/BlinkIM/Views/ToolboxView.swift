import SwiftUI

public struct ToolboxView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    private let columns = [
        GridItem(.flexible(), spacing: 12),
        GridItem(.flexible(), spacing: 12)
    ]

    @State private var pushedTool: BlinkToolId?

    public init() {}

    public var body: some View {
        NavigationStack {
            BlinkBackdrop {
                ScrollView {
                    VStack(alignment: .leading, spacing: 14) {
                        HStack(spacing: 10) {
                            BlinkSelfAvatar(size: 34)
                            Text(strings.toolboxTitle)
                                .font(.system(size: BlinkType.title, weight: .bold))
                                .foregroundStyle(pal.onSurface)
                            Text(vm.onlinePeerCount > 0 ? "\(vm.onlinePeerCount) \(strings.onlineSuffix)" : strings.noOnlineLabel)
                                .font(.system(size: BlinkType.caption, weight: .medium))
                                .foregroundStyle(pal.onSurfaceVariant)
                                .padding(.horizontal, 9)
                                .padding(.vertical, 3)
                                .background(Capsule().fill(pal.controlTrack))
                            Spacer()
                        }
                        .padding(.top, 4)

                        Text(strings.toolboxCategorySecuritySync)
                            .font(.system(size: BlinkType.meta, weight: .semibold))
                            .foregroundStyle(pal.onSurfaceVariant)
                            .padding(.horizontal, 2)

                        LazyVGrid(columns: columns, spacing: 12) {
                            ForEach(BlinkToolboxRegistry.tools) { tool in
                                let summary = tool.status(
                                    vm.onlinePeerCount,
                                    vm.totpCodes.count,
                                    vm.clipboardItems.count,
                                    vm.autoClipboardSync,
                                    strings
                                )
                                NavigationLink {
                                    toolDestination(for: tool.id)
                                } label: {
                                    toolCard(
                                        icon: tool.icon,
                                        title: tool.title(strings),
                                        desc: tool.desc(strings),
                                        badgeCount: summary.badgeCount,
                                        badge: summary.badge,
                                        badgeGreen: summary.badgeGreen,
                                        footer: summary.footer
                                    )
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }
                    .padding(.horizontal, 16)
                    .padding(.bottom, 96)
                }
            }
            .toolbar(.hidden, for: .navigationBar)
            .navigationDestination(item: $pushedTool) { tool in
                toolDestination(for: tool)
            }
            .onAppear {
                #if DEBUG
                if pushedTool == nil,
                   let raw = ProcessInfo.processInfo.environment["BLINK_TOOL"],
                   let tool = BlinkToolId(rawValue: raw) {
                    pushedTool = tool
                }
                #endif
            }
        }
    }

    @ViewBuilder
    private func toolDestination(for tool: BlinkToolId) -> some View {
        switch tool {
        case .quickDrop: QuickDropView()
        case .totp: TotpView()
        case .clipboard: ClipboardView()
        }
    }

    private func toolCard(
        icon: String,
        title: String,
        desc: String,
        badgeCount: Int,
        badge: String?,
        badgeGreen: Bool,
        footer: String
    ) -> some View {
        let badgeFg = badgeGreen ? pal.success : pal.onSurfaceVariant
        let badgeBg = badgeGreen ? pal.badgeBg(pal.success) : pal.controlTrack
        return BlinkGlassCard(cornerRadius: 18, padding: 14) {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Image(systemName: icon)
                        .font(.system(size: BlinkIcon.card, weight: .semibold))
                        .foregroundStyle(pal.primary)
                        .frame(width: 44, height: 44)
                        .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(pal.tintSoft))
                    Spacer()
                    if badgeCount > 0 {
                        BlinkCountBadge(
                            count: badgeCount,
                            containerColor: badgeBg,
                            contentColor: badgeFg,
                            size: 22,
                            fontSize: 11
                        )
                    } else if let badge {
                        Text(badge)
                            .font(.system(size: BlinkType.badge, weight: .bold))
                            .foregroundStyle(badgeFg)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 3)
                            .background(Capsule().fill(badgeBg))
                    }
                }

                Text(title)
                    .font(.system(size: BlinkType.heading, weight: .semibold))
                    .foregroundStyle(pal.onSurface)
                    .lineLimit(1)

                Text(desc)
                    .font(.system(size: BlinkType.caption))
                    .foregroundStyle(pal.onSurfaceVariant)
                    .lineLimit(2)
                    .frame(minHeight: 34, alignment: .topLeading)

                HStack {
                    Text(footer)
                        .font(.system(size: BlinkType.caption, weight: .medium))
                        .foregroundStyle(pal.onSurfaceVariant)
                    Spacer()
                    Image(systemName: "arrow.right")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(pal.onSurfaceVariant)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}
