import SwiftUI

public enum BlinkThemeMode: String, CaseIterable, Identifiable {
    case light
    case dark
    case system

    public var id: String { rawValue }
}

public enum BlinkAccent: String, CaseIterable, Identifiable {
    case mist
    case daiqing
    case dusk
    case turquoise
    case amber
    case graphite

    public var id: String { rawValue }

    public var swatchLight: Color {
        switch self {
        case .mist: return Color(hex: 0x4B67B4)
        case .daiqing: return Color(hex: 0x236185)
        case .dusk: return Color(hex: 0x726291)
        case .turquoise: return Color(hex: 0x34766F)
        case .amber: return Color(hex: 0x8D6636)
        case .graphite: return Color(hex: 0x2C2E32)
        }
    }

    public var swatchDark: Color {
        switch self {
        case .mist: return Color(hex: 0x97B1F0)
        case .daiqing: return Color(hex: 0x8CB9D7)
        case .dusk: return Color(hex: 0xB8ABD2)
        case .turquoise: return Color(hex: 0x8DBEB7)
        case .amber: return Color(hex: 0xCCAC87)
        case .graphite: return Color(hex: 0xE5E8ED)
        }
    }
}

/// 60-30-10 Mist Glass design palette mirroring Android `BlinkTheme.kt` and desktop `theme.rs`.
public struct BlinkPalette: Equatable {
    public let isDark: Bool
    public let accent: BlinkAccent
    public let background: Color
    public let bgTop: Color
    public let bgBottom: Color
    public let glassTop: Color
    public let glassBottom: Color
    public let glassBorder: Color
    public let glassShadow: Color
    public let surface: Color
    public let surfaceLow: Color
    public let surfaceContainer: Color
    public let surfaceHigh: Color
    public let primary: Color
    public let onPrimary: Color
    public let primaryContainer: Color
    public let onPrimaryContainer: Color
    public let userBubbleTop: Color
    public let userBubbleBottom: Color
    public let onSurface: Color
    public let onSurfaceVariant: Color
    public let outline: Color
    public let outlineVariant: Color
    public let success: Color
    public let warning: Color
    public let error: Color
    public let onError: Color

    /// Unified soft tint fill for selected cards, icon badges, and subtle highlights.
    public var tintSoft: Color {
        primary.opacity(isDark ? 0.18 : 0.10)
    }

    /// Unified soft hairline border for selected cards and focused controls.
    public var tintBorder: Color {
        primary.opacity(isDark ? 0.44 : 0.34)
    }

    /// Unified neutral track fill for segmented controls, tonal pills, and secondary buttons.
    public var controlTrack: Color {
        isDark
            ? surfaceContainer.opacity(0.72)
            : Color(hex: 0x1E232E).opacity(0.055)
    }

    /// Unified soft background tint for semantic status badges and icon circles.
    public func badgeBg(_ color: Color) -> Color {
        color.opacity(isDark ? 0.18 : 0.11)
    }

    public var backdropGradient: LinearGradient {
        LinearGradient(
            colors: [bgTop, bgBottom],
            startPoint: .topLeading,
            endPoint: .bottomTrailing
        )
    }

    public var glassGradient: LinearGradient {
        LinearGradient(
            colors: [
                glassTop.opacity(isDark ? 0.88 : 0.98),
                glassBottom.opacity(isDark ? 0.84 : 0.95)
            ],
            startPoint: .top,
            endPoint: .bottom
        )
    }

    public var userBubbleGradient: LinearGradient {
        LinearGradient(
            colors: [userBubbleTop, userBubbleBottom],
            startPoint: .topLeading,
            endPoint: .bottomTrailing
        )
    }

    public var floatingNavGradient: LinearGradient {
        LinearGradient(
            colors: [
                glassTop.opacity(isDark ? 0.94 : 0.97),
                glassBottom.opacity(isDark ? 0.90 : 0.94)
            ],
            startPoint: .top,
            endPoint: .bottom
        )
    }

    public static func make(dark: Bool, accent: BlinkAccent) -> BlinkPalette {
        struct Spec {
            let seedL: UInt32; let containerL: UInt32; let onContainerL: UInt32; let bubbleL: UInt32
            let seedD: UInt32; let onSeedD: UInt32; let containerD: UInt32; let onContainerD: UInt32; let bubbleD: UInt32
            let bgTopL: UInt32; let bgBotL: UInt32; let bgTopD: UInt32; let bgBotD: UInt32
        }

        let s: Spec
        switch accent {
        case .mist:
            s = Spec(seedL: 0x4B67B4, containerL: 0xDEE8FF, onContainerL: 0x213262, bubbleL: 0xD9E4FD,
                     seedD: 0x97B1F0, onSeedD: 0x121C34, containerD: 0x2E3C5F, onContainerD: 0xD8E1F6, bubbleD: 0x293144,
                     bgTopL: 0xE7EFFD, bgBotL: 0xEFF2FC, bgTopD: 0x1D2332, bgBotD: 0x181A22)
        case .daiqing:
            s = Spec(seedL: 0x236185, containerL: 0xDBEAF5, onContainerL: 0x123950, bubbleL: 0xD6E7F3,
                     seedD: 0x8CB9D7, onSeedD: 0x0D1F2B, containerD: 0x274152, onContainerD: 0xD5E3ED, bubbleD: 0x26333C,
                     bgTopL: 0xE5F1F8, bgBotL: 0xEDF4F9, bgTopD: 0x1A242E, bgBotD: 0x171B21)
        case .dusk:
            s = Spec(seedL: 0x726291, containerL: 0xEAE5F4, onContainerL: 0x392F4C, bubbleL: 0xE6E1F1,
                     seedD: 0xB8ABD2, onSeedD: 0x1F1A29, containerD: 0x40394F, onContainerD: 0xE2DEEC, bubbleD: 0x332F3B,
                     bgTopL: 0xEFEBF8, bgBotL: 0xF4F0F7, bgTopD: 0x221F2D, bgBotD: 0x1A1820)
        case .turquoise:
            s = Spec(seedL: 0x34766F, containerL: 0xDBECE9, onContainerL: 0x123D39, bubbleL: 0xD6E8E6,
                     seedD: 0x8DBEB7, onSeedD: 0x0D211F, containerD: 0x274340, onContainerD: 0xD6E5E2, bubbleD: 0x263533,
                     bgTopL: 0xE5F2F0, bgBotL: 0xEDF5F4, bgTopD: 0x192524, bgBotD: 0x171C1C)
        case .amber:
            s = Spec(seedL: 0x8D6636, containerL: 0xF2E6D9, onContainerL: 0x483011, bubbleL: 0xEEE2D3,
                     seedD: 0xCCAC87, onSeedD: 0x271A0C, containerD: 0x4C3A25, onContainerD: 0xEADFD3, bubbleD: 0x392F24,
                     bgTopL: 0xF4ECE3, bgBotL: 0xF8F3EE, bgTopD: 0x26211B, bgBotD: 0x1C1916)
        case .graphite:
            s = Spec(seedL: 0x2C2E32, containerL: 0xE3E6EC, onContainerL: 0x2C2E32, bubbleL: 0xE0E3E8,
                     seedD: 0xE5E8ED, onSeedD: 0x191B1E, containerD: 0x3B3D41, onContainerD: 0xDEE1E7, bubbleD: 0x2E3034,
                     bgTopL: 0xEAEDF2, bgBotL: 0xF2F3F6, bgTopD: 0x1E2024, bgBotD: 0x18191C)
        }

        if !dark {
            return BlinkPalette(
                isDark: false,
                accent: accent,
                background: Color(hex: 0xEAEFF8),
                bgTop: Color(hex: s.bgTopL),
                bgBottom: Color(hex: s.bgBotL),
                glassTop: .white,
                glassBottom: Color(hex: 0xFCFDFF),
                glassBorder: Color(hex: 0x1E232E).opacity(0.06),
                glassShadow: Color(hex: 0x0B152D).opacity(0.085),
                surface: .white,
                surfaceLow: Color(hex: 0xF3F6FB),
                surfaceContainer: Color(hex: 0xEAF0F7),
                surfaceHigh: .white,
                primary: Color(hex: s.seedL),
                onPrimary: .white,
                primaryContainer: Color(hex: s.containerL),
                onPrimaryContainer: Color(hex: s.onContainerL),
                userBubbleTop: Color(hex: s.containerL),
                userBubbleBottom: Color(hex: s.bubbleL),
                onSurface: Color(hex: 0x1E232E),
                onSurfaceVariant: Color(hex: 0x4F5562),
                outline: Color(hex: 0x1E232E).opacity(0.10),
                outlineVariant: Color(hex: 0x1E232E).opacity(0.07),
                success: Color(hex: 0x1F7A4C),
                warning: Color(hex: 0x995300),
                error: Color(hex: 0xA54743),
                onError: .white
            )
        } else {
            return BlinkPalette(
                isDark: true,
                accent: accent,
                background: Color(hex: 0x1C1F28),
                bgTop: Color(hex: s.bgTopD),
                bgBottom: Color(hex: s.bgBotD),
                glassTop: Color(hex: 0x262B36),
                glassBottom: Color(hex: 0x1F232D),
                glassBorder: Color(hex: 0x383F4F),
                glassShadow: Color(hex: 0x03060D).opacity(0.32),
                surface: Color(hex: 0x232732),
                surfaceLow: Color(hex: 0x292E3B),
                surfaceContainer: Color(hex: 0x2E3442),
                surfaceHigh: Color(hex: 0x343B4B),
                primary: Color(hex: s.seedD),
                onPrimary: Color(hex: s.onSeedD),
                primaryContainer: Color(hex: s.containerD),
                onPrimaryContainer: Color(hex: s.onContainerD),
                userBubbleTop: Color(hex: s.containerD),
                userBubbleBottom: Color(hex: s.bubbleD),
                onSurface: Color(hex: 0xE6E9F0),
                onSurfaceVariant: Color(hex: 0xB6BBC5),
                outline: Color.white.opacity(0.12),
                outlineVariant: Color.white.opacity(0.07),
                success: Color(hex: 0x6BCB95),
                warning: Color(hex: 0xFFBF69),
                error: Color(hex: 0xE69089),
                onError: Color(hex: 0x3E1211)
            )
        }
    }
}

public extension Color {
    init(hex: UInt32, alpha: Double = 1.0) {
        let r = Double((hex >> 16) & 0xFF) / 255.0
        let g = Double((hex >> 8) & 0xFF) / 255.0
        let b = Double(hex & 0xFF) / 255.0
        self.init(.sRGB, red: r, green: g, blue: b, opacity: alpha)
    }
}

private struct BlinkPaletteKey: EnvironmentKey {
    static let defaultValue = BlinkPalette.make(dark: false, accent: .daiqing)
}

public extension EnvironmentValues {
    var blinkPalette: BlinkPalette {
        get { self[BlinkPaletteKey.self] }
        set { self[BlinkPaletteKey.self] = newValue }
    }
}

// MARK: - Unified Typography Scale (mirrors Desktop `typo` & Android `BlinkTypography`)

public enum BlinkType {
    public static let title: CGFloat = 18
    public static let sheetTitle: CGFloat = 17
    public static let heading: CGFloat = 15
    public static let body: CGFloat = 14
    public static let ui: CGFloat = 13
    public static let meta: CGFloat = 12
    public static let caption: CGFloat = 11
    public static let badge: CGFloat = 10.5
}

// MARK: - Shared Glass & 60-30-10 UI Components

public struct BlinkBackdrop<Content: View>: View {
    @Environment(\.blinkPalette) private var pal
    let content: Content

    public init(@ViewBuilder content: () -> Content) {
        self.content = content()
    }

    public var body: some View {
        ZStack {
            pal.backdropGradient
                .ignoresSafeArea()
            content
        }
    }
}

public struct BlinkGlassCard<Content: View>: View {
    @Environment(\.blinkPalette) private var pal
    var cornerRadius: CGFloat = 18
    var padding: CGFloat = 16
    let content: Content

    public init(cornerRadius: CGFloat = 18, padding: CGFloat = 16, @ViewBuilder content: () -> Content) {
        self.cornerRadius = cornerRadius
        self.padding = padding
        self.content = content()
    }

    public var body: some View {
        content
            .padding(padding)
            .background(
                RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                    .fill(pal.glassGradient)
                    .shadow(color: pal.glassShadow, radius: pal.isDark ? 10 : 8, x: 0, y: 3)
            )
            .overlay(
                RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                    .strokeBorder(pal.glassBorder, lineWidth: 0.5)
            )
    }
}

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
                                .font(.system(size: 12, weight: active ? .semibold : .medium))
                        }
                        Text(opt.label)
                            .font(.system(size: 12, weight: active ? .semibold : .medium))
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
        .background(
            RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                .fill(pal.controlTrack)
        )
        .overlay(
            RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                .strokeBorder(pal.outlineVariant, lineWidth: 0.5)
        )
    }
}

public struct BlinkStatusPill: View {
    let text: String
    let foreground: Color
    let background: Color
    var systemImage: String? = nil

    public init(_ text: String, foreground: Color, background: Color, systemImage: String? = nil) {
        self.text = text
        self.foreground = foreground
        self.background = background
        self.systemImage = systemImage
    }

    public var body: some View {
        HStack(spacing: 4) {
            if let img = systemImage {
                Image(systemName: img)
                    .font(.system(size: 10, weight: .semibold))
            }
            Text(text)
                .font(.system(size: BlinkType.caption, weight: .medium))
                .lineLimit(1)
        }
        .foregroundStyle(foreground)
        .padding(.horizontal, 9)
        .padding(.vertical, 4)
        .background(Capsule().fill(background))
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
                    .font(.system(size: 14, weight: .medium))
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

public struct BlinkCheckCircle: View {
    @Environment(\.blinkPalette) private var pal
    let checked: Bool

    public init(checked: Bool) {
        self.checked = checked
    }

    public var body: some View {
        ZStack {
            Circle()
                .fill(checked ? pal.primary : Color.clear)
                .frame(width: 22, height: 22)
            if checked {
                Image(systemName: "checkmark")
                    .font(.system(size: 11, weight: .bold))
                    .foregroundStyle(pal.onPrimary)
            } else {
                Circle()
                    .strokeBorder(pal.outline, lineWidth: 1.5)
                    .frame(width: 22, height: 22)
            }
        }
    }
}

/// Unified themed bottom sheet scaffold matching BlinkIM Mist Glass & Android `ModalBottomSheet` / `GlassDialog`.
public struct BlinkSheetScaffold<Content: View, Footer: View>: View {
    @Environment(\.blinkPalette) private var pal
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
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(pal.onSurfaceVariant)
                        .frame(width: 30, height: 30)
                        .background(Circle().fill(pal.controlTrack))
                }
                .buttonStyle(.plain)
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

public struct BlinkCircleIconButton: View {
    @Environment(\.blinkPalette) private var pal
    let systemImage: String
    var size: CGFloat = 36
    var tint: Color? = nil
    let action: () -> Void

    public init(systemImage: String, size: CGFloat = 36, tint: Color? = nil, action: @escaping () -> Void) {
        self.systemImage = systemImage
        self.size = size
        self.tint = tint
        self.action = action
    }

    public var body: some View {
        Button(action: action) {
            Image(systemName: systemImage)
                .font(.system(size: size * 0.42, weight: .semibold))
                .foregroundStyle(tint ?? pal.onSurface)
                .frame(width: size, height: size)
                .background(
                    Circle()
                        .fill(pal.glassGradient)
                        .shadow(color: pal.glassShadow, radius: 4, y: 1)
                )
                .overlay(Circle().strokeBorder(pal.outlineVariant, lineWidth: 0.5))
        }
        .buttonStyle(.plain)
    }
}

public struct BlinkSearchField: View {
    @Environment(\.blinkPalette) private var pal
    let placeholder: String
    @Binding var text: String

    public init(_ placeholder: String, text: Binding<String>) {
        self.placeholder = placeholder
        self._text = text
    }

    public var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 14, weight: .medium))
                .foregroundStyle(pal.onSurfaceVariant)
            TextField(
                "",
                text: $text,
                prompt: Text(placeholder).foregroundStyle(pal.onSurfaceVariant.opacity(0.65))
            )
                .font(.system(size: BlinkType.body))
                .foregroundStyle(pal.onSurface)
                #if os(iOS)
                .textInputAutocapitalization(.never)
                #endif
                .autocorrectionDisabled()
            if !text.isEmpty {
                Button { text = "" } label: {
                    Image(systemName: "xmark.circle.fill")
                        .font(.system(size: 14))
                        .foregroundStyle(pal.onSurfaceVariant.opacity(0.6))
                }
                .buttonStyle(.plain)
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

public struct BlinkSelfAvatar: View {
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings
    var size: CGFloat = 34

    public init(size: CGFloat = 34) {
        self.size = size
    }

    public var body: some View {
        ZStack(alignment: .bottomTrailing) {
            Circle()
                .fill(pal.primary)
                .frame(width: size, height: size)
                .overlay(
                    Text(strings.selfAvatar)
                        .font(.system(size: size * 0.36, weight: .semibold))
                        .foregroundStyle(pal.onPrimary)
                )
            Circle()
                .fill(pal.success)
                .frame(width: 9, height: 9)
        }
    }
}

public func formatBlinkBytes(_ bytes: UInt64) -> String {
    let b = Double(bytes)
    if b >= 1024 * 1024 * 1024 {
        return String(format: "%.2f GB", b / (1024 * 1024 * 1024))
    } else if b >= 1024 * 1024 {
        return String(format: "%.1f MB", b / (1024 * 1024))
    } else if b >= 1024 {
        return String(format: "%.1f KB", b / 1024)
    } else {
        return "\(bytes) B"
    }
}

public extension Data {
    func shortHex(bytes: Int = 4) -> String {
        prefix(bytes).map { String(format: "%02X", $0) }.joined()
    }
}
