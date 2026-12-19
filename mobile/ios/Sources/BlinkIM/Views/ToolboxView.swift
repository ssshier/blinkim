import SwiftUI

public struct ToolboxView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    private let columns = [
        GridItem(.flexible(), spacing: 12),
        GridItem(.flexible(), spacing: 12)
    ]

    @State private var pushedTool: String?

    public init() {}

    public var body: some View {
        NavigationStack {
            BlinkBackdrop {
                ScrollView {
                    VStack(alignment: .leading, spacing: 14) {
                        HStack(spacing: 10) {
                            BlinkSelfAvatar(size: 34)
                            Text(strings.toolboxTitle)
                                .font(.system(size: 20, weight: .bold))
                                .foregroundStyle(pal.onSurface)
                            Text(vm.onlinePeerCount > 0 ? "\(vm.onlinePeerCount) \(strings.onlineSuffix)" : strings.noOnlineLabel)
                                .font(.system(size: 11.5, weight: .medium))
                                .foregroundStyle(pal.onSurfaceVariant)
                                .padding(.horizontal, 9)
                                .padding(.vertical, 3)
                                .background(Capsule().fill(pal.controlTrack))
                            Spacer()
                        }
                        .padding(.top, 4)

                        Text(strings.toolboxCategorySecuritySync)
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(pal.onSurfaceVariant)
                            .padding(.horizontal, 2)

                        LazyVGrid(columns: columns, spacing: 12) {
                            NavigationLink {
                                QuickDropView()
                            } label: {
                                toolCard(
                                    icon: "arrow.up.forward",
                                    title: strings.toolQuickDropTitle,
                                    desc: strings.toolQuickDropDesc,
                                    badge: vm.onlinePeerCount > 0 ? "\(vm.onlinePeerCount)" : nil,
                                    badgeGreen: vm.onlinePeerCount > 0,
                                    footer: vm.onlinePeerCount > 0 ? "\(vm.onlinePeerCount) \(strings.onlineSuffix)" : strings.noOnlineLabel
                                )
                            }
                            .buttonStyle(.plain)

                            NavigationLink {
                                TotpView()
                            } label: {
                                toolCard(
                                    icon: "key.fill",
                                    title: strings.toolTotpTitle,
                                    desc: strings.toolTotpDesc,
                                    badge: vm.totpCodes.isEmpty ? nil : "\(vm.totpCodes.count)",
                                    badgeGreen: false,
                                    footer: "\(vm.totpCodes.count)"
                                )
                            }
                            .buttonStyle(.plain)

                            NavigationLink {
                                ClipboardView()
                            } label: {
                                toolCard(
                                    icon: "doc.on.clipboard",
                                    title: strings.toolClipboardTitle,
                                    desc: strings.toolClipboardDesc,
                                    badge: vm.clipboardItems.isEmpty ? nil : "\(vm.clipboardItems.count)",
                                    badgeGreen: vm.autoClipboardSync,
                                    footer: "\(vm.clipboardItems.count)"
                                )
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(.horizontal, 16)
                    .padding(.bottom, 96)
                }
            }
            .toolbar(.hidden, for: .navigationBar)
            .navigationDestination(item: $pushedTool) { tool in
                switch tool {
                case "quickdrop": QuickDropView()
                case "totp": TotpView()
                case "clipboard": ClipboardView()
                default: EmptyView()
                }
            }
            .onAppear {
                #if DEBUG
                if pushedTool == nil, let t = ProcessInfo.processInfo.environment["BLINK_TOOL"], !t.isEmpty {
                    pushedTool = t
                }
                #endif
            }
        }
    }

    private func toolCard(
        icon: String,
        title: String,
        desc: String,
        badge: String?,
        badgeGreen: Bool,
        footer: String
    ) -> some View {
        BlinkGlassCard(cornerRadius: 18, padding: 14) {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Image(systemName: icon)
                        .font(.system(size: 18, weight: .semibold))
                        .foregroundStyle(pal.primary)
                        .frame(width: 40, height: 40)
                        .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(pal.tintSoft))
                    Spacer()
                    if let badge {
                        Text(badge)
                            .font(.system(size: 11, weight: .bold))
                            .foregroundStyle(badgeGreen ? pal.success : pal.onSurfaceVariant)
                            .padding(.horizontal, 7)
                            .padding(.vertical, 3)
                            .background(Capsule().fill(badgeGreen ? pal.badgeBg(pal.success) : pal.controlTrack))
                    }
                }

                Text(title)
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(pal.onSurface)
                    .lineLimit(1)

                Text(desc)
                    .font(.system(size: 11.5))
                    .foregroundStyle(pal.onSurfaceVariant)
                    .lineLimit(2)
                    .frame(minHeight: 32, alignment: .topLeading)

                HStack {
                    Text(footer)
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(pal.onSurfaceVariant)
                    Spacer()
                    Image(systemName: "arrow.right")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(pal.onSurfaceVariant)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}
