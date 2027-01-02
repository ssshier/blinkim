import Foundation
#if canImport(XCTest)
import XCTest
#endif
#if canImport(BlinkIM)
@testable import BlinkIM
#endif

#if canImport(XCTest)
@MainActor
final class BlinkStoresTests: XCTestCase {

    private func makeDevice(id: UInt8, name: String, trust: FfiTrustLevel, online: Bool = true) -> FfiDeviceInfo {
        FfiDeviceInfo(
            deviceId: Data([id]), directChatId: Data([id]), shortFingerprint: "FP\(id)",
            nickname: name, trustLevel: trust, osName: "macOS", lastIp: "192.168.1.\(id)",
            port: 4433, online: online
        )
    }

    func testDevicesStoreSortingAndPairingLifecycle() {
        let gw = MockBlinkEngineGateway()
        let selfId = gw.stubSelfDeviceId
        gw.devices = [
            makeDevice(id: 1, name: "Zeta", trust: .unverified),
            makeDevice(id: 2, name: "Beta", trust: .selfCluster),
            makeDevice(id: 3, name: "Alpha", trust: .verified),
            makeDevice(id: 4, name: "Offline", trust: .selfCluster, online: false),
        ]

        let vm = BlinkViewModel(gateway: gw)
        XCTAssertTrue(vm.isReady)
        XCTAssertEqual(vm.onlinePeerCount, 3)
        XCTAssertEqual(vm.onlinePeersSorted.map(\.nickname), ["Beta", "Alpha", "Zeta"])

        let peerId = Data([1])
        vm.startPairing(deviceId: peerId)
        XCTAssertEqual(vm.outgoingPairing?.pin, "654321")

        vm.confirmPairing(deviceId: peerId, pin: "654321", markAsSelf: true)
        XCTAssertNil(vm.outgoingPairing)
        XCTAssertEqual(gw.confirmedPairings.count, 1)
        XCTAssertTrue(gw.confirmedPairings[0].2)

        vm.handleEvent(.pairingRequested(deviceId: peerId, shortFingerprint: "1122"))
        XCTAssertEqual(vm.incomingPairing?.shortFingerprint, "1122")
        XCTAssertEqual(vm.selectedTab, .devices)

        vm.handleEvent(.deviceVerified(deviceId: peerId, trustLevel: .selfCluster))
        XCTAssertNil(vm.incomingPairing)
    }

    func testChatStoreMessagingReactionsAndTransfers() {
        let gw = MockBlinkEngineGateway()
        let vm = BlinkViewModel(gateway: gw)

        vm.createGroup(title: "LAN Team", memberIds: [Data([1])])
        XCTAssertEqual(vm.conversations.count, 1)
        guard let convId = vm.conversations.first?.convId else {
            return XCTFail("Expected group conversation")
        }
        XCTAssertEqual(vm.activeConvId, convId)

        vm.sendText(convId: convId, text: "  Hello BlinkIM  ")
        XCTAssertEqual(vm.activeMessages.count, 1)
        XCTAssertEqual(vm.activeMessages[0].plainText, "Hello BlinkIM")

        let msgId = vm.activeMessages[0].msgId
        vm.addReaction(msgId: msgId, emoji: "👍", convId: convId)
        XCTAssertEqual(vm.activeMessages[0].reactionsSummary, ["👍"])

        vm.recallMessage(msgId, convId: convId)
        XCTAssertTrue(vm.activeMessages[0].isRecalled)

        vm.togglePinConversation(convId: convId, pinned: true)
        XCTAssertTrue(vm.conversations[0].pinned)

        let hash = Data([0xDE, 0xAD])
        let t0 = Date(timeIntervalSince1970: 1000)
        vm.chatStore.onTransferProgress(hash: hash, receivedChunks: 1, totalChunks: 4, now: t0)
        XCTAssertTrue(vm.activeDownloads.contains(hash))
        XCTAssertEqual(vm.transferProgress[hash]?.0, 1)

        vm.chatStore.onTransferProgress(hash: hash, receivedChunks: 3, totalChunks: 4, now: t0.addingTimeInterval(1.0))
        XCTAssertNotNil(vm.transferSpeed[hash])

        vm.chatStore.onTransferProgress(hash: hash, receivedChunks: 4, totalChunks: 4, now: t0.addingTimeInterval(2.0))
        XCTAssertFalse(vm.activeDownloads.contains(hash))
        XCTAssertNil(vm.transferProgress[hash])
    }

    func testTotpStoreCrudAndSensitiveCopy() {
        let gw = MockBlinkEngineGateway()
        let vm = BlinkViewModel(gateway: gw)

        vm.addTotpManual(issuer: "GitHub", account: "dev@example.com", secret: "JBSWY3DPEHPK3PXP", note: "work")
        XCTAssertEqual(vm.totpCodes.count, 1)
        XCTAssertFalse(vm.totpCodes[0].pinned)

        vm.togglePinTotp(vm.totpCodes[0])
        XCTAssertTrue(vm.totpCodes[0].pinned)

        vm.copySensitiveTotpCode("123456")
        XCTAssertEqual(gw.suppressedClipboardTexts, ["123456"])

        vm.syncTotpNow()
        XCTAssertEqual(gw.syncedTotpCount, 1)

        vm.deleteTotp(id: vm.totpCodes[0].id)
        XCTAssertTrue(vm.totpCodes.isEmpty)
    }

    func testQuickDropAndClipboardStores() {
        let gw = MockBlinkEngineGateway()
        let hash = Data([0x01, 0x02])
        gw.clipboardFullTextByHash[hash] = "Full clipboard content"
        let vm = BlinkViewModel(gateway: gw)

        vm.setQuickDropPolicy(.alwaysAsk)
        XCTAssertEqual(vm.quickDropPolicy, .alwaysAsk)
        XCTAssertEqual(gw.quickDropPolicyValue, .alwaysAsk)

        vm.respondQuickDrop(sessionId: Data([0x42]), accept: true)
        XCTAssertEqual(vm.quickDropSessions.count, 1)
        XCTAssertEqual(vm.quickDropSessions[0].status, .transferring)

        vm.clearQuickDropHistory()
        XCTAssertTrue(vm.quickDropSessions.isEmpty)
        XCTAssertEqual(gw.clearQuickDropCount, 1)

        vm.setAutoClipboardSync(true)
        XCTAssertTrue(vm.autoClipboardSync)
        vm.setDeviceName("Studio Mac")
        XCTAssertEqual(vm.deviceName, "Studio Mac")
    }

    func testChatFormatHelpersAndToolboxRegistry() {
        XCTAssertEqual(blinkClipStats("a\nb\nc").lines, 3)
        XCTAssertEqual(blinkClipStats("a\nb\nc").chars, 5)
        XCTAssertEqual(blinkFormatEta(45), "45s")
        XCTAssertEqual(blinkFormatEta(125), "2m 05s")
        XCTAssertEqual(blinkFormatEta(3660), "1h 1m")
        XCTAssertEqual(blinkFileExtBadge("archive.tar.gz"), "GZ")
        XCTAssertEqual(blinkFileExtBadge("README"), "FILE")
        XCTAssertEqual(blinkFileIconName("main.swift"), "chevron.left.forwardslash.chevron.right")
        XCTAssertEqual(blinkFileIconName("backup.zip"), "doc.zipper")

        XCTAssertEqual(BlinkToolboxRegistry.tools.map(\.id), [.quickDrop, .totp, .clipboard])
        XCTAssertEqual(BlinkToolboxRegistry.descriptor(for: "totp")?.id, .totp)
        XCTAssertNil(BlinkToolboxRegistry.descriptor(for: "unknown"))
    }

    func testAppBackupStorePrevalidatesBeforeShutdownAndRunsOffMainActor() async {
        let gw = MockBlinkEngineGateway()
        let vm = BlinkViewModel(gateway: gw)
        guard let store = vm.appBackupStore else {
            return XCTFail("Expected appBackupStore")
        }
        let pass = "StrongPass123!"

        guard let exportedURL = await store.exportBackupURL(
            passphrase: pass,
            includeIdentity: true,
            includeBlobs: true,
            includeClipboard: true
        ) else {
            return XCTFail("Expected exported backup URL")
        }
        defer { try? FileManager.default.removeItem(at: exportedURL) }
        XCTAssertEqual(gw.exportedBackupPaths.count, 1)

        // Wrong passphrase on inspect keeps staged file so retryInspect succeeds without re-picking
        gw.inspectBackupError = NSError(domain: "BlinkTest", code: 1, userInfo: [NSLocalizedDescriptionKey: "wrong password"])
        await store.inspectBackup(url: exportedURL, passphrase: "wrong-passphrase")
        XCTAssertNil(store.inspectedSummary)
        XCTAssertEqual(store.inspectedFileName, exportedURL.lastPathComponent)
        gw.inspectBackupError = nil
        await store.retryInspect(passphrase: pass)
        XCTAssertNotNil(store.inspectedSummary)
        store.clearInspection()

        // Inspect succeeds
        await store.inspectBackup(url: exportedURL, passphrase: pass)
        XCTAssertNotNil(store.inspectedSummary)

        // Wrong passphrase on replace MUST NOT shut down live engine
        gw.inspectBackupError = NSError(domain: "BlinkTest", code: 1, userInfo: [NSLocalizedDescriptionKey: "bad passphrase"])
        let badOk = await store.replaceIdentityWithInspectedBackup(passphrase: "WrongPass999!")
        XCTAssertFalse(badOk)
        XCTAssertEqual(gw.shutdownCallCount, 0)
        XCTAssertTrue(gw.replacedIdentityCalls.isEmpty)
        gw.inspectBackupError = nil

        // Archive without identity MUST NOT shut down live engine
        gw.inspectIncludesIdentity = false
        let noIdOk = await store.replaceIdentityWithInspectedBackup(passphrase: pass)
        XCTAssertFalse(noIdOk)
        XCTAssertEqual(gw.shutdownCallCount, 0)
        XCTAssertTrue(gw.replacedIdentityCalls.isEmpty)
        gw.inspectIncludesIdentity = true

        // Valid replace shuts down once and marks restartRequired
        let goodOk = await store.replaceIdentityWithInspectedBackup(passphrase: pass)
        XCTAssertTrue(goodOk)
        XCTAssertEqual(gw.shutdownCallCount, 1)
        XCTAssertEqual(gw.replacedIdentityCalls.count, 1)
        XCTAssertTrue(store.restartRequired)
    }

    func testSensitiveClipboardSuppressionForTotpExportAndPairingQr() {
        let gw = MockBlinkEngineGateway()
        let vm = BlinkViewModel(gateway: gw)

        vm.exportTotpUrisToClipboard()
        XCTAssertEqual(gw.suppressedClipboardTexts, ["otpauth://totp/GitHub:dev?secret=JBSWY3DPEHPK3PXP"])

        vm.copySensitiveLocal("blinkim://pair?id=secret")
        XCTAssertEqual(gw.suppressedClipboardTexts.last, "blinkim://pair?id=secret")
    }

    func testTotpTickerOnlyRunsWhenVisibleAndForegroundAndStopsOnShutdown() async {
        let gw = MockBlinkEngineGateway()
        let vm = BlinkViewModel(gateway: gw)

        // Not active initially
        XCTAssertFalse(vm.isTotpTickerActive)

        // Active only while TotpView is visible in foreground
        vm.setTotpViewVisible(true)
        XCTAssertTrue(vm.isTotpTickerActive)

        // Suspended in background, resumed in foreground
        vm.handleLifecycle(.background)
        XCTAssertFalse(vm.isTotpTickerActive)
        vm.handleLifecycle(.foreground)
        XCTAssertTrue(vm.isTotpTickerActive)

        // Stopped when leaving TotpView
        vm.setTotpViewVisible(false)
        XCTAssertFalse(vm.isTotpTickerActive)

        // Re-enable and verify shutdown stops it before replacing identity
        vm.setTotpViewVisible(true)
        XCTAssertTrue(vm.isTotpTickerActive)
        let pass = "StrongPass123!"
        guard let url = await vm.appBackupStore.exportBackupURL(
            passphrase: pass, includeIdentity: true, includeBlobs: false, includeClipboard: false
        ) else {
            return XCTFail("Expected backup URL")
        }
        defer { try? FileManager.default.removeItem(at: url) }
        await vm.appBackupStore.inspectBackup(url: url, passphrase: pass)
        let ok = await vm.appBackupStore.replaceIdentityWithInspectedBackup(passphrase: pass)
        XCTAssertTrue(ok)
        XCTAssertFalse(vm.isTotpTickerActive)
    }

    func testOpenDirectChatCloseConversationAndClipboardFullText() {
        let gw = MockBlinkEngineGateway()
        let hash = Data([0x0A, 0x0B])
        gw.clipboardFullTextByHash[hash] = "Full 100KB payload"
        let vm = BlinkViewModel(gateway: gw)

        vm.selectedTab = .devices
        let peerId = Data([0x07])
        let conv = vm.openDirectChat(peerId: peerId)
        XCTAssertNotNil(conv)
        XCTAssertEqual(vm.selectedTab, .messages)
        XCTAssertEqual(vm.activeConvId, peerId)

        vm.sendText(convId: peerId, text: "Ping")
        XCTAssertEqual(vm.activeMessages.count, 1)

        vm.closeActiveConversation()
        XCTAssertNil(vm.activeConvId)
        XCTAssertTrue(vm.activeMessages.isEmpty)
        XCTAssertFalse(vm.hideTabBar)

        XCTAssertEqual(vm.readClipboardFullText(hash: hash, fallback: "short"), "Full 100KB payload")
        XCTAssertEqual(vm.readClipboardFullText(hash: nil, fallback: "short"), "short")
    }

    func testLocalizedStoreToastsAcrossAllFourLocales() {
        let gw = MockBlinkEngineGateway()
        let vm = BlinkViewModel(gateway: gw)

        for loc in BlinkLocale.allCases {
            vm.locale = loc
            let s = vm.strings
            vm.devicesStore.onPairingFailed(deviceId: Data([1]))
            XCTAssertEqual(vm.toastMessage, s.pairingFailedToast)
            vm.devicesStore.onSelfUpgradeDeclined(deviceId: Data([1]))
            XCTAssertEqual(vm.toastMessage, s.upgradeDeclinedToast)
            XCTAssertFalse(s.chatE2eeSubtitle.isEmpty)
            XCTAssertFalse(s.totpMigrationTitle.isEmpty)
            XCTAssertFalse(s.upgradePendingTitle.isEmpty)
        }
    }

    func testFloatingToastToneClassificationAndDismiss() {
        XCTAssertEqual(blinkClassifyToastTone("当前系统剪贴板为空"), .warning)
        XCTAssertEqual(blinkClassifyToastTone("System clipboard is empty"), .warning)
        XCTAssertEqual(blinkClassifyToastTone("Pairing failed or expired"), .error)
        XCTAssertEqual(blinkClassifyToastTone("已推送当前系统剪贴板"), .success)
        XCTAssertEqual(blinkClassifyToastTone("Copied to local clipboard"), .success)
        XCTAssertEqual(blinkClassifyToastTone("Syncing keys"), .info)

        let gw = MockBlinkEngineGateway()
        let vm = BlinkViewModel(gateway: gw)
        vm.showToast("Copied")
        XCTAssertEqual(vm.toastMessage, "Copied")
        vm.dismissToast()
        XCTAssertNil(vm.toastMessage)

        XCTAssertEqual(blinkFormatBadgeCount(0), "")
        XCTAssertEqual(blinkFormatBadgeCount(1), "1")
        XCTAssertEqual(blinkFormatBadgeCount(9), "9")
        XCTAssertEqual(blinkFormatBadgeCount(99), "99")
        XCTAssertEqual(blinkFormatBadgeCount(100), "99+")
    }

    func testChatStoreScrollAnchorPersistenceAndNormalization() {
        let gw = MockBlinkEngineGateway()
        let vm = BlinkViewModel(gateway: gw)

        vm.createGroup(title: "Scroll Team", memberIds: [Data([1])])
        guard let convId = vm.conversations.first?.convId else {
            return XCTFail("Expected conversation")
        }
        vm.sendText(convId: convId, text: "First")
        vm.sendText(convId: convId, text: "Second")
        vm.sendText(convId: convId, text: "Third")
        let msgs = vm.activeMessages
        XCTAssertEqual(msgs.count, 3)

        // Default is .bottom
        XCTAssertEqual(vm.chatStore.savedScrollAnchor(for: convId), .bottom)

        // Scrolling up to an earlier message persists that anchor
        let midAnchor = ChatStore.normalizedScrollAnchor(scrolledMessageId: msgs[0].msgId, isAtBottom: false, messages: msgs)
        XCTAssertEqual(midAnchor, .message(msgs[0].msgId))
        vm.chatStore.saveScrollAnchor(midAnchor, for: convId)
        XCTAssertEqual(
            ChatStore.resolvedRestoreAnchor(saved: vm.chatStore.savedScrollAnchor(for: convId), messages: msgs),
            .message(msgs[0].msgId)
        )

        // Reaching the last message or bottom sentinel normalizes back to .bottom
        XCTAssertEqual(
            ChatStore.normalizedScrollAnchor(scrolledMessageId: msgs[2].msgId, isAtBottom: false, messages: msgs),
            .bottom
        )
        XCTAssertEqual(
            ChatStore.normalizedScrollAnchor(scrolledMessageId: msgs[0].msgId, isAtBottom: true, messages: msgs),
            .bottom
        )
        XCTAssertEqual(
            ChatStore.normalizedScrollAnchor(scrolledMessageId: nil, isAtBottom: false, messages: msgs),
            .bottom
        )
        vm.chatStore.saveScrollAnchor(.bottom, for: convId)
        XCTAssertEqual(
            ChatStore.resolvedRestoreAnchor(saved: vm.chatStore.savedScrollAnchor(for: convId), messages: msgs),
            .bottom
        )

        // Sending text or pushing clipboard resets a mid-list anchor to .bottom
        vm.chatStore.saveScrollAnchor(.message(msgs[0].msgId), for: convId)
        vm.sendText(convId: convId, text: "Fourth")
        XCTAssertEqual(vm.chatStore.savedScrollAnchor(for: convId), .bottom)

        vm.chatStore.saveScrollAnchor(.message(msgs[0].msgId), for: convId)
        vm.pushClipboard(convId: convId)
        XCTAssertEqual(vm.chatStore.savedScrollAnchor(for: convId), .bottom)

        // Stale message ID falls back to .bottom
        XCTAssertEqual(
            ChatStore.resolvedRestoreAnchor(saved: .message(Data([0xFF, 0xEE])), messages: vm.activeMessages),
            .bottom
        )

        // Deleting conversation clears saved scroll anchor
        vm.chatStore.saveScrollAnchor(.message(msgs[0].msgId), for: convId)
        vm.deleteConversation(convId)
        XCTAssertEqual(vm.chatStore.savedScrollAnchor(for: convId), .bottom)
    }

    func testLifecycleForegroundAndRefreshDiscoverySyncReboundPort() {
        let gw = MockBlinkEngineGateway()
        gw.stubLocalPort = 4433
        let vm = BlinkViewModel(gateway: gw)
        XCTAssertEqual(vm.listenPort, 4433)

        // Simulate iOS lock screen -> suspend -> inactive -> foreground with rebound QUIC port
        vm.handleLifecycle(.background)
        vm.handleLifecycle(.suspended)
        gw.portAfterLifecycleRecovery = 51234
        vm.handleLifecycle(.background)
        vm.handleLifecycle(.foreground)
        XCTAssertEqual(gw.lastLifecycleState, .foreground)
        XCTAssertEqual(vm.listenPort, 51234)

        // Manual refresh triggers onNetworkChanged and syncs any newly rebound port
        gw.portAfterLifecycleRecovery = 52345
        vm.refreshDiscovery()
        XCTAssertEqual(gw.onNetworkChangedCount, 1)
        XCTAssertEqual(vm.listenPort, 52345)
    }

    func testMarkdownAttributedStringAndPlainDetection() {
        XCTAssertTrue(blinkIsPlainMarkdown([]))
        XCTAssertTrue(blinkIsPlainMarkdown([.paragraph(spans: [.text(text: "hello")])]))
        XCTAssertFalse(blinkIsPlainMarkdown([
            .paragraph(spans: [.styled(text: "bold", bold: true, italic: false, strike: false)])
        ]))
        XCTAssertFalse(blinkIsPlainMarkdown([
            .codeBlock(lang: "swift", code: "let x = 1")
        ]))

        let attr = blinkMarkdownAttributedString(
            spans: [
                .text(text: "See "),
                .styled(text: "bold", bold: true, italic: false, strike: false),
                .text(text: " "),
                .styled(text: "del", bold: false, italic: false, strike: true),
                .text(text: " "),
                .code(code: "cargo test"),
                .text(text: " "),
                .link(label: "docs", url: "https://blinkim.local/docs"),
            ],
            baseSize: 15,
            textColor: .primary,
            accentColor: .blue,
            codeBg: .gray.opacity(0.2)
        )
        XCTAssertEqual(String(attr.characters), "See bold del  cargo test  docs")
        let hasLink = attr.runs.contains { $0.link == URL(string: "https://blinkim.local/docs") }
        XCTAssertTrue(hasLink)
        let hasStrike = attr.runs.contains { $0.strikethroughStyle == .single }
        XCTAssertTrue(hasStrike)

        XCTAssertEqual(blinkClipMarkdownPreview("a\nb\nc\nd", maxLines: 2, maxChars: 100), "a\nb")
        XCTAssertEqual(blinkClipMarkdownPreview("你好世界测试", maxLines: 6, maxChars: 4), "你好世界")

        let cached1 = blinkCachedParseMarkdown("Hi **bold** `code`")
        let cached2 = blinkCachedParseMarkdown("Hi **bold** `code`")
        XCTAssertEqual(cached1, cached2)
        XCTAssertFalse(blinkIsPlainMarkdown(cached1))

        let segments = blinkMentionSegments("提醒 @Alice 和 hi@blinkim.local @所有人", mentionNames: ["Alice"])
        XCTAssertEqual(segments.map(\.0), ["提醒 ", "@Alice", " 和 hi@blinkim.local ", "@所有人"])
        XCTAssertEqual(segments.map(\.1), [false, true, false, true])

        let mentioned = blinkMarkdownAttributedString(
            spans: [.text(text: "Hi @Alice")],
            baseSize: 15,
            textColor: .primary,
            accentColor: .blue,
            codeBg: .gray.opacity(0.2),
            mentionNames: ["Alice"],
            highlightMentions: true
        )
        XCTAssertTrue(mentioned.runs.contains { String(mentioned[$0.range].characters) == "@Alice" && $0.foregroundColor == .blue })

        let htmlData = "<h2>Note</h2><p>See <strong>bold</strong> &amp; <a href=\"https://blinkim.local\">docs</a></p>".data(using: .utf8)
        let richMd = blinkConvertRichPasteItem(htmlData: htmlData, rtfData: nil, plainText: "Note\nSee bold & docs")
        XCTAssertEqual(richMd, "## Note\n\nSee **bold** & [docs](https://blinkim.local)")

        let rtfAttr = NSMutableAttributedString(string: "BoldRTF and ItalicRTF")
        rtfAttr.addAttribute(.font, value: UIFont.boldSystemFont(ofSize: 15), range: NSRange(location: 0, length: 7))
        rtfAttr.addAttribute(.font, value: UIFont.italicSystemFont(ofSize: 15), range: NSRange(location: 12, length: 9))
        let rtf = try? rtfAttr.data(
            from: NSRange(location: 0, length: rtfAttr.length),
            documentAttributes: [.documentType: NSAttributedString.DocumentType.rtf]
        )
        let rtfMd = blinkConvertRichPasteItem(htmlData: nil, rtfData: rtf, plainText: "BoldRTF and ItalicRTF")
        XCTAssertTrue(rtfMd.contains("**BoldRTF**"), "unexpected RTF markdown: \(rtfMd)")
        XCTAssertTrue(rtfMd.contains("*ItalicRTF*"), "unexpected RTF markdown: \(rtfMd)")
    }
}
#endif

