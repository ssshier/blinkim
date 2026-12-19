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

    public init(convId: Data) {
        self.convId = convId
    }

    private var conversation: FfiConversationSummary? {
        vm.conversations.first { $0.convId == convId }
    }

    public var body: some View {
        BlinkBackdrop {
            VStack(spacing: 0) {
                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVStack(spacing: 8) {
                            ForEach(vm.activeMessages, id: \.msgId) { msg in
                                messageBubble(msg)
                                    .id(msg.msgId)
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
}
