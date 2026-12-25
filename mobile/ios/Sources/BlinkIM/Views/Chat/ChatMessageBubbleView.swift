import SwiftUI

struct ChatMessageBubbleView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    let msg: FfiMessageView
    let convId: Data
    let bodyFontSize: CGFloat
    @Binding var expandedClipIds: Set<Data>
    let onReply: (FfiMessageView) -> Void
    let onForward: (FfiMessageView) -> Void
    let onPreview: (URL) -> Void

    var body: some View {
        let isMine = msg.senderId == vm.selfDeviceId
        HStack {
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
                    HStack(alignment: .center, spacing: 8) {
                        Image(systemName: "exclamationmark.shield")
                            .font(.system(size: 14))
                            .foregroundStyle(pal.warning)
                        Text(strings.msgDecryptFailed)
                            .font(.system(size: BlinkType.caption))
                            .foregroundStyle(pal.warning)
                            .fixedSize(horizontal: false, vertical: true)
                        Button { vm.syncKeysNow() } label: {
                            HStack(spacing: 3) {
                                Image(systemName: "arrow.triangle.2.circlepath")
                                    .font(.system(size: 10.5, weight: .semibold))
                                Text(strings.actionSyncKeys)
                                    .font(.system(size: BlinkType.caption, weight: .medium))
                                    .lineLimit(1)
                            }
                            .foregroundStyle(pal.primary)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 4)
                            .background(Capsule().fill(pal.surfaceHigh.opacity(0.9)))
                        }
                        .buttonStyle(.plain)
                        .fixedSize()
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 8)
                    .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(pal.badgeBg(pal.warning)))
                    .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(pal.warning.opacity(0.28), lineWidth: 0.5))
                } else {
                    VStack(alignment: .leading, spacing: 6) {
                        if let file = msg.file {
                            ChatFileCardView(msg: msg, file: file, isMine: isMine, onPreview: onPreview)
                        } else if msg.msgType == .clipboard {
                            ChatClipboardCardView(msg: msg, isMine: isMine, expandedClipIds: $expandedClipIds)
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
                        Button { vm.copyLocal(msg.plainText) } label: {
                            Label(strings.actionCopy, systemImage: "doc.on.doc")
                        }
                        Button { onReply(msg) } label: {
                            Label(strings.replyAction, systemImage: "arrowshape.turn.up.left")
                        }
                        Button { onForward(msg) } label: {
                            Label(strings.actionForward, systemImage: "arrowshape.turn.up.right")
                        }
                        Button { vm.addReaction(msgId: msg.msgId, emoji: "👍", convId: convId) } label: {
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
}
