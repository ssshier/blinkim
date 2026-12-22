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
    @State private var isAwayFromBottom = false
    @State private var unreadBelowCount = 0
    @State private var prevMessageCount = 0

    private static let bottomSentinelId = "chat-bottom-sentinel"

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
                headerBar
                if searchOpen { searchBar }
                messageList
                if let reply = replyTo { replyBar(reply) }
                composerCapsule
            }
        }
        .toolbar(.hidden, for: .navigationBar)
        .onAppear { vm.hideTabBar = true }
        .onDisappear { vm.hideTabBar = false }
        .quickLookPreview($previewURL)
        .sheet(isPresented: $showDetailsSheet) {
            ChatDetailsSheet(
                convId: convId,
                conversation: conversation,
                sharedFiles: sharedFiles,
                isZh: isZh,
                onPreview: { previewURL = $0 },
                onDismiss: { showDetailsSheet = false }
            )
            .presentationDetents([.medium, .large])
        }
        .sheet(item: Binding(
            get: { forwardingMsg.map { ForwardMsgItem(msg: $0) } },
            set: { forwardingMsg = $0?.msg }
        )) { entry in
            ChatForwardSheet(msg: entry.msg, onDismiss: { forwardingMsg = nil })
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
                    await MainActor.run { vm.sendFile(convId: convId, url: tmp) }
                }
                await MainActor.run { selectedPhoto = nil }
            }
        }
    }

    private var headerBar: some View {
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
    }

    private var searchBar: some View {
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

    private var messageList: some View {
        ScrollViewReader { proxy in
            ZStack(alignment: .bottomTrailing) {
                ScrollView {
                    LazyVStack(spacing: 8) {
                        ForEach(visibleMessages, id: \.msgId) { msg in
                            ChatMessageBubbleView(
                                msg: msg,
                                convId: convId,
                                bodyFontSize: bodyFontSize,
                                expandedClipIds: $expandedClipIds,
                                onReply: { replyTo = $0 },
                                onForward: { forwardingMsg = $0 },
                                onPreview: { previewURL = $0 }
                            )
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
                        Color.clear
                            .frame(height: 1)
                            .id(Self.bottomSentinelId)
                            .onAppear {
                                isAwayFromBottom = false
                                unreadBelowCount = 0
                            }
                            .onDisappear {
                                if !visibleMessages.isEmpty && !searchOpen {
                                    isAwayFromBottom = true
                                }
                            }
                    }
                    .padding(.horizontal, 14)
                    .padding(.vertical, 12)
                }
                .onAppear {
                    prevMessageCount = vm.activeMessages.count
                    isAwayFromBottom = false
                    unreadBelowCount = 0
                    if !visibleMessages.isEmpty {
                        proxy.scrollTo(Self.bottomSentinelId, anchor: .bottom)
                    }
                }
                .onChange(of: vm.activeMessages.count) { _, newCount in
                    let addedCount = max(0, newCount - prevMessageCount)
                    let addedSlice = addedCount > 0 ? Array(vm.activeMessages.suffix(addedCount)) : []
                    prevMessageCount = newCount
                    let lastIsSelf = vm.activeMessages.last?.senderId == vm.selfDeviceId
                    if !isAwayFromBottom || lastIsSelf {
                        isAwayFromBottom = false
                        unreadBelowCount = 0
                        withAnimation(.easeOut(duration: 0.22)) {
                            proxy.scrollTo(Self.bottomSentinelId, anchor: .bottom)
                        }
                    } else if addedCount > 0 {
                        let incomingNew = addedSlice.filter {
                            $0.senderId != vm.selfDeviceId && $0.msgType != .system && !$0.isRecalled
                        }.count
                        if incomingNew > 0 {
                            unreadBelowCount += incomingNew
                        }
                    }
                }

                if isAwayFromBottom && !searchOpen && !visibleMessages.isEmpty {
                    jumpToBottomPill {
                        isAwayFromBottom = false
                        unreadBelowCount = 0
                        withAnimation(.easeOut(duration: 0.24)) {
                            proxy.scrollTo(Self.bottomSentinelId, anchor: .bottom)
                        }
                    }
                    .padding(.trailing, 14)
                    .padding(.bottom, 10)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
                }
            }
            .animation(.easeOut(duration: 0.2), value: isAwayFromBottom)
            .animation(.easeOut(duration: 0.2), value: unreadBelowCount)
        }
    }

    private func jumpToBottomPill(action: @escaping () -> Void) -> some View {
        let hasUnread = unreadBelowCount > 0
        return Button(action: action) {
            HStack(spacing: 6) {
                Image(systemName: "arrow.down")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(hasUnread ? pal.primary : pal.onSurface)
                if hasUnread {
                    Text(strings.chatNewMessagesBelow(unreadBelowCount))
                        .font(.system(size: BlinkType.caption, weight: .semibold))
                        .monospacedDigit()
                        .foregroundStyle(pal.primary)
                }
            }
            .padding(.horizontal, hasUnread ? 13 : 11)
            .frame(height: 36)
            .background(
                Capsule(style: .continuous)
                    .fill(pal.surfaceHigh.opacity(0.95))
                    .shadow(color: pal.glassShadow, radius: 10, y: 4)
            )
            .overlay(
                Capsule(style: .continuous)
                    .strokeBorder(
                        hasUnread ? pal.primary.opacity(0.36) : pal.glassBorder,
                        lineWidth: 0.85
                    )
            )
        }
        .buttonStyle(.plain)
        .accessibilityLabel(hasUnread ? strings.chatNewMessagesBelow(unreadBelowCount) : strings.chatJumpToBottom)
    }

    private func replyBar(_ reply: FfiMessageView) -> some View {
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

    private var composerCapsule: some View {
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
