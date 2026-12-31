import SwiftUI

public struct RootTabView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings
    @Environment(\.colorScheme) private var colorScheme

    public init() {}

    private var totalUnread: Int {
        vm.conversations.reduce(0) { $0 + Int($1.unreadCount) }
    }

    private var toastBottomPadding: CGFloat {
        if vm.activeConvId != nil { return 76 }
        if vm.hideTabBar { return 20 }
        return 88
    }

    public var body: some View {
        BlinkBackdrop {
            ZStack(alignment: .bottom) {
                Group {
                    switch vm.selectedTab {
                    case .messages:
                        ChatListView()
                    case .devices:
                        DevicesView()
                    case .toolbox:
                        ToolboxView()
                    case .settings:
                        SettingsView()
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)

                if vm.activeConvId == nil && !vm.hideTabBar {
                    VStack {
                        Spacer()
                        floatingTabBar
                            .padding(.horizontal, 18)
                            .padding(.bottom, 8)
                    }
                    .ignoresSafeArea(.keyboard, edges: .bottom)
                }

                if let toast = vm.toastMessage {
                    BlinkFloatingToast(message: toast) {
                        vm.dismissToast()
                    }
                    .padding(.horizontal, 24)
                    .padding(.bottom, toastBottomPadding)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
                    .zIndex(20)
                }
            }
            .animation(.easeInOut(duration: 0.2), value: vm.toastMessage != nil)
        }
        .onAppear {
            vm.systemIsDark = (colorScheme == .dark)
            #if DEBUG
            let env = ProcessInfo.processInfo.environment
            if let tab = env["BLINK_TAB"] {
                switch tab {
                case "devices": vm.selectedTab = .devices
                case "toolbox": vm.selectedTab = .toolbox
                case "settings": vm.selectedTab = .settings
                default: vm.selectedTab = .messages
                }
            }
            if let mode = env["BLINK_THEME"] {
                switch mode {
                case "dark": vm.themeMode = .dark
                case "light": vm.themeMode = .light
                default: break
                }
            }
            #endif
        }
        .onChange(of: colorScheme) { _, newScheme in
            vm.systemIsDark = (newScheme == .dark)
        }
        .sheet(item: $vm.pendingShareBatch) { batch in
            ShareHandoffSheet(batch: batch)
                .presentationDetents([.medium, .large])
        }
        .dynamicTypeSize(.xSmall ... .accessibility1)
    }

    private var floatingTabBar: some View {
        let content = HStack(spacing: 4) {
            tabItem(.messages, title: strings.tabMessages, icon: "message", badge: totalUnread)
            tabItem(.devices, title: strings.tabDevices, icon: "desktopcomputer", badge: vm.onlinePeerCount)
            tabItem(.toolbox, title: strings.tabToolbox, icon: "square.grid.2x2", badge: 0)
            tabItem(.settings, title: strings.tabSettings, icon: "gearshape", badge: 0)
        }
        .padding(6)
        .blinkLiquidGlass(in: Capsule(), interactive: true) {
            Capsule()
                .fill(pal.floatingNavGradient)
                .shadow(color: pal.glassShadow, radius: 14, y: 6)
                .overlay(Capsule().strokeBorder(pal.glassBorder, lineWidth: 0.75))
        }

        return Group {
            #if os(iOS)
            if #available(iOS 26.0, *) {
                GlassEffectContainer {
                    content
                }
            } else {
                content
            }
            #else
            content
            #endif
        }
    }

    private func tabItem(_ tab: BlinkTab, title: String, icon: String, badge: Int) -> some View {
        let active = vm.selectedTab == tab
        return Button {
            withAnimation(.easeInOut(duration: 0.16)) {
                vm.selectedTab = tab
            }
        } label: {
            VStack(spacing: 3) {
                ZStack(alignment: .topTrailing) {
                    Image(systemName: active && icon != "desktopcomputer" ? "\(icon).fill" : icon)
                        .font(.system(size: BlinkIcon.tabBar, weight: active ? .semibold : .regular))
                        .frame(width: 28, height: 24)
                    if badge > 0 {
                        BlinkCountBadge(
                            count: badge,
                            containerColor: pal.primary,
                            contentColor: pal.onPrimary,
                            size: 18,
                            fontSize: 10.5
                        )
                        .offset(x: 10, y: -4)
                    }
                }
                Text(title)
                    .font(.system(size: BlinkType.badge, weight: active ? .semibold : .medium))
                    .lineLimit(1)
            }
            .foregroundStyle(active ? pal.primary : pal.onSurfaceVariant)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 7)
            .background(
                Capsule().fill(active ? pal.tintSoft : Color.clear)
            )
        }
        .buttonStyle(.plain)
    }
}
