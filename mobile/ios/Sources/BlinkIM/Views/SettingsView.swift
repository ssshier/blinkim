import SwiftUI

public struct SettingsView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    @State private var nameDraft = ""
    @State private var showAppBackupSheet = false

    public init() {}

    public var body: some View {
        ScrollView {
            VStack(spacing: 14) {
                HStack(spacing: 10) {
                    BlinkSelfAvatar(size: 34)
                    Text(strings.settingsTitle)
                        .font(.system(size: 20, weight: .bold))
                        .foregroundStyle(pal.onSurface)
                    Text(vm.selfFingerprint)
                        .font(.system(size: 11.5, weight: .medium, design: .monospaced))
                        .foregroundStyle(pal.onSurfaceVariant)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 3)
                        .background(Capsule().fill(pal.controlTrack))
                    Spacer()
                }
                .padding(.top, 4)

                // 1. Device identity card
                BlinkGlassCard {
                    VStack(alignment: .leading, spacing: 12) {
                        Text(strings.settingsThisDevice)
                            .font(.system(size: 12.5, weight: .semibold))
                            .foregroundStyle(pal.primary)

                        HStack(spacing: 12) {
                            Image(systemName: "iphone")
                                .font(.system(size: 18))
                                .foregroundStyle(pal.primary)
                                .frame(width: 42, height: 42)
                                .background(Circle().fill(pal.tintSoft))
                            VStack(alignment: .leading, spacing: 2) {
                                Text(vm.deviceName)
                                    .font(.system(size: 15, weight: .semibold))
                                    .foregroundStyle(pal.onSurface)
                                Text("Ed25519 · \(vm.selfFingerprint)")
                                    .font(.system(size: 11.5, design: .monospaced))
                                    .foregroundStyle(pal.onSurfaceVariant)
                            }
                            Spacer()
                            Image(systemName: "checkmark.shield.fill")
                                .foregroundStyle(pal.success)
                        }

                        VStack(alignment: .leading, spacing: 4) {
                            Text(strings.settingsDeviceName)
                                .font(.system(size: 11.5, weight: .medium))
                                .foregroundStyle(pal.onSurfaceVariant)
                            TextField(strings.settingsDeviceName, text: $nameDraft)
                                .font(.system(size: 14))
                                .padding(.horizontal, 12)
                                .padding(.vertical, 10)
                                .background(RoundedRectangle(cornerRadius: 12).fill(pal.surfaceLow))
                                .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(pal.outlineVariant, lineWidth: 0.5))
                        }

                        HStack {
                            Spacer()
                            Button(strings.actionReset) {
                                vm.setDeviceName(nil)
                                nameDraft = vm.deviceName
                            }
                            .font(.system(size: 12.5, weight: .medium))
                            .foregroundStyle(pal.primary)
                            Button(strings.actionSave) {
                                vm.setDeviceName(nameDraft.trimmingCharacters(in: .whitespaces))
                            }
                            .font(.system(size: 12.5, weight: .semibold))
                            .foregroundStyle(pal.primary)
                            .disabled(nameDraft.trimmingCharacters(in: .whitespaces).isEmpty || nameDraft == vm.deviceName)
                        }

                        Button {
                            vm.copyLocal(vm.selfFingerprint)
                        } label: {
                            Label(strings.settingsCopyFingerprint, systemImage: "doc.on.doc")
                                .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary))
                    }
                }

                // 2. Appearance & 6 accents
                BlinkGlassCard {
                    VStack(alignment: .leading, spacing: 12) {
                        Text(strings.settingsAppearanceTitle)
                            .font(.system(size: 15, weight: .semibold))
                            .foregroundStyle(pal.onSurface)
                        Text(strings.settingsAppearanceDesc)
                            .font(.system(size: 12))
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
                                            .frame(width: 15, height: 15)
                                            .overlay {
                                                if selected {
                                                    Image(systemName: "checkmark")
                                                        .font(.system(size: 8.5, weight: .bold))
                                                        .foregroundStyle(pal.onPrimary)
                                                }
                                            }
                                        Text(strings.accentName(acc))
                                            .font(.system(size: 12, weight: selected ? .semibold : .medium))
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

                // 3. Language selector
                BlinkGlassCard {
                    VStack(alignment: .leading, spacing: 12) {
                        Text(strings.settingsLangTitle)
                            .font(.system(size: 15, weight: .semibold))
                            .foregroundStyle(pal.onSurface)
                        Text(strings.settingsLangDesc)
                            .font(.system(size: 12))
                            .foregroundStyle(pal.onSurfaceVariant)

                        LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 8) {
                            ForEach(BlinkLocale.allCases) { loc in
                                let selected = vm.locale == loc
                                Button {
                                    vm.locale = loc
                                } label: {
                                    HStack {
                                        Text(loc.nativeName)
                                            .font(.system(size: 13, weight: selected ? .semibold : .medium))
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

                // 4. Transport & storage card
                BlinkGlassCard {
                    VStack(alignment: .leading, spacing: 12) {
                        Text(strings.settingsTransportTitle)
                            .font(.system(size: 15, weight: .semibold))
                            .foregroundStyle(pal.onSurface)

                        HStack {
                            Text(strings.settingsListenPort)
                                .font(.system(size: 13))
                                .foregroundStyle(pal.onSurfaceVariant)
                            Spacer()
                            Text(":\(String(vm.listenPort))")
                                .font(.system(size: 13, weight: .semibold, design: .monospaced))
                                .foregroundStyle(pal.primary)
                        }

                        Divider().overlay(pal.outlineVariant)

                        HStack {
                            Text(strings.settingsStorage)
                                .font(.system(size: 13))
                                .foregroundStyle(pal.onSurfaceVariant)
                            Spacer()
                            BlinkStatusPill(strings.settingsEncryptedOk, foreground: pal.success, background: pal.badgeBg(pal.success), systemImage: "lock.fill")
                        }

                        Divider().overlay(pal.outlineVariant)

                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(strings.settingsCacheTitle)
                                    .font(.system(size: 13.5, weight: .semibold))
                                    .foregroundStyle(pal.onSurface)
                                if let s = vm.storageStats {
                                    Text("\(formatBlinkBytes(s.managedBytes)) · \(formatBlinkBytes(s.externalBytes))")
                                        .font(.system(size: 11.5))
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
                                        .font(.system(size: 12, weight: .medium))
                                }
                            }
                            .buttonStyle(BlinkTonalButtonStyle())
                            .disabled(vm.isCleaningCache)
                        }
                    }
                }

                // 5. App-level encrypted backup & restore card
                BlinkGlassCard {
                    VStack(alignment: .leading, spacing: 10) {
                        Text(strings.appBackupTitle)
                            .font(.system(size: 15, weight: .semibold))
                            .foregroundStyle(pal.onSurface)
                        Text(strings.appBackupCardDesc)
                            .font(.system(size: 12))
                            .foregroundStyle(pal.onSurfaceVariant)
                        if vm.appBackupStore.restartRequired {
                            HStack(alignment: .top, spacing: 8) {
                                Image(systemName: "arrow.clockwise.circle.fill")
                                    .font(.system(size: 15, weight: .semibold))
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
                                .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary))
                    }
                }
            }
            .padding(.horizontal, 16)
            .padding(.bottom, 96)
        }
        .sheet(isPresented: $showAppBackupSheet) {
            AppBackupSheet()
                .environmentObject(vm)
                .environment(\.blinkPalette, pal)
                .environment(\.blinkStrings, strings)
        }
        .onAppear {
            nameDraft = vm.deviceName
        }
        .onChange(of: vm.deviceName) { _, newName in
            nameDraft = newName
        }
    }
}
