import SwiftUI

// MARK: - L1 Interactive Controls (Segmented, Buttons, Text & Search Fields)

public struct BlinkSegmentedOption<T: Hashable>: Identifiable {
    public let value: T
    public let label: String
    public let systemImage: String?
    public var id: T { value }

    public init(_ value: T, label: String, systemImage: String? = nil) {
        self.value = value
        self.label = label
        self.systemImage = systemImage
    }
}

/// Unified floating elevated pill segmented control matching Android `BlinkSegmentedControl`.
public struct BlinkSegmentedControl<T: Hashable>: View {
    @Environment(\.blinkPalette) private var pal
    let options: [BlinkSegmentedOption<T>]
    @Binding var selection: T
    var cornerRadius: CGFloat = 14

    public init(options: [BlinkSegmentedOption<T>], selection: Binding<T>, cornerRadius: CGFloat = 14) {
        self.options = options
        self._selection = selection
        self.cornerRadius = cornerRadius
    }

    public var body: some View {
        HStack(spacing: 3) {
            ForEach(options) { opt in
                let active = opt.value == selection
                Button {
                    withAnimation(.easeInOut(duration: 0.18)) {
                        selection = opt.value
                    }
                } label: {
                    HStack(spacing: 4) {
                        if let img = opt.systemImage {
                            Image(systemName: img)
                                .font(.system(size: BlinkType.meta, weight: active ? .semibold : .medium))
                        }
                        Text(opt.label)
                            .font(.system(size: BlinkType.meta, weight: active ? .semibold : .medium))
                            .lineLimit(1)
                            .minimumScaleFactor(0.85)
                    }
                    .foregroundStyle(active ? pal.primary : pal.onSurfaceVariant)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 9)
                    .padding(.horizontal, 6)
                    .background(
                        RoundedRectangle(cornerRadius: max(cornerRadius - 3, 8), style: .continuous)
                            .fill(active ? (pal.isDark ? pal.surfaceHigh : Color.white) : Color.clear)
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: max(cornerRadius - 3, 8), style: .continuous)
                            .strokeBorder(active ? pal.outlineVariant : Color.clear, lineWidth: 0.5)
                    )
                }
                .buttonStyle(.plain)
            }
        }
        .padding(3)
        .blinkLiquidGlass(in: RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)) {
            RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                .fill(pal.controlTrack)
                .overlay(
                    RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                        .strokeBorder(pal.outlineVariant, lineWidth: 0.5)
                )
        }
    }
}

public struct BlinkPrimaryButtonStyle: ButtonStyle {
    @Environment(\.blinkPalette) private var pal
    @Environment(\.isEnabled) private var isEnabled
    var fullWidth: Bool = false

    public init(fullWidth: Bool = false) {
        self.fullWidth = fullWidth
    }

    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: BlinkType.ui, weight: .medium))
            .foregroundStyle(isEnabled ? pal.onPrimary : pal.onSurfaceVariant.opacity(0.5))
            .frame(maxWidth: fullWidth ? .infinity : nil)
            .padding(.horizontal, 14)
            .padding(.vertical, 11)
            .background(
                Capsule()
                    .fill(isEnabled ? pal.primary.opacity(configuration.isPressed ? 0.85 : 1.0) : pal.surfaceContainer)
            )
    }
}

public struct BlinkTonalButtonStyle: ButtonStyle {
    @Environment(\.blinkPalette) private var pal
    @Environment(\.isEnabled) private var isEnabled
    var tint: Color? = nil
    var fullWidth: Bool = false

    public init(tint: Color? = nil, fullWidth: Bool = false) {
        self.tint = tint
        self.fullWidth = fullWidth
    }

    public func makeBody(configuration: Configuration) -> some View {
        let fg = isEnabled ? (tint ?? pal.onSurface) : pal.onSurfaceVariant.opacity(0.45)
        configuration.label
            .font(.system(size: BlinkType.ui, weight: .medium))
            .foregroundStyle(fg)
            .frame(maxWidth: fullWidth ? .infinity : nil)
            .padding(.horizontal, 14)
            .padding(.vertical, 11)
            .background(
                Capsule()
                    .fill(pal.controlTrack.opacity(configuration.isPressed ? 0.7 : 1.0))
            )
            .overlay(
                Capsule()
                    .strokeBorder(pal.outlineVariant, lineWidth: 0.5)
            )
    }
}

public struct BlinkDestructiveButtonStyle: ButtonStyle {
    @Environment(\.blinkPalette) private var pal
    var fullWidth: Bool = false

    public init(fullWidth: Bool = false) {
        self.fullWidth = fullWidth
    }

    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: BlinkType.ui, weight: .medium))
            .foregroundStyle(pal.onError)
            .frame(maxWidth: fullWidth ? .infinity : nil)
            .padding(.horizontal, 14)
            .padding(.vertical, 11)
            .background(
                Capsule()
                    .fill(pal.error.opacity(configuration.isPressed ? 0.85 : 1.0))
            )
    }
}

public struct BlinkTextField: View {
    @Environment(\.blinkPalette) private var pal
    let placeholder: String
    @Binding var text: String
    var systemImage: String? = nil
    var monospaced: Bool = false

    @FocusState private var isFocused: Bool

    public init(_ placeholder: String, text: Binding<String>, systemImage: String? = nil, monospaced: Bool = false) {
        self.placeholder = placeholder
        self._text = text
        self.systemImage = systemImage
        self.monospaced = monospaced
    }

    public var body: some View {
        HStack(spacing: 8) {
            if let systemImage {
                Image(systemName: systemImage)
                    .font(.system(size: BlinkIcon.field, weight: .medium))
                    .foregroundStyle(isFocused ? pal.primary : pal.onSurfaceVariant)
            }
            TextField(
                "",
                text: $text,
                prompt: Text(placeholder).foregroundStyle(pal.onSurfaceVariant.opacity(0.65))
            )
            .font(monospaced ? .system(size: BlinkType.body, design: .monospaced) : .system(size: BlinkType.body))
            .foregroundStyle(pal.onSurface)
            .focused($isFocused)
            #if os(iOS)
            .textInputAutocapitalization(.never)
            #endif
            .autocorrectionDisabled()
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 11)
        .background(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .fill(pal.controlTrack)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .strokeBorder(isFocused ? pal.tintBorder : pal.outlineVariant, lineWidth: isFocused ? 1 : 0.5)
        )
    }
}

public struct BlinkSearchField: View {
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings
    let placeholder: String
    @Binding var text: String

    public init(_ placeholder: String, text: Binding<String>) {
        self.placeholder = placeholder
        self._text = text
    }

    public var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: BlinkIcon.field, weight: .medium))
                .foregroundStyle(pal.onSurfaceVariant)
            TextField(
                "",
                text: $text,
                prompt: Text(placeholder).foregroundStyle(pal.onSurfaceVariant.opacity(0.65))
            )
            .font(.system(size: BlinkType.body))
            .foregroundStyle(pal.onSurface)
            .submitLabel(.search)
            #if os(iOS)
            .textInputAutocapitalization(.never)
            #endif
            .autocorrectionDisabled()
            if !text.isEmpty {
                Button { text = "" } label: {
                    Image(systemName: "xmark.circle.fill")
                        .font(.system(size: BlinkIcon.field))
                        .foregroundStyle(pal.onSurfaceVariant.opacity(0.6))
                }
                .buttonStyle(.plain)
                .accessibilityLabel(strings.actionClearSearch)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .fill(pal.controlTrack)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .strokeBorder(pal.outlineVariant, lineWidth: 0.5)
        )
    }
}
