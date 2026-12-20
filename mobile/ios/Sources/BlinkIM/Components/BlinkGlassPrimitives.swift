import SwiftUI

// MARK: - L1 Glass Surface & Avatar Primitives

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
