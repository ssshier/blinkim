import SwiftUI

struct ForwardMsgItem: Identifiable {
    let msg: FfiMessageView
    var id: Data { msg.msgId }
}

struct ChatForwardSheet: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    let msg: FfiMessageView
    let onDismiss: () -> Void

    var body: some View {
        BlinkSheetScaffold(
            title: strings.forwardToChatTitle,
            subtitle: msg.file?.fileName ?? String(msg.plainText.prefix(40))
        ) {
            BlinkGlassCard(cornerRadius: 16, padding: 6) {
                VStack(spacing: 0) {
                    ForEach(Array(vm.conversations.enumerated()), id: \.element.convId) { idx, c in
                        Button {
                            vm.forwardMessage(msg.msgId, to: c.convId)
                            onDismiss()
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
            Button(strings.actionCancel, action: onDismiss)
                .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
        }
    }
}

struct ChatDetailsSheet: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    let convId: Data
    let conversation: FfiConversationSummary?
    let sharedFiles: [(FfiMessageView, FfiBlobRecord)]
    let onPreview: (URL) -> Void
    let onDismiss: () -> Void

    var body: some View {
        BlinkSheetScaffold(
            title: strings.chatSecurityDetailsTitle,
            subtitle: conversation?.title ?? strings.chatTitle
        ) {
            BlinkGlassCard(cornerRadius: 16, padding: 14) {
                VStack(alignment: .leading, spacing: 10) {
                    HStack {
                        BlinkStatusPill(
                            strings.chatE2eeBadge,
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
                            Text(strings.chatPinConversation)
                                .font(.system(size: BlinkType.ui, weight: .medium))
                                .foregroundStyle(pal.onSurface)
                        }
                        .tint(pal.primary)
                    }
                }
            }

            Text(strings.chatSharedFilesHeader(sharedFiles.count))
                .font(.system(size: BlinkType.caption, weight: .semibold))
                .foregroundStyle(pal.onSurfaceVariant)
                .padding(.top, 4)

            if sharedFiles.isEmpty {
                BlinkGlassCard(cornerRadius: 16, padding: 16) {
                    Text(strings.chatSharedFilesEmpty)
                        .font(.system(size: BlinkType.meta))
                        .foregroundStyle(pal.onSurfaceVariant)
                        .frame(maxWidth: .infinity, alignment: .center)
                }
            } else {
                BlinkGlassCard(cornerRadius: 16, padding: 6) {
                    VStack(spacing: 0) {
                        ForEach(Array(sharedFiles.enumerated()), id: \.element.0.msgId) { idx, pair in
                            ChatFileCardView(msg: pair.0, file: pair.1, isMine: false, onPreview: onPreview)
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
            Button(strings.actionClose, action: onDismiss)
                .buttonStyle(BlinkPrimaryButtonStyle(fullWidth: true))
        }
    }
}

struct ChatJumpToBottomPill: View {
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    let unreadCount: Int
    let action: () -> Void

    var body: some View {
        let hasUnread = unreadCount > 0
        Button(action: action) {
            HStack(spacing: 6) {
                Image(systemName: "arrow.down")
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(hasUnread ? pal.primary : pal.onSurface)
                if hasUnread {
                    Text(strings.chatNewMessagesBelow(unreadCount))
                        .font(.system(size: BlinkType.caption, weight: .semibold))
                        .monospacedDigit()
                        .foregroundStyle(pal.primary)
                }
            }
            .padding(.horizontal, hasUnread ? 13 : 11)
            .frame(height: 36)
            .blinkLiquidGlass(
                in: Capsule(style: .continuous),
                tint: hasUnread ? pal.primary.opacity(0.18) : nil,
                interactive: true
            ) {
                Capsule(style: .continuous)
                    .fill(pal.surfaceHigh.opacity(0.95))
                    .shadow(color: pal.glassShadow, radius: 10, y: 4)
                    .overlay(
                        Capsule(style: .continuous)
                            .strokeBorder(
                                hasUnread ? pal.primary.opacity(0.36) : pal.glassBorder,
                                lineWidth: 0.85
                            )
                    )
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel(hasUnread ? strings.chatNewMessagesBelow(unreadCount) : strings.chatJumpToBottom)
    }
}
