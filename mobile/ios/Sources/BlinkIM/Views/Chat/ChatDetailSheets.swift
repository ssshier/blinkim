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
    let isZh: Bool
    let onPreview: (URL) -> Void
    let onDismiss: () -> Void

    var body: some View {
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
