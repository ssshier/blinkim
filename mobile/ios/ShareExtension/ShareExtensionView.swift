import SwiftUI

struct ShareExtensionView: View {
    @Environment(\.colorScheme) private var systemColorScheme

    let extensionItems: [NSExtensionItem]
    let onOpenHostApp: (URL) -> Void
    let onCancel: () -> Void

    private let prefs = BlinkSharedDefaults.loadPreferences()
    private let cachedPeers = BlinkSharedDefaults.loadPeers()

    @State private var batchId = UUID().uuidString
    @State private var isLoading = true
    @State private var payload: LoadedSharePayload?
    @State private var targetMode: BlinkShareTargetMode = .quickDrop
    @State private var selectedPeerHex: String?
    @State private var isSubmitting = false
    @State private var didSubmit = false

    private var isDark: Bool {
        switch prefs.themeMode {
        case .light: return false
        case .dark: return true
        case .system: return systemColorScheme == .dark
        }
    }

    private var pal: BlinkPalette {
        BlinkPalette.make(dark: isDark, accent: prefs.accent)
    }

    private var strings: BlinkStrings {
        BlinkStrings.forLocale(prefs.locale)
    }

    private var copy: BlinkShareCopy {
        BlinkShareCopy.forLocale(prefs.locale)
    }

    private var preferredScheme: ColorScheme? {
        switch prefs.themeMode {
        case .light: return .light
        case .dark: return .dark
        case .system: return nil
        }
    }

    private var sortedPeers: [BlinkSharedPeer] {
        cachedPeers.sorted { a, b in
            if a.online != b.online { return a.online && !b.online }
            if a.trustLevel != b.trustLevel {
                return trustRank(a.trustLevel) < trustRank(b.trustLevel)
            }
            return a.nickname.localizedCaseInsensitiveCompare(b.nickname) == .orderedAscending
        }
    }

    private var selectedPeer: BlinkSharedPeer? {
        if let hex = selectedPeerHex, let match = sortedPeers.first(where: { $0.deviceIdHex == hex }) {
            return match
        }
        return sortedPeers.first(where: { $0.online }) ?? sortedPeers.first
    }

    private var canSubmit: Bool {
        guard !isLoading, !isSubmitting, let payload, !payload.isEmpty else { return false }
        return true
    }

    private var primaryButtonTitle: String {
        switch targetMode {
        case .myDevices:
            return copy.sendNow
        case .quickDrop:
            if let peer = selectedPeer {
                return copy.sendToDevice(peer.nickname)
            }
            return copy.continueInApp
        }
    }

    var body: some View {
        BlinkBackdrop {
            VStack(spacing: 0) {
                Capsule()
                    .fill(pal.outline)
                    .frame(width: 36, height: 4)
                    .padding(.top, 10)
                    .padding(.bottom, 12)

                headerBar
                    .padding(.horizontal, 18)
                    .padding(.bottom, 14)

                ScrollView {
                    VStack(alignment: .leading, spacing: 14) {
                        payloadCard

                        BlinkSegmentedControl(
                            options: [
                                BlinkSegmentedOption(.quickDrop, label: copy.modeQuickDrop, systemImage: "bolt.fill"),
                                BlinkSegmentedOption(.myDevices, label: copy.modeMyDevices, systemImage: "bookmark.fill")
                            ],
                            selection: $targetMode
                        )

                        if targetMode == .quickDrop {
                            quickDropTargetsSection
                        } else {
                            myDevicesCard
                        }
                    }
                    .padding(.horizontal, 18)
                    .padding(.bottom, 16)
                }

                footerBar
                    .padding(.horizontal, 18)
                    .padding(.top, 10)
                    .padding(.bottom, 18)
            }
        }
        .environment(\.blinkPalette, pal)
        .environment(\.blinkStrings, strings)
        .preferredColorScheme(preferredScheme)
        .task {
            let loaded = await ShareAttachmentLoader.extract(from: extensionItems, batchId: batchId)
            payload = loaded
            if loaded.items.isEmpty && loaded.textContent != nil {
                targetMode = .myDevices
            }
            selectedPeerHex = sortedPeers.first(where: { $0.online })?.deviceIdHex ?? sortedPeers.first?.deviceIdHex
            isLoading = false
        }
        .onDisappear {
            if !didSubmit {
                BlinkShareQueue.deleteBatch(batchId: batchId)
            }
        }
    }

    private var headerBar: some View {
        HStack(spacing: 10) {
            BlinkSelfAvatar(size: 34)
            VStack(alignment: .leading, spacing: 1) {
                HStack(spacing: 6) {
                    Text(copy.title)
                        .font(.system(size: BlinkType.sheetTitle, weight: .bold))
                        .foregroundStyle(pal.onSurface)
                    BlinkStatusPill("LAN E2EE", foreground: pal.primary, background: pal.tintSoft, systemImage: "lock.shield")
                }
                Text(copy.subtitle)
                    .font(.system(size: BlinkType.caption))
                    .foregroundStyle(pal.onSurfaceVariant)
            }
            Spacer(minLength: 4)
            BlinkCircleIconButton(systemImage: "xmark", size: 34, tint: pal.onSurfaceVariant) {
                BlinkShareQueue.deleteBatch(batchId: batchId)
                onCancel()
            }
            .accessibilityLabel(strings.actionClose)
        }
    }

    private var payloadCard: some View {
        BlinkGlassCard(cornerRadius: 16, padding: 14) {
            if isLoading {
                HStack(spacing: 10) {
                    ProgressView()
                        .tint(pal.primary)
                    Text(copy.preparing)
                        .font(.system(size: BlinkType.ui))
                        .foregroundStyle(pal.onSurfaceVariant)
                    Spacer()
                }
                .padding(.vertical, 6)
            } else if let payload, !payload.isEmpty {
                VStack(alignment: .leading, spacing: 10) {
                    HStack {
                        Text(copy.itemCountLabel(payload.items.count + (payload.textContent == nil ? 0 : 1)))
                            .font(.system(size: BlinkType.heading, weight: .semibold))
                            .foregroundStyle(pal.onSurface)
                        Spacer()
                        let total = payload.items.reduce(UInt64(0)) { $0 + $1.byteSize }
                        if total > 0 {
                            Text(formatBlinkBytes(total))
                                .font(.system(size: BlinkType.caption, weight: .medium, design: .monospaced))
                                .foregroundStyle(pal.primary)
                                .padding(.horizontal, 8)
                                .padding(.vertical, 3)
                                .background(Capsule().fill(pal.tintSoft))
                        }
                    }

                    ForEach(payload.items.prefix(4)) { item in
                        HStack(spacing: 10) {
                            Image(systemName: iconName(for: item.kind))
                                .font(.system(size: 15, weight: .semibold))
                                .foregroundStyle(pal.primary)
                                .frame(width: 32, height: 32)
                                .background(RoundedRectangle(cornerRadius: 9, style: .continuous).fill(pal.tintSoft))
                            VStack(alignment: .leading, spacing: 1) {
                                Text(item.fileName)
                                    .font(.system(size: BlinkType.ui, weight: .medium))
                                    .foregroundStyle(pal.onSurface)
                                    .lineLimit(1)
                                    .truncationMode(.middle)
                                Text(formatBlinkBytes(item.byteSize))
                                    .font(.system(size: BlinkType.badge))
                                    .foregroundStyle(pal.onSurfaceVariant)
                            }
                            Spacer()
                        }
                    }

                    if payload.items.count > 4 {
                        Text("+\(payload.items.count - 4)")
                            .font(.system(size: BlinkType.caption, weight: .medium))
                            .foregroundStyle(pal.onSurfaceVariant)
                    }

                    if let text = payload.textContent {
                        Text(text)
                            .font(.system(size: BlinkType.meta))
                            .foregroundStyle(pal.onSurface)
                            .lineLimit(3)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(10)
                            .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(pal.surfaceLow))
                            .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(pal.outlineVariant, lineWidth: 0.5))
                    }
                }
            } else {
                Text(copy.emptyPayload)
                    .font(.system(size: BlinkType.ui))
                    .foregroundStyle(pal.onSurfaceVariant)
                    .frame(maxWidth: .infinity, alignment: .center)
                    .padding(.vertical, 12)
            }
        }
    }

    private var quickDropTargetsSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(copy.selectTargetHeader)
                .font(.system(size: BlinkType.meta, weight: .semibold))
                .foregroundStyle(pal.onSurfaceVariant)
                .padding(.horizontal, 4)

            if sortedPeers.isEmpty {
                BlinkGlassCard(cornerRadius: 16, padding: 14) {
                    HStack(spacing: 10) {
                        Image(systemName: "wifi")
                            .font(.system(size: 16))
                            .foregroundStyle(pal.primary)
                            .frame(width: 36, height: 36)
                            .background(Circle().fill(pal.tintSoft))
                        Text(copy.noCachedDevicesHint)
                            .font(.system(size: BlinkType.meta))
                            .foregroundStyle(pal.onSurfaceVariant)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
            } else {
                VStack(spacing: 8) {
                    ForEach(sortedPeers) { peer in
                        peerRow(peer, selected: selectedPeer?.deviceIdHex == peer.deviceIdHex)
                    }
                }
            }
        }
    }

    private func peerRow(_ peer: BlinkSharedPeer, selected: Bool) -> some View {
        let icon = (peer.osName.lowercased().contains("ios") || peer.osName.lowercased().contains("android"))
            ? "iphone" : "laptopcomputer"
        let trustText: String = {
            switch peer.trustLevel {
            case .selfCluster: return strings.trustSelf
            case .verified: return strings.trustVerified
            case .unverified: return strings.trustUnverified
            }
        }()
        return Button {
            selectedPeerHex = peer.deviceIdHex
        } label: {
            HStack(spacing: 10) {
                ZStack(alignment: .bottomTrailing) {
                    Image(systemName: icon)
                        .font(.system(size: 16, weight: .semibold))
                        .foregroundStyle(selected ? pal.primary : pal.onSurfaceVariant)
                        .frame(width: 38, height: 38)
                        .background(Circle().fill(selected ? pal.tintSoft : pal.controlTrack))
                    Circle()
                        .fill(peer.online ? pal.success : pal.onSurfaceVariant.opacity(0.35))
                        .frame(width: 9, height: 9)
                }
                VStack(alignment: .leading, spacing: 2) {
                    Text(peer.nickname)
                        .font(.system(size: BlinkType.ui, weight: .semibold))
                        .foregroundStyle(selected ? pal.primary : pal.onSurface)
                        .lineLimit(1)
                    Text(peer.lastIp ?? trustText)
                        .font(.system(size: BlinkType.badge, design: .monospaced))
                        .foregroundStyle(pal.onSurfaceVariant)
                        .lineLimit(1)
                }
                Spacer()
                BlinkStatusPill(trustText, foreground: pal.primary, background: pal.tintSoft)
                if selected {
                    Image(systemName: "checkmark.circle.fill")
                        .font(.system(size: 18))
                        .foregroundStyle(pal.primary)
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .background(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .fill(selected ? pal.tintSoft : pal.glassTop.opacity(pal.isDark ? 0.88 : 0.96))
            )
            .overlay(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .strokeBorder(selected ? pal.tintBorder : pal.glassBorder, lineWidth: selected ? 1 : 0.5)
            )
        }
        .buttonStyle(.plain)
    }

    private var myDevicesCard: some View {
        BlinkGlassCard(cornerRadius: 16, padding: 14) {
            HStack(spacing: 12) {
                Image(systemName: "bookmark.fill")
                    .font(.system(size: 18))
                    .foregroundStyle(pal.primary)
                    .frame(width: 40, height: 40)
                    .background(Circle().fill(pal.tintSoft))
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 5) {
                        Text(strings.filterMyDevices)
                            .font(.system(size: BlinkType.heading, weight: .semibold))
                            .foregroundStyle(pal.onSurface)
                        Image(systemName: "checkmark.shield.fill")
                            .font(.system(size: BlinkIcon.inline))
                            .foregroundStyle(pal.success)
                    }
                    Text(copy.myDevicesHint)
                        .font(.system(size: BlinkType.meta))
                        .foregroundStyle(pal.onSurfaceVariant)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }

    private var footerBar: some View {
        HStack(spacing: 10) {
            Button(strings.actionCancel) {
                BlinkShareQueue.deleteBatch(batchId: batchId)
                onCancel()
            }
            .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))

            Button(primaryButtonTitle) {
                submit()
            }
            .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))
            .disabled(!canSubmit)
        }
    }

    private func submit() {
        guard let payload, !payload.isEmpty else { return }
        isSubmitting = true
        let manifest = BlinkShareManifest(
            batchId: batchId,
            mode: targetMode,
            targetDeviceIdHex: targetMode == .quickDrop ? selectedPeer?.deviceIdHex : nil,
            items: payload.items,
            textContent: payload.textContent
        )
        do {
            try BlinkShareQueue.saveManifest(manifest)
            didSubmit = true
            if let url = BlinkShareQueue.buildShareURL(batchId: batchId) {
                onOpenHostApp(url)
            } else {
                onCancel()
            }
        } catch {
            BlinkShareQueue.deleteBatch(batchId: batchId)
            isSubmitting = false
        }
    }

    private func iconName(for kind: BlinkShareItemKind) -> String {
        switch kind {
        case .image: return "photo"
        case .video: return "film"
        case .file: return "doc"
        case .url: return "link"
        case .text: return "text.alignleft"
        }
    }

    private func trustRank(_ level: BlinkSharedTrustLevel) -> Int {
        switch level {
        case .selfCluster: return 0
        case .verified: return 1
        case .unverified: return 2
        }
    }
}
