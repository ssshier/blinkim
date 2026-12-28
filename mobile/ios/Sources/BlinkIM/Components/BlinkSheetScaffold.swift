import SwiftUI

/// Unified themed bottom sheet scaffold matching BlinkIM Mist Glass & Android `ModalBottomSheet` / `GlassDialog`.
public struct BlinkSheetScaffold<Content: View, Footer: View>: View {
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings
    @Environment(\.dismiss) private var dismiss

    let title: String
    var subtitle: String? = nil
    let content: Content
    let footer: Footer

    public init(
        title: String,
        subtitle: String? = nil,
        @ViewBuilder content: () -> Content,
        @ViewBuilder footer: () -> Footer
    ) {
        self.title = title
        self.subtitle = subtitle
        self.content = content()
        self.footer = footer()
    }

    public var body: some View {
        VStack(spacing: 0) {
            // Unified pill drag handle
            Capsule()
                .fill(pal.outline)
                .frame(width: 36, height: 4)
                .padding(.top, 10)
                .padding(.bottom, 12)

            // Sheet header
            HStack(alignment: subtitle == nil ? .center : .top, spacing: 12) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(title)
                        .font(.system(size: BlinkType.sheetTitle, weight: .bold))
                        .foregroundStyle(pal.onSurface)
                    if let subtitle {
                        Text(subtitle)
                            .font(.system(size: BlinkType.meta))
                            .foregroundStyle(pal.onSurfaceVariant)
                    }
                }
                Spacer()
                Button { dismiss() } label: {
                    Image(systemName: "xmark")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(pal.onSurfaceVariant)
                        .frame(width: 34, height: 34)
                        .background(Circle().fill(pal.controlTrack))
                }
                .buttonStyle(.plain)
                .accessibilityLabel(strings.actionClose)
            }
            .padding(.horizontal, 20)
            .padding(.bottom, 14)

            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    content
                }
                .padding(.horizontal, 20)
                .padding(.bottom, 14)
            }
            .scrollDismissesKeyboard(.interactively)

            if !(Footer.self == EmptyView.self) {
                HStack(spacing: 10) {
                    footer
                }
                .padding(.horizontal, 20)
                .padding(.top, 10)
                .padding(.bottom, 18)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(pal.backdropGradient.ignoresSafeArea())
        #if os(iOS)
        .presentationDragIndicator(.hidden)
        .presentationCornerRadius(24)
        #endif
    }
}

public extension BlinkSheetScaffold where Footer == EmptyView {
    init(title: String, subtitle: String? = nil, @ViewBuilder content: () -> Content) {
        self.init(title: title, subtitle: subtitle, content: content, footer: { EmptyView() })
    }
}
