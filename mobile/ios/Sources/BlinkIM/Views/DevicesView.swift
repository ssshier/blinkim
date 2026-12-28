import SwiftUI

public struct DevicesView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    @State private var searchText = ""
    @State private var showScanner = false
    @State private var showQrSheet = false
    @State private var showManualConnect = false
    @State private var manualAddress = ""
    @State private var allowSelfInQr = true
    @State private var qrPayload: String?
    @State private var pinInput = ""
    @State private var deviceToRemove: FfiDeviceInfo?
    @FocusState private var pinFocused: Bool

    public init() {}

    private var filteredDevices: [FfiDeviceInfo] {
        vm.devices.filter { dev in
            guard dev.deviceId != vm.selfDeviceId else { return false }
            let q = searchText.trimmingCharacters(in: .whitespaces)
            if q.isEmpty { return true }
            return dev.nickname.localizedCaseInsensitiveContains(q)
                || dev.shortFingerprint.localizedCaseInsensitiveContains(q)
                || (dev.lastIp?.localizedCaseInsensitiveContains(q) ?? false)
        }
    }

    public var body: some View {
        ScrollView {
            VStack(spacing: 14) {
                HStack(spacing: 10) {
                    BlinkSelfAvatar(size: 34)
                    Text(strings.devicesTitle)
                        .font(.system(size: BlinkType.title, weight: .bold))
                        .foregroundStyle(pal.onSurface)
                    Text("\(vm.onlinePeerCount) \(strings.onlineSuffix)")
                        .font(.system(size: BlinkType.caption, weight: .medium))
                        .foregroundStyle(pal.onSurfaceVariant)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 3)
                        .background(Capsule().fill(pal.controlTrack))
                    Spacer()
                    BlinkCircleIconButton(systemImage: "link", tint: pal.primary) {
                        manualAddress = ""
                        showManualConnect = true
                    }
                    .accessibilityLabel(strings.manualConnectTitle)
                    BlinkCircleIconButton(systemImage: "arrow.clockwise", tint: pal.primary) {
                        vm.refreshDiscovery()
                    }
                    .accessibilityLabel(strings.actionRefresh)
                }
                .padding(.top, 4)

                BlinkSearchField(strings.devicesSearchPlaceholder, text: $searchText)

                HStack(spacing: 10) {
                    Button { showScanner = true } label: {
                        Label(strings.scanQrPair, systemImage: "qrcode.viewfinder")
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(BlinkPrimaryButtonStyle())

                    Button {
                        qrPayload = vm.createPairingQr(allowSelf: allowSelfInQr)
                        showQrSheet = true
                    } label: {
                        Label(strings.showQrPair, systemImage: "qrcode")
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary))
                }

                // Active pairing cards
                if let outgoing = vm.outgoingPairing {
                    BlinkGlassCard {
                        VStack(alignment: .leading, spacing: 10) {
                            Text(strings.pairingPinLabel)
                                .font(.system(size: 12, weight: .semibold))
                                .foregroundStyle(pal.onSurfaceVariant)
                            Text(outgoing.pin)
                                .font(.system(size: 28, weight: .bold, design: .monospaced))
                                .foregroundStyle(pal.primary)
                            HStack(spacing: 8) {
                                Button(strings.actionCancel) { vm.cancelPairing(deviceId: outgoing.deviceId) }
                                    .buttonStyle(BlinkTonalButtonStyle())
                                Button(strings.joinSelf) {
                                    vm.confirmPairing(deviceId: outgoing.deviceId, pin: outgoing.pin, markAsSelf: true)
                                }
                                .buttonStyle(BlinkPrimaryButtonStyle())
                            }
                        }
                    }
                }

                if let incoming = vm.incomingPairing {
                    BlinkGlassCard {
                        VStack(alignment: .leading, spacing: 10) {
                            Text("\(strings.pairingEnterPin) · \(incoming.shortFingerprint)")
                                .font(.system(size: 14, weight: .semibold))
                                .foregroundStyle(pal.onSurface)
                            TextField("000000", text: $pinInput)
                                .focused($pinFocused)
                                .keyboardType(.numberPad)
                                .font(.system(size: 20, weight: .semibold, design: .monospaced))
                                .padding(10)
                                .background(RoundedRectangle(cornerRadius: 12).fill(pal.surfaceLow))
                            HStack(spacing: 8) {
                                Button(strings.pairingConfirmTrust) {
                                    pinFocused = false
                                    vm.confirmPairing(deviceId: incoming.deviceId, pin: pinInput, markAsSelf: false)
                                    pinInput = ""
                                }
                                .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))
                                .disabled(pinInput.count != 6)
                                Button(strings.joinSelf) {
                                    pinFocused = false
                                    vm.confirmPairing(deviceId: incoming.deviceId, pin: pinInput, markAsSelf: true)
                                    pinInput = ""
                                }
                                .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary, fullWidth: true))
                                .disabled(pinInput.count != 6)
                            }
                            Button(strings.actionCancel) {
                                pinFocused = false
                                vm.cancelPairing(deviceId: incoming.deviceId)
                                pinInput = ""
                            }
                            .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
                        }
                    }
                }

                if let outgoingUp = vm.outgoingUpgrade {
                    BlinkGlassCard {
                        VStack(alignment: .leading, spacing: 10) {
                            HStack(spacing: 8) {
                                BlinkStatusPill(strings.trustSelf, foreground: pal.primary, background: pal.tintSoft, systemImage: "checkmark.shield")
                                Spacer()
                                ProgressView()
                                    .controlSize(.small)
                                    .tint(pal.primary)
                            }
                            Text("\(strings.upgradePendingTitle) · \(outgoingUp.shortFingerprint)")
                                .font(.system(size: 13.5, weight: .semibold))
                                .foregroundStyle(pal.onSurface)
                            Button(strings.actionCancel) {
                                vm.cancelSelfUpgrade(deviceId: outgoingUp.deviceId)
                            }
                            .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
                        }
                    }
                }

                if let upgrade = vm.incomingUpgrade {
                    BlinkGlassCard {
                        VStack(alignment: .leading, spacing: 10) {
                            BlinkStatusPill(strings.trustSelf, foreground: pal.primary, background: pal.tintSoft, systemImage: "checkmark.shield")
                            Text(upgrade.shortFingerprint)
                                .font(.system(size: 14, weight: .semibold))
                                .foregroundStyle(pal.onSurface)
                            HStack(spacing: 8) {
                                Button(strings.declineUpgrade) { vm.respondSelfUpgrade(deviceId: upgrade.deviceId, accept: false) }
                                    .buttonStyle(BlinkTonalButtonStyle())
                                Button(strings.acceptUpgrade) { vm.respondSelfUpgrade(deviceId: upgrade.deviceId, accept: true) }
                                    .buttonStyle(BlinkPrimaryButtonStyle())
                            }
                        }
                    }
                }

                HStack {
                    Circle().fill(pal.success).frame(width: 7, height: 7)
                    Text("\(strings.discoveredHeader) (\(filteredDevices.count))")
                        .font(.system(size: BlinkType.meta, weight: .semibold))
                        .foregroundStyle(pal.onSurfaceVariant)
                    Spacer()
                }
                .padding(.top, 2)

                if filteredDevices.isEmpty {
                    BlinkGlassCard {
                        VStack(alignment: .leading, spacing: 6) {
                            Text(strings.noDevicesTitle)
                                .font(.system(size: BlinkType.heading, weight: .semibold))
                                .foregroundStyle(pal.onSurface)
                            Text(strings.noDevicesDesc)
                                .font(.system(size: BlinkType.meta))
                                .foregroundStyle(pal.onSurfaceVariant)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                } else {
                    ForEach(filteredDevices, id: \.deviceId) { dev in
                        deviceCard(dev)
                    }
                }
            }
            .padding(.horizontal, 16)
            .padding(.bottom, 96)
        }
        .scrollDismissesKeyboard(.interactively)
        .toolbar {
            ToolbarItemGroup(placement: .keyboard) {
                Spacer()
                if pinFocused {
                    Button {
                        pinFocused = false
                    } label: {
                        Image(systemName: "keyboard.chevron.compact.down")
                    }
                    .accessibilityLabel(strings.actionClose)
                }
            }
        }
        .sheet(isPresented: $showScanner) {
            #if canImport(UIKit)
            BlinkQrScannerSheet(title: strings.scanQrPair) { code in
                vm.connectAndPairViaQr(uri: code, markAsSelf: true)
            }
            #endif
        }
        .sheet(isPresented: $showQrSheet, onDismiss: { vm.cancelPairingQr() }) {
            BlinkSheetScaffold(title: strings.pairingQrTitle) {
                VStack(spacing: 14) {
                    if let payload = qrPayload {
                        #if canImport(UIKit)
                        BlinkQrCodeView(payload: payload, size: 210)
                            .shadow(color: pal.glassShadow, radius: 10, y: 4)
                        #endif
                    }
                    BlinkGlassCard(cornerRadius: 14, padding: 14) {
                        Toggle(isOn: $allowSelfInQr) {
                            Text(strings.pairingQrAllowSelf)
                                .font(.system(size: 14, weight: .medium))
                                .foregroundStyle(pal.onSurface)
                        }
                        .tint(pal.primary)
                        .onChange(of: allowSelfInQr) { _, val in
                            qrPayload = vm.createPairingQr(allowSelf: val)
                        }
                    }
                }
                .frame(maxWidth: .infinity)
            } footer: {
                if let payload = qrPayload {
                    Button {
                        vm.copySensitiveLocal(payload)
                    } label: {
                        Label(strings.actionCopy, systemImage: "doc.on.doc")
                    }
                    .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary, fullWidth: true))
                }
                Button(strings.actionClose) { showQrSheet = false }
                    .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))
            }
            .presentationDetents([.height(470)])
        }
        .sheet(item: $deviceToRemove) { dev in
            BlinkSheetScaffold(title: strings.removeDevice, subtitle: "\(dev.nickname) · \(dev.shortFingerprint)") {
                EmptyView()
            } footer: {
                Button(strings.actionCancel) { deviceToRemove = nil }
                    .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
                Button(strings.actionDelete) {
                    vm.removeDevice(deviceId: dev.deviceId)
                    deviceToRemove = nil
                }
                .buttonStyle(BlinkDestructiveButtonStyle(fullWidth: true))
            }
            .presentationDetents([.height(210)])
        }
        .sheet(isPresented: $showManualConnect) {
            BlinkSheetScaffold(title: strings.manualConnectTitle) {
                BlinkGlassCard(cornerRadius: 16, padding: 14) {
                    BlinkTextField(
                        strings.manualConnectPlaceholder,
                        text: $manualAddress,
                        systemImage: "globe",
                        monospaced: true
                    )
                }
            } footer: {
                Button(strings.actionCancel) { showManualConnect = false }
                    .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
                Button(strings.manualConnectAction) {
                    vm.connectManualAddress(manualAddress)
                    showManualConnect = false
                }
                .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))
                .disabled(manualAddress.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            .presentationDetents([.height(250)])
        }
        .onChange(of: vm.incomingPairing?.deviceId) { _, _ in
            pinInput = ""
        }
        .onAppear {
            #if DEBUG
            if ProcessInfo.processInfo.environment["BLINK_SHEET"] == "qr" {
                qrPayload = vm.createPairingQr(allowSelf: allowSelfInQr)
                showQrSheet = true
            }
            #endif
        }
    }

    private func deviceCard(_ dev: FfiDeviceInfo) -> some View {
        let trustTuple: (String, Color, Color) = {
            switch dev.trustLevel {
            case .selfCluster: return (strings.trustSelf, pal.primary, pal.tintSoft)
            case .verified: return (strings.trustVerified, pal.success, pal.badgeBg(pal.success))
            case .unverified: return (strings.trustUnverified, pal.warning, pal.badgeBg(pal.warning))
            }
        }()
        let iconName = (dev.osName.lowercased().contains("android") || dev.osName.lowercased().contains("ios"))
            ? "iphone" : "laptopcomputer"

        return BlinkGlassCard(cornerRadius: 16, padding: 14) {
            VStack(spacing: 12) {
                HStack(spacing: 12) {
                    ZStack(alignment: .bottomTrailing) {
                        Circle()
                            .fill(pal.tintSoft)
                            .frame(width: 46, height: 46)
                            .overlay(
                                Image(systemName: iconName)
                                    .font(.system(size: BlinkIcon.card))
                                    .foregroundStyle(pal.primary)
                            )
                        Circle()
                            .fill(dev.online ? pal.success : pal.onSurfaceVariant.opacity(0.35))
                            .frame(width: 10, height: 10)
                    }
                    VStack(alignment: .leading, spacing: 2) {
                        Text(dev.nickname)
                            .font(.system(size: BlinkType.heading, weight: .semibold))
                            .foregroundStyle(pal.onSurface)
                        Text(dev.shortFingerprint)
                            .font(.system(size: BlinkType.caption, design: .monospaced))
                            .foregroundStyle(pal.onSurfaceVariant)
                        if let ip = dev.lastIp {
                            Text("\(ip):\(String(dev.port))")
                                .font(.system(size: BlinkType.caption, design: .monospaced))
                                .foregroundStyle(pal.onSurfaceVariant)
                        }
                    }
                    Spacer()
                    BlinkStatusPill(trustTuple.0, foreground: trustTuple.1, background: trustTuple.2)
                }

                HStack(spacing: 8) {
                    Button {
                        _ = vm.openDirectChat(peerId: dev.deviceId)
                    } label: {
                        Label(strings.openChat, systemImage: "message")
                    }
                    .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary))

                    if dev.trustLevel == .unverified {
                        Button {
                            vm.startPairing(deviceId: dev.deviceId)
                        } label: {
                            Label(strings.startPair, systemImage: "key")
                        }
                        .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary))
                    } else if dev.trustLevel == .verified {
                        Button {
                            vm.requestSelfUpgrade(deviceId: dev.deviceId, shortFp: dev.shortFingerprint)
                        } label: {
                            Label(strings.upgradeSelf, systemImage: "checkmark.shield")
                        }
                        .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary))
                        .disabled(!dev.online)
                    }

                    Spacer()

                    Button {
                        deviceToRemove = dev
                    } label: {
                        Image(systemName: "trash")
                            .font(.system(size: BlinkIcon.field))
                            .foregroundStyle(pal.onSurfaceVariant)
                            .frame(width: 38, height: 38)
                            .background(Circle().fill(pal.controlTrack))
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(strings.removeDevice)
                }
            }
        }
    }
}
