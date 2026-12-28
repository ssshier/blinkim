import SwiftUI

public struct SettingsView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    @State private var nameDraft = ""
    @State private var showAppBackupSheet = false
    @FocusState private var nameFieldFocused: Bool

    public init() {}

    private var appVersion: String {
        (Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String) ?? "0.2.2"
    }

    public var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    HStack(spacing: 10) {
                        BlinkSelfAvatar(size: 34)
                        Text(strings.settingsTitle)
                            .font(.system(size: BlinkType.title, weight: .bold))
                            .foregroundStyle(pal.onSurface)
                        Text(vm.selfFingerprint)
                            .font(.system(size: BlinkType.caption, weight: .medium, design: .monospaced))
                            .foregroundStyle(pal.onSurfaceVariant)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 3)
                            .background(Capsule().fill(pal.controlTrack))
                        Spacer()
                    }
                    .padding(.top, 4)

                    // MARK: 1. General & Appearance
                    sectionHeader(strings.settingsCatGeneral)
                    appearanceCard
                    languageCard

                    // MARK: 2. Transfer & Sync
                    sectionHeader(strings.settingsCatTransfer)
                    transportCard

                    // MARK: 3. Storage & Backup
                    sectionHeader(strings.settingsCatStorage)
                        .id("storage")
                    storageCard
                    appBackupCard

                    // MARK: 4. Identity & About
                    sectionHeader(strings.settingsCatAbout)
                    identityCard
                    aboutCard

                    Color.clear
                        .frame(height: 92)
                        .id("about")
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 16)
            }
            .scrollDismissesKeyboard(.interactively)
            .onAppear {
                nameDraft = vm.deviceName
                #if DEBUG
                if let target = ProcessInfo.processInfo.environment["BLINK_SCROLL_TO"], !target.isEmpty {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) {
                        proxy.scrollTo(target, anchor: target == "about" ? .bottom : .top)
                    }
                }
                #endif
            }
        }
        .sheet(isPresented: $showAppBackupSheet) {
            AppBackupSheet()
                .environmentObject(vm)
                .environment(\.blinkPalette, pal)
                .environment(\.blinkStrings, strings)
        }
        .onChange(of: vm.deviceName) { _, newName in
            nameDraft = newName
        }
    }

    private func sectionHeader(_ title: String) -> some View {
        Text(title)
            .font(.system(size: BlinkType.meta, weight: .semibold))
            .foregroundStyle(pal.onSurfaceVariant)
            .padding(.leading, 6)
            .padding(.top, 4)
    }

    // MARK: - Appearance & 6 Accents

    private var appearanceCard: some View {
        BlinkGlassCard {
            VStack(alignment: .leading, spacing: 12) {
                Text(strings.settingsAppearanceTitle)
                    .font(.system(size: BlinkType.heading, weight: .semibold))
                    .foregroundStyle(pal.onSurface)
                Text(strings.settingsAppearanceDesc)
                    .font(.system(size: BlinkType.meta))
                    .foregroundStyle(pal.onSurfaceVariant)

                BlinkSegmentedControl(
                    options: [
                        BlinkSegmentedOption(.light, label: strings.modeLight, systemImage: "sun.max"),
                        BlinkSegmentedOption(.dark, label: strings.modeDark, systemImage: "moon"),
                        BlinkSegmentedOption(.system, label: strings.modeSystem, systemImage: "circle.lefthalf.filled")
                    ],
                    selection: $vm.themeMode
                )

                LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible()), GridItem(.flexible())], spacing: 8) {
                    ForEach(BlinkAccent.allCases) { acc in
                        let selected = vm.accent == acc
                        let dot = pal.isDark ? acc.swatchDark : acc.swatchLight
                        Button {
                            vm.accent = acc
                        } label: {
                            HStack(spacing: 6) {
                                Circle()
                                    .fill(dot)
                                    .frame(width: 18, height: 18)
                                    .overlay {
                                        if selected {
                                            Image(systemName: "checkmark")
                                                .font(.system(size: 10.5, weight: .bold))
                                                .foregroundStyle(pal.onPrimary)
                                        }
                                    }
                                Text(strings.accentName(acc))
                                    .font(.system(size: BlinkType.meta, weight: selected ? .semibold : .medium))
                                    .foregroundStyle(selected ? pal.primary : pal.onSurface)
                                    .lineLimit(1)
                                    .minimumScaleFactor(0.8)
                                Spacer(minLength: 0)
                            }
                            .padding(.horizontal, 8)
                            .padding(.vertical, 9)
                            .background(RoundedRectangle(cornerRadius: 12).fill(selected ? pal.tintSoft : pal.surfaceLow))
                            .overlay(
                                RoundedRectangle(cornerRadius: 12)
                                    .strokeBorder(selected ? pal.tintBorder : pal.outlineVariant, lineWidth: selected ? 1 : 0.5)
                            )
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
        }
    }

    // MARK: - Language Selector

    private var languageCard: some View {
        BlinkGlassCard {
            VStack(alignment: .leading, spacing: 12) {
                Text(strings.settingsLangTitle)
                    .font(.system(size: BlinkType.heading, weight: .semibold))
                    .foregroundStyle(pal.onSurface)
                Text(strings.settingsLangDesc)
                    .font(.system(size: BlinkType.meta))
                    .foregroundStyle(pal.onSurfaceVariant)

                LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 8) {
                    ForEach(BlinkLocale.allCases) { loc in
                        let selected = vm.locale == loc
                        Button {
                            vm.locale = loc
                        } label: {
                            HStack {
                                Text(loc.nativeName)
                                    .font(.system(size: BlinkType.ui, weight: selected ? .semibold : .medium))
                                    .foregroundStyle(selected ? pal.primary : pal.onSurface)
                                Spacer()
                                Text(loc.shortCode)
                                    .font(.system(size: BlinkType.badge, weight: .bold))
                                    .foregroundStyle(selected ? pal.onPrimary : pal.onSurfaceVariant)
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 2)
                                    .background(Capsule().fill(selected ? pal.primary : pal.surfaceHigh))
                            }
                            .padding(.horizontal, 12)
                            .padding(.vertical, 10)
                            .background(RoundedRectangle(cornerRadius: 12).fill(selected ? pal.tintSoft : pal.surfaceLow))
                            .overlay(
                                RoundedRectangle(cornerRadius: 12)
                                    .strokeBorder(selected ? pal.tintBorder : pal.outlineVariant, lineWidth: selected ? 1 : 0.5)
                            )
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
        }
    }

    // MARK: - Transfer & Sync Card

    private var transportCard: some View {
        BlinkGlassCard {
            VStack(alignment: .leading, spacing: 12) {
                Text(strings.settingsTransportTitle)
                    .font(.system(size: BlinkType.heading, weight: .semibold))
                    .foregroundStyle(pal.onSurface)

                Toggle(isOn: Binding(
                    get: { vm.autoClipboardSync },
                    set: { vm.setAutoClipboardSync($0) }
                )) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(strings.clipAutoSyncTitle)
                            .font(.system(size: BlinkType.ui, weight: .semibold))
                            .foregroundStyle(pal.onSurface)
                        Text(strings.clipAutoSyncDesc)
                            .font(.system(size: BlinkType.caption))
                            .foregroundStyle(pal.onSurfaceVariant)
                    }
                }
                .tint(pal.primary)

                Divider().overlay(pal.outlineVariant)

                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(strings.settingsListenPort)
                            .font(.system(size: BlinkType.ui, weight: .medium))
                            .foregroundStyle(pal.onSurface)
                        Text(strings.settingsMdnsActive)
                            .font(.system(size: BlinkType.caption))
                            .foregroundStyle(pal.onSurfaceVariant)
                    }
                    Spacer()
                    Text(":\(String(vm.listenPort))")
                        .font(.system(size: BlinkType.meta, weight: .semibold, design: .monospaced))
                        .foregroundStyle(pal.primary)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 5)
                        .background(Capsule().fill(pal.tintSoft))
                }
            }
        }
    }

    // MARK: - Local Storage & Cache Card

    private var storageCard: some View {
        BlinkGlassCard {
            VStack(alignment: .leading, spacing: 12) {
                Text(strings.settingsStorageTitle)
                    .font(.system(size: BlinkType.heading, weight: .semibold))
                    .foregroundStyle(pal.onSurface)

                HStack {
                    Text(strings.settingsStorage)
                        .font(.system(size: BlinkType.ui))
                        .foregroundStyle(pal.onSurface)
                    Spacer()
                    BlinkStatusPill(
                        strings.settingsEncryptedOk,
                        foreground: pal.success,
                        background: pal.badgeBg(pal.success),
                        systemImage: "lock.fill"
                    )
                }

                Divider().overlay(pal.outlineVariant)

                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(strings.settingsCacheTitle)
                            .font(.system(size: BlinkType.ui, weight: .semibold))
                            .foregroundStyle(pal.onSurface)
                        if let s = vm.storageStats {
                            Text("\(formatBlinkBytes(s.managedBytes)) · \(formatBlinkBytes(s.externalBytes))")
                                .font(.system(size: BlinkType.caption))
                                .foregroundStyle(pal.onSurfaceVariant)
                        }
                    }
                    Spacer()
                    Button {
                        vm.cleanCache()
                    } label: {
                        if vm.isCleaningCache {
                            ProgressView()
                        } else {
                            Text(strings.settingsCleanCache)
                                .font(.system(size: BlinkType.meta, weight: .medium))
                        }
                    }
                    .buttonStyle(BlinkTonalButtonStyle())
                    .disabled(vm.isCleaningCache)
                }
            }
        }
    }

    // MARK: - App-Level Encrypted Backup Card

    private var appBackupCard: some View {
        BlinkGlassCard {
            VStack(alignment: .leading, spacing: 10) {
                Text(strings.appBackupTitle)
                    .font(.system(size: BlinkType.heading, weight: .semibold))
                    .foregroundStyle(pal.onSurface)
                Text(strings.appBackupCardDesc)
                    .font(.system(size: BlinkType.meta))
                    .foregroundStyle(pal.onSurfaceVariant)
                if vm.appBackupStore.restartRequired {
                    HStack(alignment: .top, spacing: 8) {
                        Image(systemName: "arrow.clockwise.circle.fill")
                            .font(.system(size: BlinkIcon.navBar, weight: .semibold))
                            .foregroundStyle(pal.warning)
                            .padding(.top, 1)
                        Text(strings.appBackupRestartNotice)
                            .font(.system(size: BlinkType.caption, weight: .medium))
                            .foregroundStyle(pal.warning)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 10)
                    .background(
                        RoundedRectangle(cornerRadius: 12, style: .continuous)
                            .fill(pal.badgeBg(pal.warning))
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 12, style: .continuous)
                            .strokeBorder(pal.warning.opacity(0.28), lineWidth: 0.5)
                    )
                }
                Button {
                    showAppBackupSheet = true
                } label: {
                    Label(strings.appBackupManageBtn, systemImage: "lock.doc")
                }
                .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))
            }
        }
    }

    // MARK: - Device Identity Card

    private var identityCard: some View {
        let trimmedDraft = nameDraft.trimmingCharacters(in: .whitespaces)
        let canSave = !trimmedDraft.isEmpty && trimmedDraft != vm.deviceName
        return BlinkGlassCard {
            VStack(alignment: .leading, spacing: 12) {
                Text(strings.settingsThisDevice)
                    .font(.system(size: BlinkType.meta, weight: .semibold))
                    .foregroundStyle(pal.primary)

                HStack(spacing: 12) {
                    Image(systemName: "iphone")
                        .font(.system(size: BlinkIcon.card))
                        .foregroundStyle(pal.primary)
                        .frame(width: 46, height: 46)
                        .background(Circle().fill(pal.tintSoft))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(vm.deviceName)
                            .font(.system(size: BlinkType.heading, weight: .semibold))
                            .foregroundStyle(pal.onSurface)
                        Text("Ed25519 · \(vm.selfFingerprint)")
                            .font(.system(size: BlinkType.caption, design: .monospaced))
                            .foregroundStyle(pal.onSurfaceVariant)
                    }
                    Spacer()
                    Image(systemName: "checkmark.shield.fill")
                        .font(.system(size: 18))
                        .foregroundStyle(pal.success)
                }

                VStack(alignment: .leading, spacing: 4) {
                    Text(strings.settingsDeviceName)
                        .font(.system(size: BlinkType.caption, weight: .medium))
                        .foregroundStyle(pal.onSurfaceVariant)
                    TextField(strings.settingsDeviceName, text: $nameDraft)
                        .focused($nameFieldFocused)
                        .submitLabel(.done)
                        .onSubmit {
                            nameFieldFocused = false
                            if canSave { vm.setDeviceName(trimmedDraft) }
                        }
                        .font(.system(size: BlinkType.body))
                        .padding(.horizontal, 12)
                        .padding(.vertical, 10)
                        .background(RoundedRectangle(cornerRadius: 12).fill(pal.surfaceLow))
                        .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(pal.outlineVariant, lineWidth: 0.5))
                }

                HStack(spacing: 8) {
                    Spacer()
                    Button(strings.actionReset) {
                        nameFieldFocused = false
                        vm.setDeviceName(nil)
                        nameDraft = vm.deviceName
                    }
                    .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary))

                    Button(strings.actionSave) {
                        nameFieldFocused = false
                        vm.setDeviceName(trimmedDraft)
                    }
                    .buttonStyle(BlinkPrimaryButtonStyle())
                    .disabled(!canSave)
                }

                Button {
                    vm.copyLocal(vm.selfFingerprint)
                } label: {
                    Label(strings.settingsCopyFingerprint, systemImage: "doc.on.doc")
                }
                .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary, fullWidth: true))
            }
        }
    }

    // MARK: - About Card

    private var aboutCard: some View {
        BlinkGlassCard {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(strings.settingsAboutTitle)
                        .font(.system(size: BlinkType.heading, weight: .semibold))
                        .foregroundStyle(pal.onSurface)
                    Text("\(strings.settingsVersionLabel) v\(appVersion)")
                        .font(.system(size: BlinkType.meta, design: .monospaced))
                        .foregroundStyle(pal.onSurfaceVariant)
                }
                Spacer()
                BlinkStatusPill(
                    "LAN E2EE",
                    foreground: pal.primary,
                    background: pal.tintSoft,
                    systemImage: "lock.shield"
                )
            }
        }
    }
}
