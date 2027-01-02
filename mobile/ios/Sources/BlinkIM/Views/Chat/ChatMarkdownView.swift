import SwiftUI

private final class BlinkMarkdownBlockBox: NSObject {
    let blocks: [FfiMdBlock]
    init(_ blocks: [FfiMdBlock]) { self.blocks = blocks }
}

private enum BlinkMarkdownParseCache {
    // NSCache is thread-safe and evicts automatically under memory pressure.
    nonisolated(unsafe) static let shared: NSCache<NSString, BlinkMarkdownBlockBox> = {
        let cache = NSCache<NSString, BlinkMarkdownBlockBox>()
        cache.countLimit = 256
        return cache
    }()
}

func blinkCachedParseMarkdown(_ text: String) -> [FfiMdBlock] {
    let key = text as NSString
    if let cached = BlinkMarkdownParseCache.shared.object(forKey: key) {
        return cached.blocks
    }
    let blocks = ffiParseMarkdown(text: text)
    BlinkMarkdownParseCache.shared.setObject(BlinkMarkdownBlockBox(blocks), forKey: key)
    return blocks
}

func blinkMentionSegments(_ text: String, mentionNames: [String]) -> [(String, Bool)] {
    guard text.contains("@") else { return [(text, false)] }
    let builtins = ["所有人", "全体成员", "everyone", "all"]
    var seen = Set<String>()
    let choices = (mentionNames + builtins)
        .filter { !$0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && seen.insert($0).inserted }
        .sorted { $0.count > $1.count }
        .map { NSRegularExpression.escapedPattern(for: $0) }
        .joined(separator: "|")
    let pattern = "(?<![\\p{L}\\p{N}_])@(?:(?:\(choices))|[\\p{L}\\p{N}_-]+)(?![\\p{L}\\p{N}_-])"
    guard let regex = try? NSRegularExpression(pattern: pattern) else {
        return [(text, false)]
    }
    let ns = text as NSString
    let matches = regex.matches(in: text, range: NSRange(location: 0, length: ns.length))
    guard !matches.isEmpty else { return [(text, false)] }
    var segments: [(String, Bool)] = []
    var cursor = 0
    for match in matches {
        if match.range.location > cursor {
            segments.append((ns.substring(with: NSRange(location: cursor, length: match.range.location - cursor)), false))
        }
        segments.append((ns.substring(with: match.range), true))
        cursor = match.range.location + match.range.length
    }
    if cursor < ns.length {
        segments.append((ns.substring(from: cursor), false))
    }
    return segments
}

func blinkIsPlainMarkdown(_ blocks: [FfiMdBlock]) -> Bool {
    if blocks.isEmpty { return true }
    guard blocks.count == 1, case let .paragraph(spans) = blocks[0] else {
        return false
    }
    return spans.allSatisfy { span in
        if case .text = span { return true }
        return false
    }
}

func blinkClipMarkdownPreview(_ text: String, maxLines: Int, maxChars: Int) -> String {
    var lines = 1
    var chars = 0
    var idx = text.startIndex
    while idx < text.endIndex {
        if chars >= maxChars {
            return String(text[..<idx])
        }
        if text[idx] == "\n" {
            if lines >= maxLines {
                return String(text[..<idx])
            }
            lines += 1
        }
        chars += 1
        idx = text.index(after: idx)
    }
    return text
}

func blinkMarkdownAttributedString(
    spans: [FfiMdSpan],
    baseSize: CGFloat,
    textColor: Color,
    accentColor: Color,
    codeBg: Color,
    baseBold: Bool = false,
    mentionNames: [String] = [],
    highlightMentions: Bool = false
) -> AttributedString {
    var result = AttributedString()
    for span in spans {
        switch span {
        case let .text(text):
            let segments = highlightMentions
                ? blinkMentionSegments(text, mentionNames: mentionNames)
                : [(text, false)]
            for (segment, isMention) in segments {
                var part = AttributedString(segment)
                if isMention {
                    part.font = .system(size: baseSize, weight: .semibold)
                    part.foregroundColor = accentColor
                } else {
                    part.font = .system(size: baseSize, weight: baseBold ? .semibold : .regular)
                    part.foregroundColor = textColor
                }
                result.append(part)
            }

        case let .styled(text, bold, italic, strike):
            var part = AttributedString(text)
            var font: Font = .system(size: baseSize, weight: bold ? .bold : (baseBold ? .semibold : .regular))
            if italic { font = font.italic() }
            part.font = font
            part.foregroundColor = textColor
            if strike { part.strikethroughStyle = .single }
            result.append(part)

        case let .code(code):
            var part = AttributedString(" \(code) ")
            part.font = .system(size: max(baseSize - 1, 11), weight: baseBold ? .semibold : .regular, design: .monospaced)
            part.foregroundColor = textColor
            part.backgroundColor = codeBg
            result.append(part)

        case let .link(label, url):
            var part = AttributedString(label)
            part.font = .system(size: baseSize, weight: baseBold ? .semibold : .regular)
            part.foregroundColor = accentColor
            part.underlineStyle = .single
            if let parsed = URL(string: url) {
                part.link = parsed
            }
            result.append(part)
        }
    }
    return result
}

struct ChatMarkdownView: View {
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    let text: String
    let fontSize: CGFloat
    let isMine: Bool
    let onCopyCode: (String) -> Void
    var mentionNames: [String] = []
    var highlightMentions: Bool = false
    var preparsedBlocks: [FfiMdBlock]? = nil

    private var inlineCodeBg: Color {
        if pal.isDark {
            return pal.onSurface.opacity(0.14)
        }
        return isMine ? Color.white.opacity(0.55) : pal.onSurface.opacity(0.08)
    }

    private var codeBlockBg: Color {
        if pal.isDark {
            return pal.background.opacity(0.58)
        }
        return isMine ? Color.white.opacity(0.68) : pal.surfaceLow
    }

    var body: some View {
        let blocks = preparsedBlocks ?? blinkCachedParseMarkdown(text)
        if blinkIsPlainMarkdown(blocks) {
            if highlightMentions, text.contains("@") {
                Text(
                    blinkMarkdownAttributedString(
                        spans: [.text(text: text)],
                        baseSize: fontSize,
                        textColor: pal.onSurface,
                        accentColor: pal.primary,
                        codeBg: inlineCodeBg,
                        mentionNames: mentionNames,
                        highlightMentions: true
                    )
                )
                .lineSpacing(3)
                .textSelection(.enabled)
            } else {
                Text(text)
                    .font(.system(size: fontSize))
                    .lineSpacing(3)
                    .foregroundStyle(pal.onSurface)
                    .textSelection(.enabled)
            }
        } else {
            VStack(alignment: .leading, spacing: 6) {
                ForEach(Array(blocks.enumerated()), id: \.offset) { _, block in
                    blockView(block)
                }
            }
        }
    }

    @ViewBuilder
    private func blockView(_ block: FfiMdBlock) -> some View {
        switch block {
        case let .paragraph(spans):
            Text(
                blinkMarkdownAttributedString(
                    spans: spans,
                    baseSize: fontSize,
                    textColor: pal.onSurface,
                    accentColor: pal.primary,
                    codeBg: inlineCodeBg,
                    mentionNames: mentionNames,
                    highlightMentions: highlightMentions
                )
            )
            .lineSpacing(3)
            .tint(pal.primary)
            .textSelection(.enabled)

        case let .heading(level, spans):
            let headingSize: CGFloat = switch level {
            case 1: fontSize + 3
            case 2: fontSize + 1.5
            default: fontSize + 0.5
            }
            Text(
                blinkMarkdownAttributedString(
                    spans: spans,
                    baseSize: headingSize,
                    textColor: pal.onSurface,
                    accentColor: pal.primary,
                    codeBg: inlineCodeBg,
                    baseBold: true,
                    mentionNames: mentionNames,
                    highlightMentions: highlightMentions
                )
            )
            .lineSpacing(2)
            .tint(pal.primary)
            .textSelection(.enabled)

        case let .quote(spans):
            HStack(alignment: .top, spacing: 8) {
                RoundedRectangle(cornerRadius: 1.5)
                    .fill(pal.primary.opacity(0.55))
                    .frame(width: 3)
                Text(
                    blinkMarkdownAttributedString(
                        spans: spans,
                        baseSize: fontSize,
                        textColor: pal.onSurfaceVariant,
                        accentColor: pal.primary,
                        codeBg: inlineCodeBg,
                        mentionNames: mentionNames,
                        highlightMentions: highlightMentions
                    )
                )
                .lineSpacing(3)
                .tint(pal.primary)
                .textSelection(.enabled)
            }
            .fixedSize(horizontal: false, vertical: true)

        case let .listItem(ordered, index, spans):
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                Text(ordered ? "\(index)." : "•")
                    .font(.system(size: fontSize))
                    .monospacedDigit()
                    .foregroundStyle(pal.onSurfaceVariant)
                Text(
                    blinkMarkdownAttributedString(
                        spans: spans,
                        baseSize: fontSize,
                        textColor: pal.onSurface,
                        accentColor: pal.primary,
                        codeBg: inlineCodeBg,
                        mentionNames: mentionNames,
                        highlightMentions: highlightMentions
                    )
                )
                .lineSpacing(3)
                .tint(pal.primary)
                .textSelection(.enabled)
            }

        case let .codeBlock(lang, code):
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Text(lang ?? "code")
                        .font(.system(size: BlinkType.caption, weight: .medium))
                        .foregroundStyle(pal.onSurfaceVariant)
                    Spacer()
                    Button {
                        onCopyCode(code)
                    } label: {
                        HStack(spacing: 3) {
                            Image(systemName: "doc.on.doc")
                                .font(.system(size: BlinkIcon.micro, weight: .medium))
                            Text(strings.actionCopy)
                                .font(.system(size: BlinkType.caption, weight: .medium))
                        }
                        .foregroundStyle(pal.primary)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(strings.actionCopy)
                }
                ScrollView(.horizontal, showsIndicators: false) {
                    Text(code.isEmpty ? " " : code)
                        .font(.system(size: max(fontSize - 1.5, 11.5), design: .monospaced))
                        .foregroundStyle(pal.onSurface)
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 8)
            .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(codeBlockBg))
            .overlay(
                RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .strokeBorder(pal.outlineVariant, lineWidth: 0.5)
            )
        }
    }
}
