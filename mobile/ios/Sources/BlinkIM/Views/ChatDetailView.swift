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
    @State private var pendingPreviewURL: URL?
    @State private var forwardingMsg: FfiMessageView?
    @State private var reactingMsg: FfiMessageView?
    @State private var isAwayFromBottom = false
    @State private var unreadBelowCount = 0
    @State private var prevTailMsgId: Data?
    @State private var scrolledMessageId: Data?
    @State private var isTrackingScroll = false
    @State private var hasRestoredScroll = false
    @State private var restoreTask: Task<Void, Never>?
    @State private var isComposerFocused = false

    private struct MessageTailKey: Equatable {
        let count: Int
        let lastMsgId: Data?
    }

    private var messageTailKey: MessageTailKey {
        MessageTailKey(count: vm.activeMessages.count, lastMsgId: vm.activeMessages.last?.msgId)
    }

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

    public var body: some View {
        BlinkBackdrop {
            VStack(spacing: 0) {
                headerBar
                if searchOpen { searchBar }
                messageList
                    .safeAreaInset(edge: .bottom, spacing: 0) {
                        VStack(spacing: 0) {
                            if let reply = replyTo { replyBar(reply) }
                            composerCapsule
                        }
                    }
            }
        }
        .toolbar(.hidden, for: .navigationBar)
        .onAppear {
            vm.hideTabBar = true
            if vm.activeConvId != convId {
                vm.openConversation(convId)
            }
        }
        .onDisappear {
            restoreTask?.cancel()
            restoreTask = nil
            isTrackingScroll = false
            hasRestoredScroll = false
            if vm.activeConvId == convId {
                vm.closeActiveConversation()
            }
        }
        .quickLookPreview($previewURL)
        .sheet(isPresented: $showDetailsSheet, onDismiss: {
            if let url = pendingPreviewURL {
                pendingPreviewURL = nil
                previewURL = url
            }
        }) {
            ChatDetailsSheet(
                convId: convId,
                conversation: conversation,
                sharedFiles: sharedFiles,
                onPreview: { url in
                    pendingPreviewURL = url
                    showDetailsSheet = false
                },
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
        .sheet(item: Binding(
            get: { reactingMsg.map { ReactMsgItem(msg: $0) } },
            set: { reactingMsg = $0?.msg }
        )) { entry in
            ChatReactionPickerSheet(
                onSelect: { emoji in
                    vm.addReaction(msgId: entry.msg.msgId, emoji: emoji, convId: convId)
                },
                onDismiss: { reactingMsg = nil }
            )
            .presentationDetents([.medium])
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
            let failMsg = strings.mediaLoadFailed
            Task {
                if let tmp = await loadBlinkPickedMediaURL(from: item, prefix: "photo") {
                    await MainActor.run { vm.sendFile(convId: convId, url: tmp) }
                } else {
                    await MainActor.run { vm.showToast(failMsg) }
                }
                await MainActor.run { selectedPhoto = nil }
            }
        }
    }

    private var headerBar: some View {
        HStack(spacing: 10) {
            BlinkCircleIconButton(systemImage: "chevron.left", size: 38, tint: pal.onSurface) {
                restoreTask?.cancel()
                restoreTask = nil
                isTrackingScroll = false
                isComposerFocused = false
                dismiss()
            }
            .accessibilityLabel(strings.actionBack)

            VStack(alignment: .leading, spacing: 1) {
                HStack(spacing: 4) {
                    Text(conversation?.title ?? strings.chatTitle)
                        .font(.system(size: BlinkType.heading, weight: .semibold))
                        .foregroundStyle(pal.onSurface)
                        .lineLimit(1)
                    Image(systemName: "checkmark.shield.fill")
                        .font(.system(size: BlinkIcon.inline))
                        .foregroundStyle(pal.success)
                }
                Text(strings.chatE2eeSubtitle)
                    .font(.system(size: BlinkType.badge))
                    .foregroundStyle(pal.onSurfaceVariant)
                    .lineLimit(1)
            }

            Spacer(minLength: 4)

            BlinkCircleIconButton(
                systemImage: searchOpen ? "xmark" : "magnifyingglass",
                size: 38,
                tint: searchOpen ? pal.primary : pal.onSurface,
                surfaceTint: searchOpen ? pal.primary.opacity(0.22) : nil
            ) {
                isComposerFocused = false
                withAnimation(.easeInOut(duration: 0.18)) {
                    searchOpen.toggle()
                    if !searchOpen { searchQuery = "" }
                }
            }
            .accessibilityLabel(searchOpen ? strings.actionClose : strings.chatSearchInChat)

            BlinkCircleIconButton(systemImage: "checkmark.shield", size: 38, tint: pal.onSurface) {
                isComposerFocused = false
                showDetailsSheet = true
            }
            .accessibilityLabel(strings.chatSecurityDetailsTitle)
        }
        .padding(.horizontal, 14)
        .padding(.top, 8)
        .padding(.bottom, 6)
    }

    private var searchBar: some View {
        HStack(spacing: 8) {
            BlinkSearchField(
                strings.chatSearchInChat,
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

    private func restoreInitialScroll(proxy: ScrollViewProxy) {
        guard !hasRestoredScroll, !vm.activeMessages.isEmpty else { return }
        hasRestoredScroll = true
        prevTailMsgId = vm.activeMessages.last?.msgId
        let saved = vm.chatStore.savedScrollAnchor(for: convId)
        let target = ChatStore.resolvedRestoreAnchor(saved: saved, messages: vm.activeMessages) ?? .bottom
        switch target {
        case .message(let msgId):
            isAwayFromBottom = true
            scrolledMessageId = msgId
            proxy.scrollTo(msgId, anchor: .bottom)
        case .bottom:
            isAwayFromBottom = false
            unreadBelowCount = 0
            scrolledMessageId = nil
            proxy.scrollTo(Self.bottomSentinelId, anchor: .bottom)
        }
        restoreTask?.cancel()
        restoreTask = Task { @MainActor in
            await Task.yield()
            guard !Task.isCancelled, vm.activeConvId == convId else { return }
            if target == .bottom && !isAwayFromBottom && !searchOpen {
                proxy.scrollTo(Self.bottomSentinelId, anchor: .bottom)
            }
            isTrackingScroll = true
        }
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
                                onReact: { reactingMsg = $0 },
                                onPreview: { previewURL = $0 }
                            )
                            .id(msg.msgId)
                        }
                        if searchOpen && !searchQuery.isEmpty && visibleMessages.isEmpty {
                            Text(strings.chatSearchNoMatches)
                                .font(.system(size: BlinkType.meta))
                                .foregroundStyle(pal.onSurfaceVariant)
                                .padding(.vertical, 28)
                        }
                        if vm.activeTypingSender != nil {
                            HStack {
                                Text(strings.typingLabel)
                                    .font(.system(size: BlinkType.meta))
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
                                if isTrackingScroll && !searchOpen && vm.activeConvId == convId {
                                    vm.chatStore.saveScrollAnchor(.bottom, for: convId)
                                }
                            }
                            .onDisappear {
                                guard isTrackingScroll && !visibleMessages.isEmpty && !searchOpen else { return }
                                isAwayFromBottom = true
                                if vm.activeConvId == convId {
                                    let normalized = ChatStore.normalizedScrollAnchor(
                                        scrolledMessageId: scrolledMessageId,
                                        isAtBottom: false,
                                        messages: vm.activeMessages
                                    )
                                    vm.chatStore.saveScrollAnchor(normalized, for: convId)
                                }
                            }
                    }
                    .scrollTargetLayout()
                    .padding(.horizontal, 14)
                    .padding(.vertical, 12)
                }
                .defaultScrollAnchor(.bottom)
                .scrollPosition(id: $scrolledMessageId, anchor: .bottom)
                .scrollDismissesKeyboard(.interactively)
                .onChange(of: scrolledMessageId) { _, newId in
                    guard isTrackingScroll, !searchOpen, !visibleMessages.isEmpty, vm.activeConvId == convId else { return }
                    let normalized = ChatStore.normalizedScrollAnchor(
                        scrolledMessageId: newId,
                        isAtBottom: !isAwayFromBottom,
                        messages: vm.activeMessages
                    )
                    if normalized == .bottom {
                        isAwayFromBottom = false
                        unreadBelowCount = 0
                    }
                    vm.chatStore.saveScrollAnchor(normalized, for: convId)
                }
                .onChange(of: isComposerFocused) { _, focused in
                    guard focused, !isAwayFromBottom, !visibleMessages.isEmpty else { return }
                    Task { @MainActor in
                        try? await Task.sleep(nanoseconds: 180_000_000)
                        guard isComposerFocused, !isAwayFromBottom, !visibleMessages.isEmpty else { return }
                        withAnimation(.easeOut(duration: 0.22)) {
                            proxy.scrollTo(Self.bottomSentinelId, anchor: .bottom)
                        }
                    }
                }
                .onAppear { restoreInitialScroll(proxy: proxy) }
                .onChange(of: messageTailKey) { _, newKey in
                    if !hasRestoredScroll {
                        restoreInitialScroll(proxy: proxy)
                        return
                    }
                    let msgs = vm.activeMessages
                    let addedSlice: [FfiMessageView]
                    if let prevId = prevTailMsgId, let idx = msgs.lastIndex(where: { $0.msgId == prevId }) {
                        let nextIdx = msgs.index(after: idx)
                        addedSlice = nextIdx < msgs.endIndex ? Array(msgs[nextIdx...]) : []
                    } else {
                        addedSlice = msgs
                    }
                    prevTailMsgId = newKey.lastMsgId

                    guard !addedSlice.isEmpty else { return }
                    let lastIsSelf = msgs.last?.senderId == vm.selfDeviceId
                    if !isAwayFromBottom || lastIsSelf {
                        isAwayFromBottom = false
                        unreadBelowCount = 0
                        vm.chatStore.saveScrollAnchor(.bottom, for: convId)
                        withAnimation(.easeOut(duration: 0.22)) {
                            proxy.scrollTo(Self.bottomSentinelId, anchor: .bottom)
                        }
                    } else {
                        let incomingNew = addedSlice.filter {
                            $0.senderId != vm.selfDeviceId && $0.msgType != .system && !$0.isRecalled
                        }.count
                        if incomingNew > 0 {
                            unreadBelowCount += incomingNew
                        }
                    }
                }

                if isAwayFromBottom && !searchOpen && !visibleMessages.isEmpty {
                    ChatJumpToBottomPill(unreadCount: unreadBelowCount) {
                        isAwayFromBottom = false
                        unreadBelowCount = 0
                        vm.chatStore.saveScrollAnchor(.bottom, for: convId)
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

    private func replyBar(_ reply: FfiMessageView) -> some View {
        HStack(spacing: 8) {
            RoundedRectangle(cornerRadius: 2)
                .fill(pal.primary)
                .frame(width: 3, height: 24)
            Text(reply.plainText)
                .font(.system(size: BlinkType.meta))
                .foregroundStyle(pal.onSurfaceVariant)
                .lineLimit(1)
            Spacer()
            Button { replyTo = nil } label: {
                Image(systemName: "xmark.circle.fill")
                    .font(.system(size: BlinkIcon.field))
                    .foregroundStyle(pal.onSurfaceVariant)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(strings.chatCancelReply)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 6)
        .background(pal.surfaceLow)
    }

    private var composerCapsule: some View {
        HStack(alignment: .bottom, spacing: 8) {
            Menu {
                Button { showFilePicker = true } label: {
                    Label(strings.sendFileAction, systemImage: "doc")
                }
                Button { vm.pushClipboard(convId: convId) } label: {
                    Label(strings.pushClipboardAction, systemImage: "doc.on.clipboard")
                }
            } label: {
                Image(systemName: "plus.circle.fill")
                    .font(.system(size: 28))
                    .foregroundStyle(pal.primary)
                    .frame(height: 34)
            }
            .accessibilityLabel(strings.chatAttachmentsMenu)

            PhotosPicker(selection: $selectedPhoto, matching: .any(of: [.images, .videos])) {
                Image(systemName: "photo")
                    .font(.system(size: 22))
                    .foregroundStyle(pal.onSurfaceVariant)
                    .frame(height: 34)
            }
            .accessibilityLabel(strings.sendPhotoAction)

            ChatRichTextInput(
                text: $draft,
                isFocused: $isComposerFocused,
                placeholder: strings.messagePlaceholder,
                fontSize: BlinkType.body,
                textColor: pal.onSurface,
                placeholderColor: pal.onSurfaceVariant.opacity(0.65),
                tintColor: pal.primary
            )

            Button {
                vm.sendText(convId: convId, text: draft, replyTo: replyTo?.msgId)
                draft = ""
                replyTo = nil
            } label: {
                Image(systemName: "arrow.up.circle.fill")
                    .font(.system(size: 30))
                    .foregroundStyle(
                        draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                            ? pal.onSurfaceVariant.opacity(0.35)
                            : pal.primary
                    )
                    .frame(height: 34)
            }
            .disabled(draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            .accessibilityLabel(strings.sendAction)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 7)
        .blinkLiquidGlass(
            in: RoundedRectangle(cornerRadius: 22, style: .continuous),
            interactive: true
        ) {
            RoundedRectangle(cornerRadius: 22, style: .continuous)
                .fill(pal.glassGradient)
                .shadow(color: pal.glassShadow, radius: 10, y: 3)
                .overlay(
                    RoundedRectangle(cornerRadius: 22, style: .continuous)
                        .strokeBorder(pal.glassBorder, lineWidth: 0.75)
                )
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }
}
