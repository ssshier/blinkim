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
    let onReact: (FfiMessageView) -> Void
    let onPreview: (URL) -> Void

    var body: some View {
        let isMine = msg.senderId == vm.selfDeviceId
        HStack {
            if isMine { Spacer(minLength: 48) }
            VStack(alignment: isMine ? .trailing : .leading, spacing: 4) {
                if msg.isRecalled {
                    Text(strings.recalledText)
                        .font(.system(size: BlinkType.ui).italic())
                        .foregroundStyle(pal.onSurfaceVariant)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                        .background(RoundedRectangle(cornerRadius: 14).fill(pal.controlTrack))
                } else if msg.plainText == "[Message could not be decrypted]" {
                    HStack(alignment: .center, spacing: 8) {
                        Image(systemName: "exclamationmark.shield")
                            .font(.system(size: BlinkIcon.field))
                            .foregroundStyle(pal.warning)
                        Text(strings.msgDecryptFailed)
                            .font(.system(size: BlinkType.caption))
                            .foregroundStyle(pal.warning)
                            .fixedSize(horizontal: false, vertical: true)
                        Button { vm.syncKeysNow() } label: {
                            HStack(spacing: 3) {
                                Image(systemName: "arrow.triangle.2.circlepath")
                                    .font(.system(size: BlinkIcon.micro, weight: .semibold))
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
                            ChatMarkdownView(
                                text: msg.plainText,
                                fontSize: bodyFontSize,
                                isMine: isMine,
                                onCopyCode: { vm.copyLocal($0) },
                                mentionNames: vm.devices.map(\.nickname),
                                highlightMentions: true
                            )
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
                        Button { onReact(msg) } label: {
                            Label(strings.reactAction, systemImage: "face.smiling")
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
                            let parts = r.split(separator: " ", maxSplits: 1)
                            let emoji = parts.first.map(String.init) ?? r
                            let count = parts.count > 1 ? String(parts[1]) : ""
                            Button {
                                vm.addReaction(msgId: msg.msgId, emoji: emoji, convId: convId)
                            } label: {
                                HStack(spacing: 3) {
                                    FluentEmojiIcon(emoji: emoji, size: 14, fallbackFontSize: 11)
                                    if !count.isEmpty {
                                        Text(count)
                                            .font(.system(size: BlinkType.caption, weight: .medium))
                                            .monospacedDigit()
                                            .foregroundStyle(pal.onSurfaceVariant)
                                    }
                                }
                                .padding(.horizontal, 7)
                                .padding(.vertical, 3)
                                .background(Capsule().fill(pal.controlTrack))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
            if !isMine { Spacer(minLength: 48) }
        }
    }
}
