import SwiftUI

private struct StructuredCardIconTile: View {
    @Environment(\.blinkPalette) private var pal
    let systemName: String
    let isMine: Bool

    var body: some View {
        let bg = (isMine && !pal.isDark) ? Color.white.opacity(0.62) : pal.tintSoft
        Image(systemName: systemName)
            .font(.system(size: 20, weight: .medium))
            .foregroundStyle(pal.primary)
            .frame(width: 36, height: 36)
            .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(bg))
    }
}

private struct StructuredCardActionButton: View {
    let label: String
    let systemName: String
    let color: Color
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 4) {
                Image(systemName: systemName)
                    .font(.system(size: 13.5, weight: .medium))
                Text(label)
                    .font(.system(size: BlinkType.meta, weight: .medium))
                    .lineLimit(1)
            }
            .foregroundStyle(color)
            .padding(.horizontal, 6)
            .padding(.vertical, 3)
            .contentShape(RoundedRectangle(cornerRadius: 7, style: .continuous))
        }
        .buttonStyle(.plain)
        .fixedSize()
    }
}

private struct StructuredCardFooter<ActionContent: View>: View {
    @Environment(\.blinkPalette) private var pal
    let msg: FfiMessageView
    let isMine: Bool
    @ViewBuilder let actionContent: () -> ActionContent

    var body: some View {
        let timeText = blinkFormatHlcTime(msg.hlcTs)
        let dividerColor = (isMine && !pal.isDark) ? pal.primary.opacity(0.12) : pal.outlineVariant
        let timeColor = isMine
            ? pal.primary.opacity(pal.isDark ? 0.82 : 0.78)
            : pal.onSurfaceVariant.opacity(0.68)

        VStack(alignment: .leading, spacing: 6) {
            Rectangle()
                .fill(dividerColor)
                .frame(height: 0.5)
            HStack(alignment: .center, spacing: 8) {
                actionContent()
                Spacer(minLength: 8)
                HStack(spacing: 3) {
                    if !timeText.isEmpty {
                        Text(timeText)
                            .font(.system(size: 10.5).monospacedDigit())
                            .foregroundStyle(timeColor)
                            .lineLimit(1)
                    }
                    if isMine {
                        deliveryIcon(color: timeColor)
                    }
                }
                .fixedSize()
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder
    private func deliveryIcon(color: Color) -> some View {
        switch msg.state {
        case .sending:
            Image(systemName: "clock")
                .font(.system(size: BlinkIcon.micro, weight: .medium))
                .foregroundStyle(color)
        case .sent:
            Image(systemName: "checkmark")
                .font(.system(size: BlinkIcon.micro, weight: .semibold))
                .foregroundStyle(color)
        case .delivered, .read:
            Image(systemName: "checkmark.circle.fill")
                .font(.system(size: BlinkIcon.micro, weight: .medium))
                .foregroundStyle(color)
        case .failed:
            Image(systemName: "exclamationmark.circle.fill")
                .font(.system(size: BlinkIcon.micro, weight: .medium))
                .foregroundStyle(pal.error)
        }
    }
}

struct ChatFileCardView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    let msg: FfiMessageView
    let file: FfiBlobRecord
    let isMine: Bool
    let onPreview: (URL) -> Void

    var body: some View {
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

        VStack(alignment: .leading, spacing: 8) {
            // Unified card header: 36pt icon tile + 2-line clean typography (no pill clutter)
            HStack(alignment: .center, spacing: 10) {
                StructuredCardIconTile(systemName: iconName, isMine: isMine)

                VStack(alignment: .leading, spacing: 2) {
                    Text(file.fileName)
                        .font(.system(size: BlinkType.ui, weight: .semibold))
                        .foregroundStyle(pal.onSurface)
                        .lineLimit(2)
                        .truncationMode(.tail)
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)

                    HStack(spacing: 4) {
                        if isPreparing {
                            Text("\(extBadge) ·")
                                .font(.system(size: BlinkType.caption))
                                .foregroundStyle(pal.onSurfaceVariant)
                                .fixedSize()
                            Text(strings.filePreparing)
                                .font(.system(size: BlinkType.caption, weight: .medium))
                                .foregroundStyle(pal.primary)
                                .lineLimit(1)
                        } else if isDownloading {
                            let detail: String = {
                                if let bps = speedBps, bps > 0 {
                                    return "\(pct)% · ↓ \(formatBlinkBytes(UInt64(bps)))/s"
                                }
                                return "\(pct)%"
                            }()
                            Text("\(extBadge) ·")
                                .font(.system(size: BlinkType.caption))
                                .foregroundStyle(pal.onSurfaceVariant)
                                .fixedSize()
                            Text(detail)
                                .font(.system(size: BlinkType.caption, weight: .medium).monospacedDigit())
                                .foregroundStyle(pal.primary)
                                .lineLimit(1)
                        } else if isPaused {
                            Text("\(extBadge) ·")
                                .font(.system(size: BlinkType.caption))
                                .foregroundStyle(pal.onSurfaceVariant)
                                .fixedSize()
                            Text(strings.filePaused)
                                .font(.system(size: BlinkType.caption, weight: .medium))
                                .foregroundStyle(pal.warning)
                                .lineLimit(1)
                        } else if isSaved {
                            Text("\(extBadge) · \(formatBlinkBytes(file.sizeBytes)) ·")
                                .font(.system(size: BlinkType.caption).monospacedDigit())
                                .foregroundStyle(pal.onSurfaceVariant)
                                .lineLimit(1)
                            Image(systemName: "checkmark")
                                .font(.system(size: 11.5, weight: .bold))
                                .foregroundStyle(pal.success)
                            Text(strings.fileReadyShort)
                                .font(.system(size: BlinkType.caption, weight: .medium))
                                .foregroundStyle(pal.success)
                                .lineLimit(1)
                                .fixedSize()
                        } else {
                            Text("\(extBadge) · \(formatBlinkBytes(file.sizeBytes))")
                                .font(.system(size: BlinkType.caption).monospacedDigit())
                                .foregroundStyle(pal.onSurfaceVariant)
                                .lineLimit(1)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            // Optional body: full-width transfer progress bar + byte/ETA stats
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
                            .lineLimit(1)
                        Spacer()
                        if isPreparing {
                            Text(strings.filePreparing)
                                .font(.system(size: BlinkType.caption))
                                .foregroundStyle(pal.onSurfaceVariant)
                                .lineLimit(1)
                        } else if isDownloading, let eta = etaLabel {
                            Text("\(strings.fileEtaPrefix) \(eta)")
                                .font(.system(size: BlinkType.caption).monospacedDigit())
                                .foregroundStyle(pal.onSurfaceVariant)
                                .lineLimit(1)
                        } else if isPaused {
                            Text("\(pct)%")
                                .font(.system(size: BlinkType.caption, weight: .medium).monospacedDigit())
                                .foregroundStyle(pal.warning)
                                .lineLimit(1)
                        }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }

            // Unified footer: left action button + right timestamp & delivery indicator
            StructuredCardFooter(msg: msg, isMine: isMine) {
                if isDownloading || isPreparing {
                    StructuredCardActionButton(
                        label: strings.actionCancel,
                        systemName: "xmark",
                        color: pal.error
                    ) { vm.cancelDownload(file.blake3Hash) }
                } else if isPaused {
                    StructuredCardActionButton(
                        label: strings.actionResumeDownload,
                        systemName: "arrow.down",
                        color: pal.primary
                    ) { vm.requestMessageDownload(msg.msgId) }
                } else if isSaved, let lp = file.localPath {
                    StructuredCardActionButton(
                        label: strings.actionOpenFile,
                        systemName: "folder",
                        color: pal.primary
                    ) { onPreview(URL(fileURLWithPath: lp)) }
                } else {
                    StructuredCardActionButton(
                        label: strings.downloadAction,
                        systemName: "arrow.down",
                        color: pal.primary
                    ) { vm.requestMessageDownload(msg.msgId) }
                }
            }
        }
        .frame(minWidth: 244, maxWidth: 276, alignment: .leading)
    }
}

struct ChatClipboardCardView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    let msg: FfiMessageView
    let isMine: Bool
    @Binding var expandedClipIds: Set<Data>

    var body: some View {
        let raw = msg.plainText
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        let (lines, chars) = blinkClipStats(raw)
        let isLong = !trimmed.isEmpty && (lines > 8 || chars > 260)
        let isExpanded = expandedClipIds.contains(msg.msgId)
        let meta = blinkFormatClipMeta(raw, linesUnit: strings.clipMetaLines, charsUnit: strings.clipMetaChars)
        let insetBg = pal.isDark ? pal.background.opacity(0.55) : (isMine ? Color.white.opacity(0.65) : pal.surfaceLow)

        VStack(alignment: .leading, spacing: 8) {
            // Unified card header: 36pt icon tile + 2-line clean typography (matches file card)
            HStack(alignment: .center, spacing: 10) {
                StructuredCardIconTile(systemName: "doc.on.clipboard", isMine: isMine)

                VStack(alignment: .leading, spacing: 2) {
                    Text(strings.clipSnapshot)
                        .font(.system(size: BlinkType.ui, weight: .semibold))
                        .foregroundStyle(pal.onSurface)
                        .lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    if !trimmed.isEmpty {
                        Text(meta)
                            .font(.system(size: BlinkType.caption).monospacedDigit())
                            .foregroundStyle(pal.onSurfaceVariant)
                            .lineLimit(1)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            // Preview body: balanced padding & comfortable line spacing
            VStack(alignment: .leading, spacing: 6) {
                if trimmed.isEmpty {
                    Text("—")
                        .font(.system(size: BlinkType.ui))
                        .lineSpacing(3.5)
                        .foregroundStyle(pal.onSurfaceVariant)
                        .frame(maxWidth: .infinity, alignment: .leading)
                } else {
                    let previewText = (isLong && !isExpanded)
                        ? blinkClipMarkdownPreview(trimmed, maxLines: 8, maxChars: 260)
                        : trimmed
                    let previewBlocks = blinkCachedParseMarkdown(previewText)
                    if blinkIsPlainMarkdown(previewBlocks) {
                        Text(trimmed)
                            .font(.system(size: BlinkType.ui))
                            .lineSpacing(3.5)
                            .foregroundStyle(pal.onSurface)
                            .lineLimit(isLong && !isExpanded ? 8 : nil)
                            .textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    } else {
                        ChatMarkdownView(
                            text: previewText,
                            fontSize: BlinkType.ui,
                            isMine: isMine,
                            onCopyCode: { vm.copyLocal($0) },
                            preparsedBlocks: previewBlocks
                        )
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }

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
                                .font(.system(size: BlinkIcon.micro, weight: .medium))
                            Text(isExpanded ? strings.clipCollapse : strings.clipExpand)
                                .font(.system(size: BlinkType.caption, weight: .medium))
                        }
                        .foregroundStyle(pal.primary)
                        .padding(.top, 2)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 8)
            .background(RoundedRectangle(cornerRadius: 9, style: .continuous).fill(insetBg))
            .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(pal.outlineVariant, lineWidth: 0.5))

            // Unified footer: left Copy action + right timestamp & delivery indicator
            StructuredCardFooter(msg: msg, isMine: isMine) {
                if !trimmed.isEmpty {
                    StructuredCardActionButton(
                        label: strings.actionCopy,
                        systemName: "doc.on.doc",
                        color: pal.primary
                    ) { vm.copyLocal(raw) }
                }
            }
        }
        .frame(minWidth: 244, maxWidth: 276, alignment: .leading)
    }
}
