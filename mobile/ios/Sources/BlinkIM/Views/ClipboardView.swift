import SwiftUI

private enum ClipFilter: Int, CaseIterable, Identifiable {
    case all, text, files
    var id: Int { rawValue }
}

public struct ClipboardView: View {
    @EnvironmentObject private var vm: BlinkViewModel
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    @State private var searchText = ""
    @State private var filter: ClipFilter = .all
    @State private var expandedIds: Set<Data> = []
    @State private var forwardingText: String?

    public init() {}

    private var filtered: [FfiClipboardItemRecord] {
        vm.clipboardItems.filter { item in
            let matchFilter: Bool
            switch filter {
            case .all: matchFilter = true
            case .text: matchFilter = item.contentType == .text
            case .files: matchFilter = item.contentType != .text
            }
            let q = searchText.trimmingCharacters(in: .whitespaces)
            let matchQ = q.isEmpty || item.previewText.localizedCaseInsensitiveContains(q)
            return matchFilter && matchQ
        }
    }

    public var body: some View {
        BlinkBackdrop {
            ScrollView {
                VStack(spacing: 12) {
                    BlinkSearchField(strings.clipSearchPlaceholder, text: $searchText)

                    BlinkSegmentedControl(
                        options: [
                            BlinkSegmentedOption(ClipFilter.all, label: strings.clipFilterAll),
                            BlinkSegmentedOption(ClipFilter.text, label: strings.clipFilterText),
                            BlinkSegmentedOption(ClipFilter.files, label: strings.clipFilterFiles)
                        ],
                        selection: $filter
                    )

                    BlinkGlassCard(cornerRadius: 16, padding: 14) {
                        Toggle(isOn: Binding(
                            get: { vm.autoClipboardSync },
                            set: { vm.setAutoClipboardSync($0) }
                        )) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(strings.clipAutoSyncTitle)
                                    .font(.system(size: 14, weight: .semibold))
                                    .foregroundStyle(pal.onSurface)
                                Text(strings.clipAutoSyncDesc)
                                    .font(.system(size: 11.5))
                                    .foregroundStyle(pal.onSurfaceVariant)
                            }
                        }
                        .tint(pal.primary)
                    }

                    if filtered.isEmpty {
                        Text(strings.clipEmpty)
                            .font(.system(size: 13))
                            .foregroundStyle(pal.onSurfaceVariant)
                            .padding(.vertical, 36)
                    } else {
                        ForEach(filtered, id: \.itemId) { item in
                            let (lines, chars) = blinkClipStats(item.previewText)
                            let isLong = item.contentType == .text && (lines > 8 || chars > 260)
                            let isExpanded = expandedIds.contains(item.itemId)
                            let meta = blinkFormatClipMeta(item.previewText, linesUnit: strings.clipMetaLines, charsUnit: strings.clipMetaChars)
                            BlinkGlassCard(cornerRadius: 16, padding: 14) {
                                VStack(alignment: .leading, spacing: 10) {
                                    HStack(spacing: 6) {
                                        Text(item.sourceFingerprint)
                                            .font(.system(size: 11, design: .monospaced))
                                            .foregroundStyle(pal.onSurfaceVariant)
                                            .lineLimit(1)
                                        if item.contentType == .text && !item.previewText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                                            Text(meta)
                                                .font(.system(size: BlinkType.badge).monospacedDigit())
                                                .foregroundStyle(pal.onSurfaceVariant)
                                                .lineLimit(1)
                                                .padding(.horizontal, 6)
                                                .padding(.vertical, 1.5)
                                                .background(Capsule().fill(pal.controlTrack))
                                                .fixedSize()
                                        }
                                        if item.contentType == .text && item.previewText.utf8.count >= 64 * 1024 - 4 {
                                            Text(strings.clipFullBlob)
                                                .font(.system(size: BlinkType.badge, weight: .medium))
                                                .foregroundStyle(pal.success)
                                                .lineLimit(1)
                                                .padding(.horizontal, 6)
                                                .padding(.vertical, 1.5)
                                                .background(Capsule().fill(pal.badgeBg(pal.success)))
                                                .fixedSize()
                                        }
                                        Spacer()
                                    }
                                    VStack(alignment: .leading, spacing: 6) {
                                        Text(item.previewText)
                                            .font(.system(size: BlinkType.ui))
                                            .lineSpacing(3)
                                            .foregroundStyle(pal.onSurface)
                                            .lineLimit(isLong && !isExpanded ? 8 : nil)
                                            .textSelection(.enabled)
                                            .frame(maxWidth: .infinity, alignment: .leading)
                                        if isLong {
                                            Button {
                                                if isExpanded {
                                                    expandedIds.remove(item.itemId)
                                                } else {
                                                    expandedIds.insert(item.itemId)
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
                                    .padding(10)
                                    .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(pal.surfaceLow))
                                    .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(pal.outlineVariant, lineWidth: 0.5))
                                    HStack(spacing: 8) {
                                        Button {
                                            vm.copyClipboardFullText(hash: item.contentType == .text ? item.blake3Hash : nil, fallback: item.previewText)
                                        } label: {
                                            Label(strings.clipCopyLocal, systemImage: "doc.on.doc")
                                        }
                                        .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary, fullWidth: true))

                                        if item.contentType == .text {
                                            Button {
                                                forwardingText = vm.readClipboardFullText(hash: item.blake3Hash, fallback: item.previewText)
                                            } label: {
                                                Label(strings.actionForward, systemImage: "arrowshape.turn.up.right")
                                            }
                                            .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
            }
            .scrollDismissesKeyboard(.interactively)
        }
        .navigationTitle(strings.clipTitle)
        .navigationBarTitleDisplayMode(.inline)
        .toolbarBackground(.hidden, for: .navigationBar)
        .onAppear { vm.hideTabBar = true }
        .onDisappear { vm.hideTabBar = false }
        .sheet(item: Binding(
            get: { forwardingText.map { ForwardTextItem(text: $0) } },
            set: { forwardingText = $0?.text }
        )) { entry in
            BlinkSheetScaffold(
                title: strings.forwardToChatTitle,
                subtitle: String(entry.text.prefix(40))
            ) {
                BlinkGlassCard(cornerRadius: 16, padding: 6) {
                    VStack(spacing: 0) {
                        ForEach(Array(vm.conversations.enumerated()), id: \.element.convId) { idx, c in
                            Button {
                                vm.forwardText(entry.text, to: c.convId)
                                forwardingText = nil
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
                Button(strings.actionCancel) { forwardingText = nil }
                    .buttonStyle(BlinkTonalButtonStyle(fullWidth: true))
            }
            .presentationDetents([.medium, .large])
        }
    }
}

private struct ForwardTextItem: Identifiable {
    let id = UUID()
    let text: String
}
