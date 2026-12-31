import SwiftUI

public struct ShareHandoffSheet: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    let batch: BlinkShareBatch

    @State private var selectedDeviceId: Data?

    public init(batch: BlinkShareBatch) {
        self.batch = batch
    }

    private var copy: BlinkShareCopy { BlinkShareCopy.forLocale(vm.locale) }

    private var selectedPeer: FfiDeviceInfo? {
        let peers = vm.onlinePeersSorted
        if let id = selectedDeviceId, let match = peers.first(where: { $0.deviceId == id }) {
            return match
        }
        if let hex = batch.manifest.targetDeviceIdHex,
           let id = Data(blinkHexString: hex),
           let match = peers.first(where: { $0.deviceId == id }) {
            return match
        }
        return peers.first
    }

    public var body: some View {
        BlinkSheetScaffold(
            title: copy.title,
            subtitle: copy.itemCountLabel(batch.manifest.items.count + (batch.manifest.textContent == nil ? 0 : 1))
        ) {
            BlinkGlassCard(cornerRadius: 16, padding: 14) {
                VStack(alignment: .leading, spacing: 8) {
                    ForEach(batch.manifest.items.prefix(4)) { item in
                        HStack(spacing: 10) {
                            Image(systemName: iconName(for: item.kind))
                                .font(.system(size: 14, weight: .semibold))
                                .foregroundStyle(pal.primary)
                                .frame(width: 30, height: 30)
                                .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(pal.tintSoft))
                            Text(item.fileName)
                                .font(.system(size: BlinkType.ui, weight: .medium))
                                .foregroundStyle(pal.onSurface)
                                .lineLimit(1)
                                .truncationMode(.middle)
                            Spacer()
                            Text(formatBlinkBytes(item.byteSize))
                                .font(.system(size: BlinkType.badge, design: .monospaced))
                                .foregroundStyle(pal.onSurfaceVariant)
                        }
                    }
                    if batch.manifest.items.count > 4 {
                        Text("+\(batch.manifest.items.count - 4)")
                            .font(.system(size: BlinkType.caption, weight: .medium))
                            .foregroundStyle(pal.onSurfaceVariant)
                    }
                    if let text = batch.manifest.textContent {
                        Text(text)
                            .font(.system(size: BlinkType.meta))
                            .foregroundStyle(pal.onSurface)
                            .lineLimit(3)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(10)
                            .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(pal.surfaceLow))
                    }
                }
            }

            HStack {
                Text("\(strings.qdOnlineDevices) (\(vm.onlinePeersSorted.count))")
                    .font(.system(size: BlinkType.meta, weight: .semibold))
                    .foregroundStyle(pal.onSurfaceVariant)
                Spacer()
                BlinkCircleIconButton(systemImage: "arrow.clockwise", size: 32, tint: pal.primary) {
                    vm.refreshDiscovery()
                }
                .accessibilityLabel(strings.actionRefresh)
            }
            .padding(.horizontal, 4)

            if vm.onlinePeersSorted.isEmpty {
                BlinkGlassCard(cornerRadius: 16, padding: 14) {
                    VStack(spacing: 6) {
                        Image(systemName: "wifi")
                            .font(.system(size: 18))
                            .foregroundStyle(pal.primary)
                            .frame(width: 38, height: 38)
                            .background(Circle().fill(pal.tintSoft))
                        Text(strings.qdNoOnlineTitle)
                            .font(.system(size: BlinkType.ui, weight: .semibold))
                            .foregroundStyle(pal.onSurface)
                        Text(strings.qdNoOnlineDesc)
                            .font(.system(size: BlinkType.caption))
                            .foregroundStyle(pal.onSurfaceVariant)
                            .multilineTextAlignment(.center)
                    }
                    .frame(maxWidth: .infinity)
                }
            } else {
                VStack(spacing: 8) {
                    ForEach(vm.onlinePeersSorted, id: \.deviceId) { dev in
                        let selected = selectedPeer?.deviceId == dev.deviceId
                        Button {
                            selectedDeviceId = dev.deviceId
                        } label: {
                            HStack(spacing: 10) {
                                Image(systemName: (dev.osName.lowercased().contains("ios") || dev.osName.lowercased().contains("android")) ? "iphone" : "laptopcomputer")
                                    .font(.system(size: 16))
                                    .foregroundStyle(selected ? pal.primary : pal.onSurfaceVariant)
                                    .frame(width: 36, height: 36)
                                    .background(Circle().fill(selected ? pal.tintSoft : pal.controlTrack))
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(dev.nickname)
                                        .font(.system(size: BlinkType.ui, weight: .semibold))
                                        .foregroundStyle(selected ? pal.primary : pal.onSurface)
                                    if let ip = dev.lastIp {
                                        Text(ip)
                                            .font(.system(size: BlinkType.badge, design: .monospaced))
                                            .foregroundStyle(pal.onSurfaceVariant)
                                    }
                                }
                                Spacer()
                                if selected {
                                    Image(systemName: "checkmark.circle.fill")
                                        .font(.system(size: 18))
                                        .foregroundStyle(pal.primary)
                                }
                            }
                            .padding(.horizontal, 12)
                            .padding(.vertical, 10)
                            .background(
                                RoundedRectangle(cornerRadius: 14, style: .continuous)
                                    .fill(selected ? pal.tintSoft : pal.surfaceLow)
                            )
                            .overlay(
                                RoundedRectangle(cornerRadius: 14, style: .continuous)
                                    .strokeBorder(selected ? pal.tintBorder : pal.outlineVariant, lineWidth: selected ? 1 : 0.5)
                            )
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
        } footer: {
            Button(strings.filterMyDevices) {
                vm.dispatchPendingShareToMyDevices()
            }
            .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary, fullWidth: true))

            Button(selectedPeer.map { copy.sendToDevice($0.nickname) } ?? copy.sendNow) {
                if let peer = selectedPeer {
                    vm.dispatchPendingShare(to: peer)
                }
            }
            .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))
            .disabled(selectedPeer == nil)
        }
        .onAppear {
            vm.refreshDiscovery()
        }
        .onDisappear {
            if vm.pendingShareBatch?.id == batch.id {
                vm.dismissPendingShare()
            }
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
}
