import Darwin
import Foundation

/// Native Apple Bonjour (`mDNSResponder`) advertiser and browser for `_blinkim._udp.`.
///
/// On iOS 14+, raw UDP multicast (`224.0.0.251:5353`) and UDP broadcast (`255.255.255.255`)
/// are blocked by the OS unless the app holds the restricted `com.apple.developer.networking.multicast`
/// entitlement. Using `NetService` / `NetServiceBrowser` goes through system `mDNSResponder`,
/// authorized by `NSBonjourServices: [_blinkim._udp]` in `Info.plist`, so iOS can discover
/// Windows/macOS/Linux/Android peers and be discovered by them without extra entitlements.
@MainActor
final class BlinkBonjourDiscovery: NSObject, @preconcurrency NetServiceBrowserDelegate, @preconcurrency NetServiceDelegate {
    private static let serviceType = "_blinkim._udp."
    private static let domain = "local."

    private var publisher: NetService?
    private var browser: NetServiceBrowser?
    private var resolvingServices: Set<NetService> = []
    private var lastProbedAddr: [String: Date] = [:]

    private var selfDeviceHex: String = ""
    private var selfFingerprint: String = ""
    private var deviceName: String = ""
    private var quicPort: UInt16 = 0
    private let onPeerEndpointResolved: (String) -> Void

    init(onPeerEndpointResolved: @escaping (String) -> Void) {
        self.onPeerEndpointResolved = onPeerEndpointResolved
        super.init()
    }

    func start(deviceId: Data, fingerprint: String, deviceName: String, port: UInt16) {
        guard port > 0 else { return }
        self.selfDeviceHex = deviceId.map { String(format: "%02x", $0) }.joined()
        self.selfFingerprint = fingerprint
        self.deviceName = deviceName
        self.quicPort = port

        stop()
        publishService()
        startBrowsing()
    }

    func updateDeviceName(_ newName: String) {
        guard !newName.isEmpty, newName != deviceName else { return }
        deviceName = newName
        guard publisher != nil, quicPort > 0 else { return }
        applyTxtRecord(to: publisher!)
    }

    func restartBrowsing() {
        guard quicPort > 0 else { return }
        if publisher == nil {
            publishService()
        }
        browser?.stop()
        browser?.delegate = nil
        resolvingServices.forEach {
            $0.stop()
            $0.delegate = nil
        }
        resolvingServices.removeAll()
        lastProbedAddr.removeAll()
        startBrowsing()
    }

    func stop() {
        browser?.stop()
        browser?.delegate = nil
        browser = nil

        resolvingServices.forEach {
            $0.stop()
            $0.delegate = nil
        }
        resolvingServices.removeAll()

        publisher?.stop()
        publisher?.delegate = nil
        publisher = nil
    }

    private func publishService() {
        let instanceName = "blink-\(selfFingerprint)"
        let service = NetService(
            domain: Self.domain,
            type: Self.serviceType,
            name: instanceName,
            port: Int32(quicPort)
        )
        service.delegate = self
        service.includesPeerToPeer = true
        applyTxtRecord(to: service)
        service.publish()
        self.publisher = service
    }

    private func applyTxtRecord(to service: NetService) {
        let dict: [String: Data] = [
            "did": Data(selfDeviceHex.utf8),
            "name": Data(deviceName.utf8),
            "os": Data("ios".utf8),
            "port": Data(String(quicPort).utf8),
            "v": Data("1".utf8),
        ]
        _ = service.setTXTRecord(NetService.data(fromTXTRecord: dict))
    }

    private func startBrowsing() {
        let b = NetServiceBrowser()
        b.delegate = self
        b.includesPeerToPeer = true
        b.searchForServices(ofType: Self.serviceType, inDomain: Self.domain)
        self.browser = b
    }

    // MARK: - NetServiceBrowserDelegate

    func netServiceBrowser(_ browser: NetServiceBrowser, didFind service: NetService, moreComing: Bool) {
        if service.name == "blink-\(selfFingerprint)" {
            return
        }
        resolvingServices.insert(service)
        service.delegate = self
        service.resolve(withTimeout: 5.0)
    }

    func netServiceBrowser(_ browser: NetServiceBrowser, didRemove service: NetService, moreComing: Bool) {
        resolvingServices.remove(service)
    }

    // MARK: - NetServiceDelegate

    func netServiceDidResolveAddress(_ sender: NetService) {
        defer {
            sender.stop()
            sender.delegate = nil
            resolvingServices.remove(sender)
        }

        if let txtData = sender.txtRecordData() {
            let txt = NetService.dictionary(fromTXTRecord: txtData)
            if let didData = txt["did"],
               let did = String(data: didData, encoding: .utf8)?.lowercased(),
               did == selfDeviceHex {
                return
            }
        }

        let port = sender.port
        guard port > 0, port <= 65535 else { return }
        guard let ip = Self.pickPreferredLanIPv4(from: sender.addresses ?? []) else { return }

        let endpoint = "\(ip):\(port)"
        let now = Date()
        if let last = lastProbedAddr[endpoint], now.timeIntervalSince(last) < 5.0 {
            return
        }
        lastProbedAddr[endpoint] = now
        onPeerEndpointResolved(endpoint)
    }

    func netService(_ sender: NetService, didNotResolve errorDict: [String: NSNumber]) {
        sender.stop()
        sender.delegate = nil
        resolvingServices.remove(sender)
    }

    // MARK: - IPv4 Priority Selection (mirrors Rust `blink-net::discovery::lan_ipv4`)

    private static func pickPreferredLanIPv4(from addresses: [Data]) -> String? {
        var candidates: [(UInt8, UInt32, String)] = []
        for data in addresses {
            data.withUnsafeBytes { raw in
                guard raw.count >= MemoryLayout<sockaddr_in>.size else { return }
                let family = raw.loadUnaligned(as: sockaddr.self).sa_family
                guard family == sa_family_t(AF_INET) else { return }
                let sin = raw.loadUnaligned(as: sockaddr_in.self)
                let hostOrder = UInt32(bigEndian: sin.sin_addr.s_addr)
                let a = UInt8((hostOrder >> 24) & 0xFF)
                let b = UInt8((hostOrder >> 16) & 0xFF)
                let c = UInt8((hostOrder >> 8) & 0xFF)
                let d = UInt8(hostOrder & 0xFF)

                // Exclude unspecified, loopback, multicast, broadcast, and VPN benchmark 198.18/15.
                if a == 0 || a == 127 || a >= 224 || (a == 198 && (b == 18 || b == 19)) {
                    return
                }
                let tier: UInt8
                if a == 192 && b == 168 {
                    tier = 0
                } else if a == 10 {
                    tier = 1
                } else if a == 172 && (16...31).contains(b) {
                    tier = 2
                } else if a == 169 && b == 254 {
                    tier = 4
                } else {
                    tier = 3
                }
                candidates.append((tier, hostOrder, "\(a).\(b).\(c).\(d)"))
            }
        }
        return candidates.min(by: { ($0.0, $0.1) < ($1.0, $1.1) })?.2
    }
}
