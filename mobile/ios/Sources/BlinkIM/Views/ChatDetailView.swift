import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

public struct ChatDetailView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    let convId: Data

    @State private var draft = ""
    @State private var replyTo: FfiMessageView?
    @State private var showFilePicker = false
    @State private var selectedPhoto: PhotosPickerItem?
    @State private var searchOpen = false
    @State private var searchQuery = ""
    @State private var showDetailsSheet = false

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
        .navigationTitle(conversation?.title ?? strings.chatTitle)
        .navigationBarTitleDisplayMode(.inline)
        .toolbarBackground(.hidden, for: .navigationBar)
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button {
                    withAnimation(.easeInOut(duration: 0.18)) {
                        searchOpen.toggle()
                        if !searchOpen { searchQuery = "" }
                    }
                } label: {
                    Image(systemName: searchOpen ? "xmark.circle" : "magnifyingglass")
                        .foregroundStyle(searchOpen ? pal.primary : pal.onSurface)
                }
                Button { showDetailsSheet = true } label: {
                    Image(systemName: "shield.checkmark")
                        .foregroundStyle(pal.onSurface)
                }
            }
        }
        .sheet(isPresented: $showDetailsSheet) {
            chatDetailsSheet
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
                } else {
                    VStack(alignment: .leading, spacing: 6) {
                        if let file = msg.file {
                            fileCard(msg: msg, file: file)
                        }
                        if !msg.plainText.isEmpty {
                            Text(msg.plainText)
                                .font(.system(size: BlinkType.body))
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

    private func fileCard(msg: FfiMessageView, file: FfiBlobRecord) -> some View {
        let progress = vm.transferProgress[file.blake3Hash]
        return HStack(spacing: 10) {
            Image(systemName: "doc.fill")
                .font(.system(size: 18))
                .foregroundStyle(pal.primary)
                .frame(width: 34, height: 34)
                .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(pal.tintSoft))
            VStack(alignment: .leading, spacing: 2) {
                Text(file.fileName)
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(pal.onSurface)
                    .lineLimit(1)
                if let (recv, total) = progress, total > 0 {
                    ProgressView(value: Double(recv), total: Double(total))
                        .tint(pal.primary)
                } else {
                    Text(formatBlinkBytes(file.sizeBytes))
                        .font(.system(size: 11))
                        .foregroundStyle(pal.onSurfaceVariant)
                }
            }
            if progress != nil {
                Button {
                    vm.cancelDownload(file.blake3Hash)
                } label: {
                    Image(systemName: "xmark.circle.fill")
                        .foregroundStyle(pal.error)
                }
                .buttonStyle(.plain)
            } else if file.localPath == nil {
                Button {
                    vm.requestMessageDownload(msg.msgId)
                } label: {
                    Image(systemName: "arrow.down.circle.fill")
                        .font(.system(size: 20))
                        .foregroundStyle(pal.primary)
                }
                .buttonStyle(.plain)
            }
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
                            fileCard(msg: pair.0, file: pair.1)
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
