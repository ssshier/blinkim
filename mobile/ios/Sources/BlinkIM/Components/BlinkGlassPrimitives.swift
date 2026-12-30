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
                    .font(.system(size: BlinkIcon.micro, weight: .semibold))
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

public func blinkFormatBadgeCount(_ count: Int) -> String {
    guard count > 0 else { return "" }
    return count > 99 ? "99+" : "\(count)"
}

/// Unified numeric count badge: perfect circle for 1-9, smooth horizontal capsule for 10-99 and 99+.
public struct BlinkCountBadge: View {
    let count: Int
    let containerColor: Color
    let contentColor: Color
    var size: CGFloat = 20
    var fontSize: CGFloat = 11

    public init(
        count: Int,
        containerColor: Color,
        contentColor: Color,
        size: CGFloat = 20,
        fontSize: CGFloat = 11
    ) {
        self.count = count
        self.containerColor = containerColor
        self.contentColor = contentColor
        self.size = size
        self.fontSize = fontSize
    }

    public var body: some View {
        let label = blinkFormatBadgeCount(count)
        if !label.isEmpty {
            let hPad: CGFloat = label.count <= 1 ? 0 : (size >= 20 ? 6 : 4.5)
            Text(label)
                .font(.system(size: fontSize, weight: .bold).monospacedDigit())
                .foregroundStyle(contentColor)
                .lineLimit(1)
                .fixedSize()
                .padding(.horizontal, hPad)
                .frame(minWidth: size, minHeight: size)
                .frame(height: size)
                .background(Capsule().fill(containerColor))
        }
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
                .frame(width: 24, height: 24)
            if checked {
                Image(systemName: "checkmark")
                    .font(.system(size: BlinkIcon.micro, weight: .bold))
                    .foregroundStyle(pal.onPrimary)
            } else {
                Circle()
                    .strokeBorder(pal.outline, lineWidth: 1.5)
                    .frame(width: 24, height: 24)
            }
        }
    }
}

// MARK: - Progressive iOS 26 Liquid Glass Helpers

public extension View {
    /// Applies native Liquid Glass on iOS 26+ and falls back to the supplied Mist Glass surface on earlier OS versions.
    @ViewBuilder
    func blinkLiquidGlass<S: Shape, Fallback: View>(
        in shape: S,
        tint: Color? = nil,
        interactive: Bool = false,
        @ViewBuilder fallback: () -> Fallback
    ) -> some View {
        #if os(iOS)
        if #available(iOS 26.0, *) {
            let base: Glass = tint.map { Glass.regular.tint($0) } ?? .regular
            self.glassEffect(interactive ? base.interactive() : base, in: shape)
        } else {
            self.background(fallback())
        }
        #else
        self.background(fallback())
        #endif
    }
}

public struct BlinkCircleIconButton: View {
    @Environment(\.blinkPalette) private var pal
    let systemImage: String
    var size: CGFloat = 40
    var tint: Color? = nil
    var surfaceTint: Color? = nil
    let action: () -> Void

    public init(
        systemImage: String,
        size: CGFloat = 40,
        tint: Color? = nil,
        surfaceTint: Color? = nil,
        action: @escaping () -> Void
    ) {
        self.systemImage = systemImage
        self.size = size
        self.tint = tint
        self.surfaceTint = surfaceTint
        self.action = action
    }

    public var body: some View {
        Button(action: action) {
            Image(systemName: systemImage)
                .font(.system(size: size * 0.44, weight: .semibold))
                .foregroundStyle(tint ?? pal.onSurface)
                .frame(width: size, height: size)
                .blinkLiquidGlass(in: Circle(), tint: surfaceTint, interactive: true) {
                    Circle()
                        .fill(surfaceTint != nil ? pal.tintSoft : Color.clear)
                        .background(
                            Circle()
                                .fill(pal.glassGradient)
                                .shadow(color: pal.glassShadow, radius: 4, y: 1)
                        )
                        .overlay(Circle().strokeBorder(surfaceTint != nil ? pal.tintBorder : pal.outlineVariant, lineWidth: 0.5))
                }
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

// MARK: - Floating Mist Glass Pill Toast

public enum BlinkToastTone: Equatable {
    case info, success, warning, error
}

private let blinkToastErrorKeywords = [
    "失败", "错误", "无效", "无法",
    "fail", "error", "invalid", "unable", "expired",
    "失敗", "エラー", "無効",
    "실패", "오류", "유효하지",
]

private let blinkToastWarningKeywords = [
    "为空", "没有", "无可", "取消", "拒绝",
    "empty", "nothing", "cancel", "declined", "unavailable",
    "空です", "ありません", "キャンセル", "拒否",
    "비어", "없습니다", "취소", "거절",
]

private let blinkToastSuccessKeywords = [
    "已", "成功", "完成", "保存",
    "copied", "sent", "saved", "verified", "synced", "created",
    "deleted", "removed", "cleaned", "pinned", "unpinned",
    "forwarded", "pushed", "left", "rotated", "submitted", "added", "updated",
    "完了", "コピー", "送信", "保存", "作成", "削除", "しました",
    "했습니다", "완료", "복사", "전송",
]

public func blinkClassifyToastTone(_ message: String) -> BlinkToastTone {
    let lower = message.lowercased()
    if blinkToastErrorKeywords.contains(where: { lower.contains($0) }) { return .error }
    if blinkToastWarningKeywords.contains(where: { lower.contains($0) }) { return .warning }
    if blinkToastSuccessKeywords.contains(where: { lower.contains($0) }) { return .success }
    return .info
}

public struct BlinkFloatingToast: View {
    @Environment(\.blinkPalette) private var pal
    let message: String
    let onDismiss: () -> Void

    public init(message: String, onDismiss: @escaping () -> Void) {
        self.message = message
        self.onDismiss = onDismiss
    }

    private var tone: BlinkToastTone { blinkClassifyToastTone(message) }

    private var accentColor: Color {
        switch tone {
        case .error: return pal.error
        case .warning: return pal.warning
        case .success: return pal.success
        case .info: return pal.primary
        }
    }

    public var body: some View {
        let shape = RoundedRectangle(cornerRadius: 22, style: .continuous)
        HStack(spacing: 8) {
            ZStack {
                Circle()
                    .fill(accentColor.opacity(pal.isDark ? 0.22 : 0.14))
                    .frame(width: 22, height: 22)
                switch tone {
                case .success:
                    Image(systemName: "checkmark")
                        .font(.system(size: BlinkIcon.micro, weight: .bold))
                        .foregroundStyle(accentColor)
                case .warning, .error:
                    Image(systemName: "exclamationmark")
                        .font(.system(size: BlinkIcon.micro, weight: .bold))
                        .foregroundStyle(accentColor)
                case .info:
                    Circle()
                        .fill(accentColor)
                        .frame(width: 8, height: 8)
                }
            }
            Text(message)
                .font(.system(size: BlinkType.meta, weight: .medium))
                .foregroundStyle(pal.onSurface)
                .lineLimit(2)
                .multilineTextAlignment(.leading)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .frame(maxWidth: 360)
        .blinkLiquidGlass(in: shape) {
            shape
                .fill(pal.floatingNavGradient)
                .shadow(color: pal.glassShadow, radius: pal.isDark ? 12 : 10, x: 0, y: 4)
                .overlay(
                    shape.strokeBorder(pal.isDark ? pal.glassBorder : pal.outlineVariant, lineWidth: 0.75)
                )
        }
        .contentShape(shape)
        .onTapGesture(perform: onDismiss)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
    }
}
