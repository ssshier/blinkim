import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

public struct QuickDropView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    @State private var showFilePicker = false
    @State private var showFolderPicker = false
    @State private var selectedPhotos: [PhotosPickerItem] = []

    public init() {}

    private var selectedPeer: FfiDeviceInfo? {
        let peers = vm.onlinePeersSorted
        if let target = vm.quickDropTargetDeviceId,
           let match = peers.first(where: { $0.deviceId == target }) {
            return match
        }
        return peers.first
    }

    private var incomingOffers: [FfiQuickDropSessionView] {
        vm.quickDropSessions.filter { $0.direction == .receiving && $0.status == .pendingOffer }
    }

    public var body: some View {
        BlinkBackdrop {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    Text(strings.qdSubtitle)
                        .font(.system(size: 12.5))
                        .foregroundStyle(pal.onSurfaceVariant)

                    ForEach(incomingOffers, id: \.sessionId) { offer in
                        incomingCard(offer)
                    }

                    // Target devices + send actions
                    BlinkGlassCard {
                        VStack(alignment: .leading, spacing: 14) {
                            HStack {
                                Text("\(strings.qdOnlineDevices) (\(vm.onlinePeersSorted.count))")
                                    .font(.system(size: 14, weight: .semibold))
                                    .foregroundStyle(pal.onSurface)
                                Spacer()
                                if !vm.onlinePeersSorted.isEmpty {
                                    BlinkStatusPill("LAN", foreground: pal.success, background: pal.badgeBg(pal.success))
                                }
                            }

                            if vm.onlinePeersSorted.isEmpty {
                                VStack(spacing: 6) {
                                    Image(systemName: "wifi")
                                        .font(.system(size: 18))
                                        .foregroundStyle(pal.primary)
                                        .frame(width: 40, height: 40)
                                        .background(Circle().fill(pal.tintSoft))
                                    Text(strings.qdNoOnlineTitle)
                                        .font(.system(size: 13.5, weight: .semibold))
                                        .foregroundStyle(pal.onSurface)
                                    Text(strings.qdNoOnlineDesc)
                                        .font(.system(size: 11.5))
                                        .foregroundStyle(pal.onSurfaceVariant)
                                        .multilineTextAlignment(.center)
                                }
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 16)
                                .background(RoundedRectangle(cornerRadius: 14).fill(pal.surfaceLow))
                            } else if vm.onlinePeersSorted.count <= 2 {
                                HStack(spacing: 10) {
                                    ForEach(vm.onlinePeersSorted, id: \.deviceId) { dev in
                                        peerTile(dev, selected: selectedPeer?.deviceId == dev.deviceId)
                                            .frame(maxWidth: .infinity)
                                    }
                                }
                            } else {
                                ScrollView(.horizontal, showsIndicators: false) {
                                    HStack(spacing: 10) {
                                        ForEach(vm.onlinePeersSorted, id: \.deviceId) { dev in
                                            peerTile(dev, selected: selectedPeer?.deviceId == dev.deviceId)
                                                .frame(minWidth: 152)
                                        }
                                    }
                                }
                            }

                            Divider().overlay(pal.outlineVariant)

                            let canSend = selectedPeer != nil && !vm.isSendingQuickDrop
                            HStack(spacing: 8) {
                                Button { showFilePicker = true } label: {
                                    Label(strings.qdPickFiles, systemImage: "doc")
                                        .font(.system(size: 12.5, weight: .semibold))
                                        .lineLimit(1)
                                        .minimumScaleFactor(0.85)
                                        .foregroundStyle(canSend ? pal.onPrimary : pal.onSurfaceVariant.opacity(0.5))
                                        .frame(maxWidth: .infinity, minHeight: 40)
                                        .padding(.horizontal, 8)
                                        .background(Capsule().fill(canSend ? pal.primary : pal.surfaceContainer))
                                }
                                .buttonStyle(.plain)
                                .disabled(!canSend)

                                PhotosPicker(selection: $selectedPhotos, maxSelectionCount: 20, matching: .any(of: [.images, .videos])) {
                                    Label(strings.qdPickPhotos, systemImage: "photo")
                                        .font(.system(size: 12.5, weight: .medium))
                                        .lineLimit(1)
                                        .minimumScaleFactor(0.85)
                                        .foregroundStyle(canSend ? pal.onSurface : pal.onSurfaceVariant.opacity(0.45))
                                        .frame(maxWidth: .infinity, minHeight: 40)
                                        .padding(.horizontal, 8)
                                        .background(Capsule().fill(pal.controlTrack))
                                        .overlay(Capsule().strokeBorder(pal.outlineVariant, lineWidth: 0.5))
                                }
                                .disabled(!canSend)

                                Button { showFolderPicker = true } label: {
                                    Label(strings.qdPickFolder, systemImage: "folder")
                                        .font(.system(size: 12.5, weight: .medium))
                                        .lineLimit(1)
                                        .minimumScaleFactor(0.85)
                                        .foregroundStyle(canSend ? pal.primary : pal.onSurfaceVariant.opacity(0.45))
                                        .frame(maxWidth: .infinity, minHeight: 40)
                                        .padding(.horizontal, 8)
                                        .background(Capsule().fill(pal.controlTrack))
                                        .overlay(Capsule().strokeBorder(pal.outlineVariant, lineWidth: 0.5))
                                }
                                .buttonStyle(.plain)
                                .disabled(!canSend)
                            }
                        }
                    }

                    // Receive policy segmented control
                    VStack(alignment: .leading, spacing: 8) {
                        Text(strings.qdPolicyLabel)
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(pal.onSurfaceVariant)
                            .padding(.horizontal, 4)

                        BlinkSegmentedControl(
                            options: [
                                BlinkSegmentedOption(FfiQuickDropReceivePolicy.autoAcceptSelf, label: strings.qdPolicyAutoSelf),
                                BlinkSegmentedOption(FfiQuickDropReceivePolicy.autoAcceptAll, label: strings.qdPolicyAutoAll),
                                BlinkSegmentedOption(FfiQuickDropReceivePolicy.alwaysAsk, label: strings.qdPolicyAlwaysAsk)
                            ],
                            selection: Binding(
                                get: { vm.quickDropPolicy },
                                set: { vm.setQuickDropPolicy($0) }
                            )
                        )
                    }

                    // History
                    HStack {
                        Text("\(strings.qdSessionsTitle) (\(vm.quickDropSessions.count))")
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(pal.onSurfaceVariant)
                        Spacer()
                        if !vm.quickDropSessions.isEmpty {
                            Button(strings.qdClearHistory) {
                                vm.clearQuickDropHistory()
                            }
                            .font(.system(size: 12, weight: .medium))
                            .foregroundStyle(pal.onSurfaceVariant)
                        }
                    }
                    .padding(.horizontal, 4)

                    if vm.quickDropSessions.isEmpty {
                        VStack(spacing: 10) {
                            Image(systemName: "arrow.up.forward")
                                .font(.system(size: 20))
                                .foregroundStyle(pal.primary.opacity(0.7))
                                .frame(width: 50, height: 50)
                                .background(Circle().fill(pal.tintSoft))
                            Text(strings.qdSessionsEmpty)
                                .font(.system(size: 12.5))
                                .foregroundStyle(pal.onSurfaceVariant)
                                .multilineTextAlignment(.center)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 32)
                    } else {
                        ForEach(vm.quickDropSessions, id: \.sessionId) { sess in
                            sessionCard(sess)
                        }
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
            }
        }
        .navigationTitle(strings.qdTitle)
        .navigationBarTitleDisplayMode(.inline)
        .toolbarBackground(.hidden, for: .navigationBar)
        .onAppear { vm.hideTabBar = true }
        .onDisappear { vm.hideTabBar = false }
        .sheet(isPresented: $showFilePicker) {
            #if canImport(UIKit)
            BlinkDocumentPicker(types: [.item], allowsMultiple: true) { urls in
                if let target = selectedPeer?.deviceId {
                    vm.sendQuickDrop(targetDeviceId: target, urls: urls)
                }
            }
            #endif
        }
        .sheet(isPresented: $showFolderPicker) {
            #if canImport(UIKit)
            BlinkDocumentPicker(types: [.folder], allowsMultiple: false) { urls in
                if let target = selectedPeer?.deviceId {
                    vm.sendQuickDrop(targetDeviceId: target, urls: urls)
                }
            }
            #endif
        }
        .onChange(of: selectedPhotos) { _, items in
            guard !items.isEmpty, let target = selectedPeer?.deviceId else { return }
            let failMsg = strings.mediaLoadFailed
            Task {
                var urls: [URL] = []
                var failedCount = 0
                for item in items {
                    if let tmp = await loadBlinkPickedMediaURL(from: item, prefix: "qd") {
                        urls.append(tmp)
                    } else {
                        failedCount += 1
                    }
                }
                await MainActor.run {
                    if !urls.isEmpty { vm.sendQuickDrop(targetDeviceId: target, urls: urls) }
                    if failedCount > 0 { vm.showToast(failMsg) }
                    selectedPhotos = []
                }
            }
        }
    }

    private func peerTile(_ dev: FfiDeviceInfo, selected: Bool) -> some View {
        let iconName = (dev.osName.lowercased().contains("android") || dev.osName.lowercased().contains("ios"))
            ? "iphone" : "laptopcomputer"
        let badge = dev.trustLevel == .selfCluster ? strings.trustSelf : (dev.trustLevel == .verified ? strings.trustVerified : strings.trustUnverified)
        return Button {
            vm.quickDropTargetDeviceId = dev.deviceId
        } label: {
            HStack(spacing: 8) {
                Image(systemName: iconName)
                    .font(.system(size: 16))
                    .foregroundStyle(selected ? pal.primary : pal.onSurfaceVariant)
                    .frame(width: 34, height: 34)
                    .background(Circle().fill(selected ? pal.badgeBg(pal.primary) : pal.controlTrack))
                VStack(alignment: .leading, spacing: 1) {
                    Text(dev.nickname)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(selected ? pal.primary : pal.onSurface)
                        .lineLimit(1)
                    Text(badge)
                        .font(.system(size: 11))
                        .foregroundStyle(pal.onSurfaceVariant)
                        .lineLimit(1)
                }
                Spacer(minLength: 0)
                if selected {
                    Image(systemName: "checkmark.circle.fill")
                        .font(.system(size: 16))
                        .foregroundStyle(pal.primary)
                }
            }
            .padding(.horizontal, 10)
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

    private func incomingCard(_ offer: FfiQuickDropSessionView) -> some View {
        BlinkGlassCard {
            VStack(alignment: .leading, spacing: 10) {
                Text("\(strings.qdIncomingTitle) · \(offer.peerName)")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(pal.onSurface)
                Text("\(offer.files.first?.relativePath ?? "") · \(formatBlinkBytes(offer.totalBytes))")
                    .font(.system(size: 12))
                    .foregroundStyle(pal.onSurfaceVariant)
                HStack(spacing: 10) {
                    Button(strings.qdDecline) { vm.respondQuickDrop(sessionId: offer.sessionId, accept: false) }
                        .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
                    Button(strings.qdAccept) { vm.respondQuickDrop(sessionId: offer.sessionId, accept: true) }
                        .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))
                }
            }
        }
    }

    private func sessionCard(_ sess: FfiQuickDropSessionView) -> some View {
        let isSending = sess.direction == .sending
        let isDone = sess.status == .completed
        let dirLabel = isSending ? (isDone ? strings.qdDirSent : strings.qdDirSending)
                                 : (isDone ? strings.qdDirReceived : strings.qdDirReceiving)
        let (statusText, statusColor): (String, Color) = {
            switch sess.status {
            case .pendingOffer: return (strings.qdStatusPending, pal.primary)
            case .transferring: return (strings.qdStatusTransferring, pal.primary)
            case .completed: return (strings.qdStatusCompleted, pal.success)
            case .declined: return (strings.qdStatusDeclined, pal.onSurfaceVariant)
            case .cancelled: return (strings.qdStatusCancelled, pal.onSurfaceVariant)
            case .failed: return (strings.qdStatusFailed, pal.error)
            }
        }()
        let fileSummary = sess.files.count == 1
            ? sess.files[0].relativePath
            : "\(sess.files.first?.relativePath ?? "") · \(sess.files.count)"
        let sizeText = isDone
            ? formatBlinkBytes(sess.totalBytes)
            : "\(formatBlinkBytes(sess.transferredBytes)) / \(formatBlinkBytes(sess.totalBytes))"

        return BlinkGlassCard(cornerRadius: 16, padding: 13) {
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 10) {
                    Image(systemName: isSending ? "arrow.up" : "arrow.down")
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(statusColor)
                        .frame(width: 36, height: 36)
                        .background(Circle().fill(pal.badgeBg(statusColor)))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(fileSummary)
                            .font(.system(size: 13.5, weight: .semibold))
                            .foregroundStyle(pal.onSurface)
                            .lineLimit(1)
                        Text("\(dirLabel) \(sess.peerName) · \(sizeText)")
                            .font(.system(size: 11.5))
                            .foregroundStyle(pal.onSurfaceVariant)
                            .lineLimit(2)
                    }
                    Spacer()
                    BlinkStatusPill(statusText, foreground: statusColor, background: pal.badgeBg(statusColor))
                }
                if sess.status == .transferring, sess.totalBytes > 0 {
                    ProgressView(value: Double(sess.transferredBytes), total: Double(sess.totalBytes))
                        .tint(pal.primary)
                }
                if sess.status == .pendingOffer || sess.status == .transferring {
                    HStack {
                        Spacer()
                        Button {
                            vm.cancelQuickDrop(sessionId: sess.sessionId)
                        } label: {
                            HStack(spacing: 4) {
                                Image(systemName: "xmark")
                                    .font(.system(size: 10.5, weight: .semibold))
                                Text(strings.actionCancel)
                                    .font(.system(size: BlinkType.caption, weight: .medium))
                            }
                            .foregroundStyle(pal.error)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(Capsule().fill(pal.badgeBg(pal.error)))
                        }
                        .buttonStyle(.plain)
                    }
                }
                if isDone && !isSending {
                    Label(strings.qdSavedHint, systemImage: "folder")
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(pal.success)
                }
                if let err = sess.error {
                    Text(err)
                        .font(.system(size: 11))
                        .foregroundStyle(pal.error)
                }
            }
        }
    }
}
