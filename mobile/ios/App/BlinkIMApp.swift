import SwiftUI

@main
struct BlinkIMApp: App {
    @StateObject private var viewModel = BlinkViewModel()
    @Environment(\.scenePhase) private var scenePhase

    var body: some Scene {
        WindowGroup {
            RootTabView()
                .environmentObject(viewModel)
                .environment(\.blinkPalette, viewModel.palette)
                .environment(\.blinkStrings, viewModel.strings)
                .preferredColorScheme(viewModel.preferredColorScheme)
                .task {
                    #if DEBUG
                    let env = ProcessInfo.processInfo.environment
                    if let mode = env["BLINK_MODE"], let m = BlinkThemeMode(rawValue: mode) {
                        viewModel.themeMode = m
                    }
                    if let acc = env["BLINK_ACCENT"], let a = BlinkAccent(rawValue: acc) {
                        viewModel.accent = a
                    }
                    if let tab = env["BLINK_TAB"] {
                        switch tab {
                        case "messages": viewModel.selectedTab = .messages
                        case "devices": viewModel.selectedTab = .devices
                        case "toolbox": viewModel.selectedTab = .toolbox
                        case "settings": viewModel.selectedTab = .settings
                        default: break
                        }
                    }
                    #endif
                    viewModel.startIfNeeded()
                    viewModel.checkPendingShareQueue()
                }
                .onOpenURL { url in
                    viewModel.startIfNeeded()
                    viewModel.handleIncomingURL(url)
                }
        }
        .onChange(of: scenePhase) { _, newPhase in
            switch newPhase {
            case .active:
                viewModel.handleLifecycle(.foreground)
                viewModel.checkPendingShareQueue()
            case .inactive:
                viewModel.handleLifecycle(.background)
            case .background:
                viewModel.handleLifecycle(.suspended)
            @unknown default:
                break
            }
        }
    }
}
