import SwiftUI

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
        let pillBg = pal.isDark ? pal.controlTrack : (isMine ? Color.white.opacity(0.78) : pal.controlTrack)

        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .center, spacing: 10) {
                Image(systemName: iconName)
                    .font(.system(size: 18, weight: .medium))
                    .foregroundStyle(pal.primary)
                    .frame(width: 40, height: 40)
                    .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(pal.tintSoft))

                Text(file.fileName)
                    .font(.system(size: BlinkType.ui, weight: .medium))
                    .foregroundStyle(pal.onSurface)
                    .lineLimit(2)
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }

            HStack(alignment: .center, spacing: 8) {
                HStack(spacing: 5) {
                    Text(extBadge)
                        .font(.system(size: BlinkType.badge, weight: .semibold))
                        .foregroundStyle(pal.onSurfaceVariant)
                        .padding(.horizontal, 5)
                        .padding(.vertical, 1)
                        .background(RoundedRectangle(cornerRadius: 5, style: .continuous).fill(pal.controlTrack))
                        .fixedSize()

                    if isPreparing {
                        Text(strings.filePreparing)
                            .font(.system(size: BlinkType.caption, weight: .medium))
                            .foregroundStyle(pal.primary)
                            .lineLimit(1)
                    } else if isDownloading {
                        Text("\(pct)%")
                            .font(.system(size: BlinkType.caption, weight: .semibold).monospacedDigit())
                            .foregroundStyle(pal.primary)
                            .fixedSize()
                        if let bps = speedBps, bps > 0 {
                            Text("↓ \(formatBlinkBytes(UInt64(bps)))/s")
                                .font(.system(size: BlinkType.caption).monospacedDigit())
                                .foregroundStyle(pal.primary)
                                .lineLimit(1)
                        }
                    } else if isPaused {
                        Text(strings.filePaused)
                            .font(.system(size: BlinkType.badge, weight: .medium))
                            .foregroundStyle(pal.warning)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 1)
                            .background(Capsule().fill(pal.badgeBg(pal.warning)))
                            .fixedSize()
                    } else if isSaved {
                        Text(formatBlinkBytes(file.sizeBytes))
                            .font(.system(size: BlinkType.caption).monospacedDigit())
                            .foregroundStyle(pal.onSurfaceVariant)
                            .fixedSize()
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
                        .fixedSize()
                    } else {
                        Text(formatBlinkBytes(file.sizeBytes))
                            .font(.system(size: BlinkType.caption).monospacedDigit())
                            .foregroundStyle(pal.onSurfaceVariant)
                            .fixedSize()
                    }
                }

                Spacer(minLength: 4)

                actionButton(
                    isPreparing: isPreparing,
                    isDownloading: isDownloading,
                    isPaused: isPaused,
                    isSaved: isSaved,
                    pillBg: pillBg
                )
                .fixedSize()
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

    @ViewBuilder
    private func actionButton(
        isPreparing: Bool,
        isDownloading: Bool,
        isPaused: Bool,
        isSaved: Bool,
        pillBg: Color
    ) -> some View {
        if isDownloading || isPreparing {
            Button { vm.cancelDownload(file.blake3Hash) } label: {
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
            Button { vm.requestMessageDownload(msg.msgId) } label: {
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
            Button { onPreview(URL(fileURLWithPath: lp)) } label: {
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
            Button { vm.requestMessageDownload(msg.msgId) } label: {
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
        let insetBg = pal.isDark ? pal.background.opacity(0.55) : (isMine ? Color.white.opacity(0.72) : pal.surfaceLow)
        let pillBg = pal.isDark ? pal.controlTrack : (isMine ? Color.white.opacity(0.78) : pal.controlTrack)

        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 7) {
                Image(systemName: "doc.on.clipboard")
                    .font(.system(size: 12.5, weight: .medium))
                    .foregroundStyle(pal.primary)
                    .frame(width: 24, height: 24)
                    .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(pal.tintSoft))
                Text(strings.clipSnapshot)
                    .font(.system(size: BlinkType.meta, weight: .semibold))
                    .foregroundStyle(pal.onSurface)
                    .lineLimit(1)
                    .minimumScaleFactor(0.85)
                if !trimmed.isEmpty {
                    Text(meta)
                        .font(.system(size: BlinkType.badge).monospacedDigit())
                        .foregroundStyle(pal.onSurfaceVariant)
                        .lineLimit(1)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 1.5)
                        .background(Capsule().fill(pal.controlTrack))
                        .fixedSize()
                }
                Spacer(minLength: 4)
                if !trimmed.isEmpty {
                    Button { vm.copyLocal(raw) } label: {
                        HStack(spacing: 3) {
                            Image(systemName: "doc.on.doc")
                                .font(.system(size: 10.5, weight: .medium))
                            Text(strings.actionCopy)
                                .font(.system(size: BlinkType.caption, weight: .medium))
                                .lineLimit(1)
                        }
                        .foregroundStyle(pal.primary)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 4)
                        .background(Capsule().fill(pillBg))
                        .overlay(Capsule().strokeBorder(pal.outlineVariant, lineWidth: 0.5))
                    }
                    .buttonStyle(.plain)
                    .fixedSize()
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
}
