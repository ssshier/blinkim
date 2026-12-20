import PhotosUI
import QuickLook
import SwiftUI
import UniformTypeIdentifiers

public struct ChatDetailView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings
    @Environment(\.dismiss) private var dismiss
    @ScaledMetric(relativeTo: .body) private var bodyFontSize: CGFloat = BlinkType.body

    let convId: Data

    @State private var draft = ""
    @State private var replyTo: FfiMessageView?
    @State private var showFilePicker = false
    @State private var selectedPhoto: PhotosPickerItem?
    @State private var searchOpen = false
    @State private var searchQuery = ""
    @State private var showDetailsSheet = false
    @State private var expandedClipIds: Set<Data> = []
    @State private var previewURL: URL?
    @State private var forwardingMsg: FfiMessageView?

    public init(convId: Data) {
        self.convId = convId
    }

    private var conversation: FfiConversationSummary? {
        vm.conversations.first { $0.convId == convId }
    }

    private var visibleMessages: [FfiMessageView] {
        let q = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines)
        guard searchOpen, !q.isEmpty else { return vm.activeMessages }
        return vm.activeMessages.filter {
            $0.plainText.localizedCaseInsensitiveContains(q)
                || ($0.file?.fileName.localizedCaseInsensitiveContains(q) ?? false)
        }
    }

    private var sharedFiles: [(FfiMessageView, FfiBlobRecord)] {
        vm.activeMessages.reversed().compactMap { msg in
            guard !msg.isRecalled, let f = msg.file else { return nil }
            return (msg, f)
        }
    }

    private var isZh: Bool {
        strings.totpTitle == "动态口令"
    }

    public var body: some View {
        BlinkBackdrop {
            VStack(spacing: 0) {
                // Custom borderless Mist Glass header (fixes iOS 27.3 Liquid Glass toolbar hiding shield button)
                HStack(spacing: 10) {
                    Button { dismiss() } label: {
                        Image(systemName: "chevron.left")
                            .font(.system(size: 16, weight: .semibold))
                            .foregroundStyle(pal.onSurface)
                            .frame(width: 34, height: 34)
                            .background(Circle().fill(pal.controlTrack))
                    }
                    .buttonStyle(.plain)

                    VStack(alignment: .leading, spacing: 1) {
                        HStack(spacing: 4) {
                            Text(conversation?.title ?? strings.chatTitle)
                                .font(.system(size: BlinkType.heading, weight: .semibold))
                                .foregroundStyle(pal.onSurface)
                                .lineLimit(1)
                            Image(systemName: "checkmark.shield.fill")
                                .font(.system(size: 12))
                                .foregroundStyle(pal.success)
                        }
                        Text(isZh ? "端到端加密会话" : "End-to-end encrypted")
                            .font(.system(size: BlinkType.badge))
                            .foregroundStyle(pal.onSurfaceVariant)
                            .lineLimit(1)
                    }

                    Spacer(minLength: 4)

                    Button {
                        withAnimation(.easeInOut(duration: 0.18)) {
                            searchOpen.toggle()
                            if !searchOpen { searchQuery = "" }
                        }
                    } label: {
                        Image(systemName: searchOpen ? "xmark" : "magnifyingglass")
                            .font(.system(size: 14.5, weight: .medium))
                            .foregroundStyle(searchOpen ? pal.primary : pal.onSurface)
                            .frame(width: 34, height: 34)
                            .background(Circle().fill(searchOpen ? pal.tintSoft : pal.controlTrack))
                    }
                    .buttonStyle(.plain)

                    Button { showDetailsSheet = true } label: {
                        Image(systemName: "checkmark.shield")
                            .font(.system(size: 15, weight: .medium))
                            .foregroundStyle(pal.onSurface)
                            .frame(width: 34, height: 34)
                            .background(Circle().fill(pal.controlTrack))
                    }
                    .buttonStyle(.plain)
                }
                .padding(.horizontal, 14)
                .padding(.top, 8)
                .padding(.bottom, 6)

                if searchOpen {
                    HStack(spacing: 8) {
                        BlinkSearchField(
                            isZh ? "搜索会话内消息或文件…" : "Search in chat…",
                            text: $searchQuery
                        )
                        if !searchQuery.trimmingCharacters(in: .whitespaces).isEmpty {
                            Text("\(visibleMessages.count)")
                                .font(.system(size: BlinkType.caption, weight: .medium))
                                .monospacedDigit()
                                .foregroundStyle(pal.onSurfaceVariant)
                                .padding(.horizontal, 8)
                                .padding(.vertical, 5)
                                .background(Capsule().fill(pal.controlTrack))
                        }
                    }
                    .padding(.horizontal, 14)
                    .padding(.vertical, 8)
                }

                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVStack(spacing: 8) {
                            ForEach(visibleMessages, id: \.msgId) { msg in
                                messageBubble(msg)
                                    .id(msg.msgId)
                            }
                            if searchOpen && !searchQuery.isEmpty && visibleMessages.isEmpty {
                                Text(isZh ? "没有匹配的消息" : "No matching messages")
                                    .font(.system(size: BlinkType.meta))
                                    .foregroundStyle(pal.onSurfaceVariant)
                                    .padding(.vertical, 28)
                            }
                            if vm.activeTypingSender != nil {
                                HStack {
                                    Text(strings.typingLabel)
                                        .font(.system(size: 12))
                                        .foregroundStyle(pal.onSurfaceVariant)
                                        .padding(.horizontal, 12)
                                        .padding(.vertical, 6)
                                        .background(Capsule().fill(pal.controlTrack))
                                    Spacer()
                                }
                            }
                        }
                        .padding(.horizontal, 14)
                        .padding(.vertical, 12)
                    }
                    .onChange(of: vm.activeMessages.count) { _, _ in
                        if let last = vm.activeMessages.last {
                            withAnimation { proxy.scrollTo(last.msgId, anchor: .bottom) }
                        }
                    }
                }

                // Reply bar
                if let reply = replyTo {
                    HStack(spacing: 8) {
                        RoundedRectangle(cornerRadius: 2)
                            .fill(pal.primary)
                            .frame(width: 3, height: 24)
                        Text(reply.plainText)
                            .font(.system(size: 12))
                            .foregroundStyle(pal.onSurfaceVariant)
                            .lineLimit(1)
                        Spacer()
                        Button { replyTo = nil } label: {
                            Image(systemName: "xmark.circle.fill")
                                .foregroundStyle(pal.onSurfaceVariant)
                        }
                        .buttonStyle(.plain)
                    }
                    .padding(.horizontal, 14)
                    .padding(.vertical, 6)
                    .background(pal.surfaceLow)
                }

                // Floating Mist Glass composer capsule
                HStack(spacing: 8) {
                    Menu {
                        Button { showFilePicker = true } label: {
                            Label(strings.sendFileAction, systemImage: "doc")
                        }
                        Button { vm.pushClipboard(convId: convId) } label: {
                            Label(strings.pushClipboardAction, systemImage: "doc.on.clipboard")
                        }
                    } label: {
                        Image(systemName: "plus.circle.fill")
                            .font(.system(size: 26))
                            .foregroundStyle(pal.primary)
                    }

                    PhotosPicker(selection: $selectedPhoto, matching: .any(of: [.images, .videos])) {
                        Image(systemName: "photo")
                            .font(.system(size: 19))
                            .foregroundStyle(pal.onSurfaceVariant)
                    }

                    TextField(strings.messagePlaceholder, text: $draft, axis: .vertical)
                        .lineLimit(1...4)
                        .font(.system(size: BlinkType.body))
                        .padding(.horizontal, 6)
                        .padding(.vertical, 6)

                    Button {
                        vm.sendText(convId: convId, text: draft, replyTo: replyTo?.msgId)
                        draft = ""
                        replyTo = nil
                    } label: {
                        Image(systemName: "arrow.up.circle.fill")
                            .font(.system(size: 28))
                            .foregroundStyle(
                                draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                                    ? pal.onSurfaceVariant.opacity(0.35)
                                    : pal.primary
                            )
                    }
                    .disabled(draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 7)
                .background(
                    Capsule(style: .continuous)
                        .fill(pal.glassGradient)
                        .shadow(color: pal.glassShadow, radius: 10, y: 3)
                )
                .overlay(
                    Capsule(style: .continuous)
                        .strokeBorder(pal.glassBorder, lineWidth: 0.75)
                )
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
            }
        }
        .toolbar(.hidden, for: .navigationBar)
        .onAppear {
            vm.hideTabBar = true
        }
        .onDisappear {
            vm.hideTabBar = false
        }
        .quickLookPreview($previewURL)
        .sheet(isPresented: $showDetailsSheet) {
            chatDetailsSheet
                .presentationDetents([.medium, .large])
        }
        .sheet(item: Binding(
            get: { forwardingMsg.map { ForwardMsgItem(msg: $0) } },
            set: { forwardingMsg = $0?.msg }
        )) { entry in
            forwardSheet(entry.msg)
                .presentationDetents([.medium, .large])
        }
        .sheet(isPresented: $showFilePicker) {
            #if canImport(UIKit)
            BlinkDocumentPicker(types: [.item], allowsMultiple: false) { urls in
                if let url = urls.first {
                    vm.sendFile(convId: convId, url: url)
                }
            }
            #endif
        }
        .onChange(of: selectedPhoto) { _, item in
            guard let item else { return }
            Task {
                if let data = try? await item.loadTransferable(type: Data.self) {
                    let tmp = FileManager.default.temporaryDirectory
                        .appendingPathComponent("photo_\(UUID().uuidString).jpg")
                    try? data.write(to: tmp)
                    await MainActor.run {
                        vm.sendFile(convId: convId, url: tmp)
                    }
                }
                await MainActor.run { selectedPhoto = nil }
            }
        }
    }

    private func messageBubble(_ msg: FfiMessageView) -> some View {
        let isMine = msg.senderId == vm.selfDeviceId
        return HStack {
            if isMine { Spacer(minLength: 48) }
            VStack(alignment: isMine ? .trailing : .leading, spacing: 4) {
                if msg.isRecalled {
                    Text(strings.recalledText)
                        .font(.system(size: 13).italic())
                        .foregroundStyle(pal.onSurfaceVariant)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                        .background(RoundedRectangle(cornerRadius: 14).fill(pal.controlTrack))
                } else if msg.plainText == "[Message could not be decrypted]" {
                    HStack(spacing: 8) {
                        Image(systemName: "exclamationmark.shield")
                            .font(.system(size: 14))
                            .foregroundStyle(pal.warning)
                        Text(strings.msgDecryptFailed)
                            .font(.system(size: BlinkType.caption))
                            .foregroundStyle(pal.warning)
                        Button {
                            vm.syncKeysNow()
                        } label: {
                            HStack(spacing: 3) {
                                Image(systemName: "arrow.triangle.2.circlepath")
                                    .font(.system(size: 10.5, weight: .semibold))
                                Text(strings.actionSyncKeys)
                                    .font(.system(size: BlinkType.caption, weight: .medium))
                            }
                            .foregroundStyle(pal.primary)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 4)
                            .background(Capsule().fill(pal.surfaceHigh.opacity(0.9)))
                        }
                        .buttonStyle(.plain)
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 8)
                    .background(Capsule().fill(pal.badgeBg(pal.warning)))
                    .overlay(Capsule().strokeBorder(pal.warning.opacity(0.28), lineWidth: 0.5))
                } else {
                    VStack(alignment: .leading, spacing: 6) {
                        if let file = msg.file {
                            fileCard(msg: msg, file: file, isMine: isMine)
                        } else if msg.msgType == .clipboard {
                            clipboardCard(msg: msg, isMine: isMine)
                        } else if !msg.plainText.isEmpty {
                            Text(msg.plainText)
                                .font(.system(size: bodyFontSize))
                                .lineSpacing(3)
                                .foregroundStyle(pal.onSurface)
                                .textSelection(.enabled)
                        }
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 9)
                    .background(
                        RoundedRectangle(cornerRadius: 16, style: .continuous)
                            .fill(isMine ? AnyShapeStyle(pal.userBubbleGradient) : AnyShapeStyle(pal.glassGradient))
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 16, style: .continuous)
                            .strokeBorder(pal.outlineVariant, lineWidth: 0.5)
                    )
                    .contextMenu {
                        Button {
                            vm.copyLocal(msg.plainText)
                        } label: {
                            Label(strings.actionCopy, systemImage: "doc.on.doc")
                        }
                        Button {
                            replyTo = msg
                        } label: {
                            Label(strings.replyAction, systemImage: "arrowshape.turn.up.left")
                        }
                        Button {
                            forwardingMsg = msg
                        } label: {
                            Label(strings.actionForward, systemImage: "arrowshape.turn.up.right")
                        }
                        Button {
                            vm.addReaction(msgId: msg.msgId, emoji: "👍", convId: convId)
                        } label: {
                            Label("👍", systemImage: "hand.thumbsup")
                        }
                        if isMine {
                            Button(role: .destructive) {
                                vm.recallMessage(msg.msgId, convId: convId)
                            } label: {
                                Label(strings.recallAction, systemImage: "arrow.uturn.backward")
                            }
                        }
                    }
                }

                if !msg.reactionsSummary.isEmpty {
                    HStack(spacing: 4) {
                        ForEach(msg.reactionsSummary, id: \.self) { r in
                            Text(r)
                                .font(.system(size: 11))
                                .padding(.horizontal, 6)
                                .padding(.vertical, 2)
                                .background(Capsule().fill(pal.controlTrack))
                        }
                    }
                }
            }
            if !isMine { Spacer(minLength: 48) }
        }
    }

    private func fileCard(msg: FfiMessageView, file: FfiBlobRecord, isMine: Bool) -> some View {
        let liveProgress = vm.transferProgress[file.blake3Hash]
        let persistedProgress: (UInt32, UInt32)? = (file.totalChunks > 0 && file.receivedChunks > 0 && file.receivedChunks < file.totalChunks)
            ? (file.receivedChunks, file.totalChunks)
            : nil
        let progress = liveProgress ?? persistedProgress
        let speedBps = vm.transferSpeed[file.blake3Hash]
        let isActive = vm.activeDownloads.contains(file.blake3Hash)
        let isSaved = file.localPath != nil
        let totalChunks = progress?.1 ?? 0
        let recvChunks = min(progress?.0 ?? 0, totalChunks)
        let hasPartial = totalChunks > 0 && recvChunks > 0 && recvChunks < totalChunks
        let pct = totalChunks > 0 ? min(99, Int((UInt64(recvChunks) * 100) / UInt64(totalChunks))) : 0
        let recvBytes: UInt64 = totalChunks > 0
            ? min(file.sizeBytes, UInt64(Double(file.sizeBytes) * Double(recvChunks) / Double(totalChunks)))
            : 0
        let etaLabel: String? = {
            guard let bps = speedBps, bps > 1.0, file.sizeBytes > recvBytes else { return nil }
            let rem = Double(file.sizeBytes - recvBytes)
            return blinkFormatEta(Int64(ceil(rem / bps)))
        }()
        let isPreparing = !isSaved && isActive && !hasPartial
        let isDownloading = !isSaved && isActive && hasPartial
        let isPaused = !isSaved && !isActive && hasPartial
        let extBadge = blinkFileExtBadge(file.fileName)
        let iconName = blinkFileIconName(file.fileName)
        let pillBg = pal.isDark ? pal.controlTrack : (isMine ? Color.white.opacity(0.78) : pal.controlTrack)

        return VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 10) {
                Image(systemName: iconName)
                    .font(.system(size: 18, weight: .medium))
                    .foregroundStyle(pal.primary)
                    .frame(width: 40, height: 40)
                    .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(pal.tintSoft))

                VStack(alignment: .leading, spacing: 4) {
                    Text(file.fileName)
                        .font(.system(size: BlinkType.ui, weight: .medium))
                        .foregroundStyle(pal.onSurface)
                        .lineLimit(2)
                        .textSelection(.enabled)

                    HStack(spacing: 5) {
                        Text(extBadge)
                            .font(.system(size: BlinkType.badge, weight: .semibold))
                            .foregroundStyle(pal.onSurfaceVariant)
                            .padding(.horizontal, 5)
                            .padding(.vertical, 1)
                            .background(RoundedRectangle(cornerRadius: 5, style: .continuous).fill(pal.controlTrack))

                        if isPreparing {
                            Text(strings.filePreparing)
                                .font(.system(size: BlinkType.caption, weight: .medium))
                                .foregroundStyle(pal.primary)
                        } else if isDownloading {
                            Text("\(pct)%")
                                .font(.system(size: BlinkType.caption, weight: .semibold).monospacedDigit())
                                .foregroundStyle(pal.primary)
                            if let bps = speedBps, bps > 0 {
                                Text("↓ \(formatBlinkBytes(UInt64(bps)))/s")
                                    .font(.system(size: BlinkType.caption).monospacedDigit())
                                    .foregroundStyle(pal.primary)
                            }
                        } else if isPaused {
                            Text(strings.filePaused)
                                .font(.system(size: BlinkType.badge, weight: .medium))
                                .foregroundStyle(pal.warning)
                                .padding(.horizontal, 6)
                                .padding(.vertical, 1)
                                .background(Capsule().fill(pal.badgeBg(pal.warning)))
                        } else if isSaved {
                            Text(formatBlinkBytes(file.sizeBytes))
                                .font(.system(size: BlinkType.caption).monospacedDigit())
                                .foregroundStyle(pal.onSurfaceVariant)
                            HStack(spacing: 2) {
                                Image(systemName: "checkmark")
                                    .font(.system(size: 9, weight: .bold))
                                Text(strings.fileReadyShort)
                                    .font(.system(size: BlinkType.badge, weight: .medium))
                            }
                            .foregroundStyle(pal.success)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 1)
                            .background(Capsule().fill(pal.badgeBg(pal.success)))
                        } else {
                            Text(formatBlinkBytes(file.sizeBytes))
                                .font(.system(size: BlinkType.caption).monospacedDigit())
                                .foregroundStyle(pal.onSurfaceVariant)
                        }
                    }
                }

                Spacer(minLength: 4)

                if isDownloading || isPreparing {
                    Button {
                        vm.cancelDownload(file.blake3Hash)
                    } label: {
                        HStack(spacing: 3) {
                            Image(systemName: "xmark")
                                .font(.system(size: 10, weight: .semibold))
                            Text(strings.actionCancel)
                                .font(.system(size: BlinkType.caption, weight: .medium))
                        }
                        .foregroundStyle(pal.error)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 5)
                        .background(Capsule().fill(pal.badgeBg(pal.error)))
                    }
                    .buttonStyle(.plain)
                } else if isPaused {
                    Button {
                        vm.requestMessageDownload(msg.msgId)
                    } label: {
                        HStack(spacing: 3) {
                            Image(systemName: "arrow.down")
                                .font(.system(size: 10.5, weight: .semibold))
                            Text(strings.actionResumeDownload)
                                .font(.system(size: BlinkType.caption, weight: .medium))
                        }
                        .foregroundStyle(pal.primary)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 5)
                        .background(Capsule().fill(pal.tintSoft))
                        .overlay(Capsule().strokeBorder(pal.tintBorder, lineWidth: 0.5))
                    }
                    .buttonStyle(.plain)
                } else if isSaved, let lp = file.localPath {
                    Button {
                        previewURL = URL(fileURLWithPath: lp)
                    } label: {
                        HStack(spacing: 3) {
                            Image(systemName: "eye")
                                .font(.system(size: 10.5, weight: .medium))
                            Text(strings.actionOpenFile)
                                .font(.system(size: BlinkType.caption, weight: .medium))
                        }
                        .foregroundStyle(pal.primary)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 5)
                        .background(Capsule().fill(pillBg))
                        .overlay(Capsule().strokeBorder(pal.outlineVariant, lineWidth: 0.5))
                    }
                    .buttonStyle(.plain)
                } else {
                    Button {
                        vm.requestMessageDownload(msg.msgId)
                    } label: {
                        HStack(spacing: 3) {
                            Image(systemName: "arrow.down")
                                .font(.system(size: 10.5, weight: .semibold))
                            Text(strings.downloadAction)
                                .font(.system(size: BlinkType.caption, weight: .medium))
                        }
                        .foregroundStyle(pal.primary)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 5)
                        .background(Capsule().fill(pillBg))
                        .overlay(Capsule().strokeBorder(pal.outlineVariant, lineWidth: 0.5))
                    }
                    .buttonStyle(.plain)
                }
            }

            if isPreparing || isDownloading || isPaused {
                VStack(spacing: 4) {
                    if isPreparing {
                        ProgressView()
                            .progressViewStyle(.linear)
                            .tint(pal.primary)
                    } else {
                        ProgressView(value: Double(recvChunks), total: Double(max(totalChunks, 1)))
                            .progressViewStyle(.linear)
                            .tint(isPaused ? pal.warning : pal.primary)
                    }
                    HStack {
                        Text("\(formatBlinkBytes(recvBytes)) / \(formatBlinkBytes(file.sizeBytes))")
                            .font(.system(size: BlinkType.caption).monospacedDigit())
                            .foregroundStyle(pal.onSurfaceVariant)
                        Spacer()
                        if isPreparing {
                            Text(strings.filePreparing)
                                .font(.system(size: BlinkType.caption))
                                .foregroundStyle(pal.onSurfaceVariant)
                        } else if isDownloading, let eta = etaLabel {
                            Text("\(strings.fileEtaPrefix) \(eta)")
                                .font(.system(size: BlinkType.caption).monospacedDigit())
                                .foregroundStyle(pal.onSurfaceVariant)
                        } else if isPaused {
                            Text("\(pct)%")
                                .font(.system(size: BlinkType.caption, weight: .medium).monospacedDigit())
                                .foregroundStyle(pal.warning)
                        }
                    }
                }
            }
        }
        .frame(minWidth: 236, idealWidth: 280, maxWidth: 320, alignment: .leading)
    }

    private func clipboardCard(msg: FfiMessageView, isMine: Bool) -> some View {
        let raw = msg.plainText
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        let (lines, chars) = blinkClipStats(raw)
        let isLong = !trimmed.isEmpty && (lines > 8 || chars > 260)
        let isExpanded = expandedClipIds.contains(msg.msgId)
        let meta = blinkFormatClipMeta(raw, linesUnit: strings.clipMetaLines, charsUnit: strings.clipMetaChars)
        let insetBg = pal.isDark ? pal.background.opacity(0.55) : (isMine ? Color.white.opacity(0.72) : pal.surfaceLow)
        let pillBg = pal.isDark ? pal.controlTrack : (isMine ? Color.white.opacity(0.78) : pal.controlTrack)

        return VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 7) {
                Image(systemName: "doc.on.clipboard")
                    .font(.system(size: 12.5, weight: .medium))
                    .foregroundStyle(pal.primary)
                    .frame(width: 24, height: 24)
                    .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(pal.tintSoft))
                Text(strings.clipSnapshot)
                    .font(.system(size: BlinkType.meta, weight: .semibold))
                    .foregroundStyle(pal.onSurface)
                if !trimmed.isEmpty {
                    Text(meta)
                        .font(.system(size: BlinkType.badge).monospacedDigit())
                        .foregroundStyle(pal.onSurfaceVariant)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 1.5)
                        .background(Capsule().fill(pal.controlTrack))
                }
                Spacer(minLength: 4)
                if !trimmed.isEmpty {
                    Button {
                        vm.copyLocal(raw)
                    } label: {
                        HStack(spacing: 3) {
                            Image(systemName: "doc.on.doc")
                                .font(.system(size: 10.5, weight: .medium))
                            Text(strings.actionCopy)
                                .font(.system(size: BlinkType.caption, weight: .medium))
                        }
                        .foregroundStyle(pal.primary)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 4)
                        .background(Capsule().fill(pillBg))
                        .overlay(Capsule().strokeBorder(pal.outlineVariant, lineWidth: 0.5))
                    }
                    .buttonStyle(.plain)
                }
            }

            VStack(alignment: .leading, spacing: 6) {
                Text(trimmed.isEmpty ? "—" : trimmed)
                    .font(.system(size: BlinkType.ui))
                    .lineSpacing(3)
                    .foregroundStyle(trimmed.isEmpty ? pal.onSurfaceVariant : pal.onSurface)
                    .lineLimit(isLong && !isExpanded ? 8 : nil)
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)

                if isLong {
                    Button {
                        if isExpanded {
                            expandedClipIds.remove(msg.msgId)
                        } else {
                            expandedClipIds.insert(msg.msgId)
                        }
                    } label: {
                        HStack(spacing: 4) {
                            Image(systemName: isExpanded ? "arrow.up" : "arrow.down")
                                .font(.system(size: 10.5, weight: .medium))
                            Text(isExpanded ? strings.clipCollapse : strings.clipExpand)
                                .font(.system(size: BlinkType.caption, weight: .medium))
                        }
                        .foregroundStyle(pal.primary)
                        .padding(.top, 2)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 11)
            .padding(.vertical, 8)
            .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(insetBg))
            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(pal.outlineVariant, lineWidth: 0.5))
        }
        .frame(minWidth: 236, idealWidth: 280, maxWidth: 320, alignment: .leading)
    }

    private func forwardSheet(_ msg: FfiMessageView) -> some View {
        BlinkSheetScaffold(
            title: strings.forwardToChatTitle,
            subtitle: msg.file?.fileName ?? String(msg.plainText.prefix(40))
        ) {
            BlinkGlassCard(cornerRadius: 16, padding: 6) {
                VStack(spacing: 0) {
                    ForEach(Array(vm.conversations.enumerated()), id: \.element.convId) { idx, c in
                        Button {
                            vm.forwardMessage(msg.msgId, to: c.convId)
                            forwardingMsg = nil
                        } label: {
                            HStack(spacing: 10) {
                                Text(String(c.title.prefix(1)).uppercased())
                                    .font(.system(size: 13, weight: .bold))
                                    .foregroundStyle(pal.primary)
                                    .frame(width: 32, height: 32)
                                    .background(Circle().fill(pal.tintSoft))
                                Text(c.title)
                                    .font(.system(size: BlinkType.body, weight: .medium))
                                    .foregroundStyle(pal.onSurface)
                                    .lineLimit(1)
                                Spacer()
                                Image(systemName: "arrowshape.turn.up.right")
                                    .font(.system(size: 12.5))
                                    .foregroundStyle(pal.onSurfaceVariant)
                            }
                            .padding(.horizontal, 10)
                            .padding(.vertical, 9)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        if idx < vm.conversations.count - 1 {
                            Divider().padding(.leading, 52).overlay(pal.outlineVariant)
                        }
                    }
                }
            }
        } footer: {
            Button(strings.actionCancel) { forwardingMsg = nil }
                .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
        }
    }

    private var chatDetailsSheet: some View {
        BlinkSheetScaffold(
            title: isZh ? "会话安全与文件" : "Security & Files",
            subtitle: conversation?.title ?? strings.chatTitle
        ) {
            BlinkGlassCard(cornerRadius: 16, padding: 14) {
                VStack(alignment: .leading, spacing: 10) {
                    HStack {
                        BlinkStatusPill(
                            isZh ? "端到端加密" : "End-to-End Encrypted",
                            foreground: pal.success,
                            background: pal.badgeBg(pal.success),
                            systemImage: "lock.fill"
                        )
                        Spacer()
                        if let conv = conversation {
                            Text("Epoch \(conv.currentEpoch)")
                                .font(.system(size: BlinkType.caption, weight: .medium))
                                .monospacedDigit()
                                .foregroundStyle(pal.onSurfaceVariant)
                        }
                    }
                    if let conv = conversation {
                        Divider().overlay(pal.outlineVariant)
                        Toggle(isOn: Binding(
                            get: { conv.pinned },
                            set: { vm.togglePinConversation(convId: convId, pinned: $0) }
                        )) {
                            Text(isZh ? "置顶此会话" : "Pin conversation")
                                .font(.system(size: BlinkType.ui, weight: .medium))
                                .foregroundStyle(pal.onSurface)
                        }
                        .tint(pal.primary)
                    }
                }
            }

            Text(isZh ? "共享文件 (\(sharedFiles.count))" : "Shared Files (\(sharedFiles.count))")
                .font(.system(size: BlinkType.caption, weight: .semibold))
                .foregroundStyle(pal.onSurfaceVariant)
                .padding(.top, 4)

            if sharedFiles.isEmpty {
                BlinkGlassCard(cornerRadius: 16, padding: 16) {
                    Text(isZh ? "暂无共享文件" : "No shared files yet")
                        .font(.system(size: BlinkType.meta))
                        .foregroundStyle(pal.onSurfaceVariant)
                        .frame(maxWidth: .infinity, alignment: .center)
                }
            } else {
                BlinkGlassCard(cornerRadius: 16, padding: 6) {
                    VStack(spacing: 0) {
                        ForEach(Array(sharedFiles.enumerated()), id: \.element.0.msgId) { idx, pair in
                            fileCard(msg: pair.0, file: pair.1, isMine: false)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 8)
                            if idx < sharedFiles.count - 1 {
                                Divider().padding(.leading, 54).overlay(pal.outlineVariant)
                            }
                        }
                    }
                }
            }
        } footer: {
            Button(strings.actionClose) { showDetailsSheet = false }
                .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))
        }
    }
}

private struct ForwardMsgItem: Identifiable {
    let msg: FfiMessageView
    var id: Data { msg.msgId }
}

func blinkClipStats(_ text: String) -> (lines: Int, chars: Int) {
    let chars = text.count
    let lines = text.isEmpty ? 0 : text.reduce(1) { $0 + ($1 == "\n" ? 1 : 0) }
    return (lines, chars)
}

func blinkFormatClipMeta(_ text: String, linesUnit: String, charsUnit: String) -> String {
    let (lines, chars) = blinkClipStats(text)
    return lines > 1 ? "\(lines) \(linesUnit) · \(chars) \(charsUnit)" : "\(chars) \(charsUnit)"
}

func blinkFormatEta(_ secs: Int64) -> String {
    if secs >= 3600 {
        return "\(secs / 3600)h \((secs % 3600) / 60)m"
    } else if secs >= 60 {
        let m = secs / 60
        let s = secs % 60
        return String(format: "%dm %02ds", m, s)
    } else {
        return "\(max(1, secs))s"
    }
}

func blinkFileExtBadge(_ fileName: String) -> String {
    let ext = (fileName as NSString).pathExtension.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
    if ext.isEmpty { return "FILE" }
    return ext.count > 4 ? String(ext.prefix(4)) : ext
}

func blinkFileIconName(_ fileName: String) -> String {
    switch (fileName as NSString).pathExtension.lowercased() {
    case "zip", "tar", "gz", "tgz", "bz2", "xz", "7z", "rar", "dmg", "iso":
        return "doc.zipper"
    case "rs", "js", "mjs", "ts", "tsx", "jsx", "py", "go", "java", "kt", "swift",
         "c", "cc", "cpp", "h", "hpp", "json", "toml", "yaml", "yml", "xml",
         "html", "css", "sql", "sh", "zsh":
        return "chevron.left.forwardslash.chevron.right"
    case "txt", "md", "pdf", "doc", "docx", "csv", "log", "rtf", "ftl":
        return "doc.text"
    default:
        return "doc"
    }
}
