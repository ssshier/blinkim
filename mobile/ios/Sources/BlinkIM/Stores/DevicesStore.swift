import Combine
import Foundation

public struct IncomingPairingPrompt: Identifiable, Equatable {
    public let deviceId: Data
    public let shortFingerprint: String
    public var id: Data { deviceId }

    public init(deviceId: Data, shortFingerprint: String) {
        self.deviceId = deviceId
        self.shortFingerprint = shortFingerprint
    }
}

public struct OutgoingPairingPrompt: Identifiable, Equatable {
    public let deviceId: Data
    public let pin: String
    public var id: Data { deviceId }

    public init(deviceId: Data, pin: String) {
        self.deviceId = deviceId
        self.pin = pin
    }
}

public struct SelfUpgradePrompt: Identifiable, Equatable {
    public let deviceId: Data
    public let shortFingerprint: String
    public let incoming: Bool
    public var id: Data { deviceId }

    public init(deviceId: Data, shortFingerprint: String, incoming: Bool) {
        self.deviceId = deviceId
        self.shortFingerprint = shortFingerprint
        self.incoming = incoming
    }
}

@MainActor
public final class DevicesStore: ObservableObject {
    @Published public var devices: [FfiDeviceInfo] = []
    @Published public var incomingPairing: IncomingPairingPrompt?
    @Published public var outgoingPairing: OutgoingPairingPrompt?
    @Published public var incomingUpgrade: SelfUpgradePrompt?
    @Published public var outgoingUpgrade: SelfUpgradePrompt?

    private let gatewayProvider: () -> BlinkEngineGateway?
    private let stringsProvider: () -> BlinkStrings
    private let onToast: (String) -> Void

    public init(
        gatewayProvider: @escaping () -> BlinkEngineGateway?,
        stringsProvider: @escaping () -> BlinkStrings = { .forLocale(.zhCN) },
        onToast: @escaping (String) -> Void
    ) {
        self.gatewayProvider = gatewayProvider
        self.stringsProvider = stringsProvider
        self.onToast = onToast
    }

    public func refresh() {
        guard let engine = gatewayProvider() else { return }
        devices = engine.listDiscoveredDevices()
    }

    public func onlinePeerCount(selfDeviceId: Data) -> Int {
        devices.filter { $0.online && $0.deviceId != selfDeviceId }.count
    }

    public func onlinePeersSorted(selfDeviceId: Data) -> [FfiDeviceInfo] {
        devices
            .filter { $0.online && $0.deviceId != selfDeviceId }
            .sorted { a, b in
                if a.trustLevel != b.trustLevel {
                    let rank: (FfiTrustLevel) -> Int = { level in
                        switch level {
                        case .selfCluster: return 2
                        case .verified: return 1
                        case .unverified: return 0
                        }
                    }
                    return rank(a.trustLevel) > rank(b.trustLevel)
                }
                return a.nickname.localizedCaseInsensitiveCompare(b.nickname) == .orderedAscending
            }
    }

    public func connectManualAddress(_ addr: String, silent: Bool = false) {
        let trimmed = addr.trimmingCharacters(in: .whitespacesAndNewlines)
        do {
            try gatewayProvider()?.connectManualAddress(ipPort: trimmed)
            if !silent {
                onToast(stringsProvider().connectingAddressToast(trimmed))
            }
        } catch {
            if !silent {
                onToast(error.localizedDescription)
            }
        }
    }

    public func startPairing(deviceId: Data) {
        do {
            if let pin = try gatewayProvider()?.startPairing(deviceId: deviceId) {
                outgoingPairing = OutgoingPairingPrompt(deviceId: deviceId, pin: pin)
            }
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func confirmPairing(deviceId: Data, pin: String, markAsSelf: Bool) {
        do {
            try gatewayProvider()?.confirmPairing(deviceId: deviceId, pin: pin, markAsSelf: markAsSelf)
            incomingPairing = nil
            outgoingPairing = nil
            refresh()
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func cancelPairing(deviceId: Data) {
        try? gatewayProvider()?.cancelPairing(deviceId: deviceId)
        incomingPairing = nil
        outgoingPairing = nil
    }

    public func createPairingQr(allowSelf: Bool) -> String? {
        try? gatewayProvider()?.createPairingQr(addrOverride: nil, allowSelf: allowSelf)
    }

    public func cancelPairingQr() {
        gatewayProvider()?.cancelPairingQr()
    }

    public func connectAndPairViaQr(uri: String, markAsSelf: Bool) {
        do {
            _ = try gatewayProvider()?.connectAndPairViaUri(uri: uri, markAsSelf: markAsSelf)
            onToast(stringsProvider().pairingStartedToast)
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func requestSelfUpgrade(deviceId: Data, shortFp: String) {
        do {
            try gatewayProvider()?.requestSelfUpgrade(deviceId: deviceId)
            outgoingUpgrade = SelfUpgradePrompt(deviceId: deviceId, shortFingerprint: shortFp, incoming: false)
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func respondSelfUpgrade(deviceId: Data, accept: Bool) {
        do {
            try gatewayProvider()?.respondSelfUpgrade(deviceId: deviceId, accept: accept)
            incomingUpgrade = nil
            refresh()
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func cancelSelfUpgrade(deviceId: Data) {
        try? gatewayProvider()?.cancelSelfUpgrade(deviceId: deviceId)
        outgoingUpgrade = nil
    }

    public func removeDevice(deviceId: Data) {
        do {
            try gatewayProvider()?.removeDevice(deviceId: deviceId)
            refresh()
        } catch {
            onToast(error.localizedDescription)
        }
    }

    public func onDeviceVerified(deviceId: Data) {
        refresh()
        if incomingPairing?.deviceId == deviceId { incomingPairing = nil }
        if outgoingPairing?.deviceId == deviceId { outgoingPairing = nil }
        if incomingUpgrade?.deviceId == deviceId { incomingUpgrade = nil }
        if outgoingUpgrade?.deviceId == deviceId { outgoingUpgrade = nil }
    }

    public func onPairingRequested(deviceId: Data, shortFp: String) {
        incomingPairing = IncomingPairingPrompt(deviceId: deviceId, shortFingerprint: shortFp)
    }

    public func onPairingFailed(deviceId: Data) {
        if incomingPairing?.deviceId == deviceId { incomingPairing = nil }
        if outgoingPairing?.deviceId == deviceId { outgoingPairing = nil }
        onToast(stringsProvider().pairingFailedToast)
    }

    public func onSelfUpgradeRequested(deviceId: Data, shortFp: String) {
        incomingUpgrade = SelfUpgradePrompt(deviceId: deviceId, shortFingerprint: shortFp, incoming: true)
    }

    public func onSelfUpgradeDeclined(deviceId: Data) {
        if outgoingUpgrade?.deviceId == deviceId { outgoingUpgrade = nil }
        onToast(stringsProvider().upgradeDeclinedToast)
    }
}
