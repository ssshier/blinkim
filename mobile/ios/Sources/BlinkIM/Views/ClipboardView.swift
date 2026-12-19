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

    public init() {}

    private var filtered: [FfiClipboardItemRecord] {
        vm.clipboardItems.filter { item in
            let matchFilter: Bool
            switch filter {
            case .all: matchFilter = true
            case .text: matchFilter = item.contentType == 0
            case .files: matchFilter = item.contentType != 0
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
                            BlinkGlassCard(cornerRadius: 16, padding: 14) {
                                VStack(alignment: .leading, spacing: 10) {
                                    HStack {
                                        Text(item.sourceFingerprint)
                                            .font(.system(size: 11, design: .monospaced))
                                            .foregroundStyle(pal.onSurfaceVariant)
                                        Spacer()
                                    }
                                    Text(item.previewText)
                                        .font(.system(size: BlinkType.ui))
                                        .lineSpacing(3)
                                        .foregroundStyle(pal.onSurface)
                                        .lineLimit(5)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                        .padding(10)
                                        .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(pal.surfaceLow))
                                    Button {
                                        vm.copyLocal(item.previewText)
                                    } label: {
                                        Label(strings.clipCopyLocal, systemImage: "doc.on.doc")
                                    }
                                    .buttonStyle(BlinkTonalButtonStyle(tint: pal.primary, fullWidth: true))
                                }
                            }
                        }
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
            }
        }
        .navigationTitle(strings.clipTitle)
        .navigationBarTitleDisplayMode(.inline)
        .toolbarBackground(.hidden, for: .navigationBar)
        .onAppear { vm.hideTabBar = true }
        .onDisappear { vm.hideTabBar = false }
    }
}
