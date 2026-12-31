import Foundation

@MainActor
public extension BlinkViewModel {
    func syncSharedPreferencesToAppGroup() {
        BlinkSharedDefaults.savePreferences(themeMode: themeMode, accent: accent, locale: locale)
    }

    func syncSharedPeersToAppGroup() {
        let peers = devices
            .filter { $0.deviceId != selfDeviceId }
            .map { dev in
                let trust: BlinkSharedTrustLevel = {
                    switch dev.trustLevel {
                    case .selfCluster: return .selfCluster
                    case .verified: return .verified
                    case .unverified: return .unverified
                    }
                }()
                return BlinkSharedPeer(
                    deviceIdHex: dev.deviceId.blinkHexString,
                    nickname: dev.nickname,
                    osName: dev.osName,
                    trustLevel: trust,
                    online: dev.online,
                    lastIp: dev.lastIp
                )
            }
        BlinkSharedDefaults.savePeers(peers)
    }

    func handleIncomingURL(_ url: URL) {
        guard let batchId = BlinkShareQueue.parseBatchId(from: url) else { return }
        consumePendingShare(batchId: batchId)
    }

    func checkPendingShareQueue() {
        guard pendingShareBatch == nil else { return }
        BlinkShareQueue.pruneStaleBatches()
        if let latest = BlinkShareQueue.loadLatestPendingBatch() {
            consumePendingShare(batchId: latest.manifest.batchId)
        }
    }

    func consumePendingShare(batchId: String) {
        guard let batch = BlinkShareQueue.loadBatch(batchId: batchId) else { return }
        let copy = BlinkShareCopy.forLocale(locale)

        if batch.manifest.mode == .myDevices {
            if let selfConv = conversations.first(where: { $0.convType == .selfCluster }) {
                dispatchBatchToMyDevices(batch, convId: selfConv.convId, toast: copy.sentToMyDevicesToast)
                return
            }
        } else if let targetHex = batch.manifest.targetDeviceIdHex,
                  let targetId = Data(blinkHexString: targetHex),
                  let peer = onlinePeersSorted.first(where: { $0.deviceId == targetId }) {
            let urls = buildQuickDropURLs(for: batch)
            if !urls.isEmpty {
                BlinkShareQueue.markBatchConsumed(batchId: batch.manifest.batchId)
                quickDropTargetDeviceId = peer.deviceId
                sendQuickDrop(targetDeviceId: peer.deviceId, urls: urls)
                showToast(copy.startedQuickDropToast(peer.nickname))
                return
            }
        }

        pendingShareBatch = batch
    }

    func dispatchPendingShare(to peer: FfiDeviceInfo) {
        guard let batch = pendingShareBatch else { return }
        let copy = BlinkShareCopy.forLocale(locale)
        let urls = buildQuickDropURLs(for: batch)
        guard !urls.isEmpty else {
            dismissPendingShare()
            return
        }
        BlinkShareQueue.markBatchConsumed(batchId: batch.manifest.batchId)
        pendingShareBatch = nil
        quickDropTargetDeviceId = peer.deviceId
        sendQuickDrop(targetDeviceId: peer.deviceId, urls: urls)
        showToast(copy.startedQuickDropToast(peer.nickname))
    }

    func dispatchPendingShareToMyDevices() {
        guard let batch = pendingShareBatch else { return }
        let copy = BlinkShareCopy.forLocale(locale)
        guard let selfConv = conversations.first(where: { $0.convType == .selfCluster }) else {
            return
        }
        pendingShareBatch = nil
        dispatchBatchToMyDevices(batch, convId: selfConv.convId, toast: copy.sentToMyDevicesToast)
    }

    func dismissPendingShare() {
        if let batch = pendingShareBatch {
            BlinkShareQueue.deleteBatch(batchId: batch.manifest.batchId)
        }
        pendingShareBatch = nil
    }

    private func buildQuickDropURLs(for batch: BlinkShareBatch) -> [URL] {
        var urls = batch.fileURLs
        if let text = batch.manifest.textContent?.trimmingCharacters(in: .whitespacesAndNewlines),
           !text.isEmpty {
            let txtURL = batch.directoryURL.appendingPathComponent("shared-text.txt")
            if (try? text.write(to: txtURL, atomically: true, encoding: .utf8)) != nil {
                urls.append(txtURL)
            }
        }
        return urls
    }

    private func dispatchBatchToMyDevices(_ batch: BlinkShareBatch, convId: Data, toast: String) {
        BlinkShareQueue.markBatchConsumed(batchId: batch.manifest.batchId)
        if let text = batch.manifest.textContent,
           !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            sendText(convId: convId, text: text)
        }
        for url in batch.fileURLs {
            sendFile(convId: convId, url: url)
        }
        selectedTab = .messages
        pendingOpenConvId = convId
        showToast(toast)
    }
}
