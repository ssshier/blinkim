import SwiftUI
#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

struct FluentReaction: Identifiable, Hashable {
    let id: String
    let emoji: String
    let labelZh: String
    let labelEn: String
}

enum FluentReactions {
    static let all: [FluentReaction] = [
        FluentReaction(id: "grinning_face", emoji: "😀", labelZh: "露齿笑", labelEn: "Grinning"),
        FluentReaction(id: "face_with_tears_of_joy", emoji: "😂", labelZh: "笑哭", labelEn: "Tears of joy"),
        FluentReaction(id: "rolling_on_the_floor_laughing", emoji: "🤣", labelZh: "笑翻", labelEn: "ROFL"),
        FluentReaction(id: "smiling_face_with_smiling_eyes", emoji: "😊", labelZh: "微笑", labelEn: "Smiling"),
        FluentReaction(id: "smiling_face_with_hearts", emoji: "🥰", labelZh: "喜爱", labelEn: "Hearts"),
        FluentReaction(id: "smiling_face_with_heart_eyes", emoji: "😍", labelZh: "花痴", labelEn: "Heart eyes"),
        FluentReaction(id: "face_blowing_a_kiss", emoji: "😘", labelZh: "飞吻", labelEn: "Kiss"),
        FluentReaction(id: "winking_face", emoji: "😉", labelZh: "眨眼", labelEn: "Wink"),
        FluentReaction(id: "thinking_face", emoji: "🤔", labelZh: "思考", labelEn: "Thinking"),
        FluentReaction(id: "smirking_face", emoji: "😏", labelZh: "得意", labelEn: "Smirk"),
        FluentReaction(id: "smiling_face_with_sunglasses", emoji: "😎", labelZh: "酷", labelEn: "Cool"),
        FluentReaction(id: "face_with_rolling_eyes", emoji: "🙄", labelZh: "无语", labelEn: "Eye roll"),
        FluentReaction(id: "flushed_face", emoji: "😳", labelZh: "脸红", labelEn: "Flushed"),
        FluentReaction(id: "loudly_crying_face", emoji: "😭", labelZh: "大哭", labelEn: "Loudly crying"),
        FluentReaction(id: "crying_face", emoji: "😢", labelZh: "难过", labelEn: "Crying"),
        FluentReaction(id: "pleading_face", emoji: "🥺", labelZh: "拜托", labelEn: "Pleading"),
        FluentReaction(id: "face_screaming_in_fear", emoji: "😱", labelZh: "震惊", labelEn: "Screaming"),
        FluentReaction(id: "exploding_head", emoji: "🤯", labelZh: "炸裂", labelEn: "Mind blown"),
        FluentReaction(id: "sleeping_face", emoji: "😴", labelZh: "睡觉", labelEn: "Sleeping"),
        FluentReaction(id: "partying_face", emoji: "🥳", labelZh: "庆祝", labelEn: "Partying"),
        FluentReaction(id: "melting_face", emoji: "🫠", labelZh: "融化", labelEn: "Melting"),
        FluentReaction(id: "saluting_face", emoji: "🫡", labelZh: "敬礼", labelEn: "Saluting"),
        FluentReaction(id: "face_holding_back_tears", emoji: "🥹", labelZh: "感动", labelEn: "Holding tears"),
        FluentReaction(id: "pouting_face", emoji: "😡", labelZh: "生气", labelEn: "Angry"),
        FluentReaction(id: "skull", emoji: "💀", labelZh: "笑死", labelEn: "Skull"),
        FluentReaction(id: "ghost", emoji: "👻", labelZh: "幽灵", labelEn: "Ghost"),
        FluentReaction(id: "thumbs_up", emoji: "👍", labelZh: "点赞", labelEn: "Thumbs up"),
        FluentReaction(id: "thumbs_down", emoji: "👎", labelZh: "踩", labelEn: "Thumbs down"),
        FluentReaction(id: "clapping_hands", emoji: "👏", labelZh: "鼓掌", labelEn: "Clap"),
        FluentReaction(id: "folded_hands", emoji: "🙏", labelZh: "感谢", labelEn: "Thanks"),
        FluentReaction(id: "handshake", emoji: "🤝", labelZh: "握手", labelEn: "Handshake"),
        FluentReaction(id: "victory_hand", emoji: "✌️", labelZh: "耶", labelEn: "Victory"),
        FluentReaction(id: "waving_hand", emoji: "👋", labelZh: "挥手", labelEn: "Wave"),
        FluentReaction(id: "flexed_biceps", emoji: "💪", labelZh: "加油", labelEn: "Muscle"),
        FluentReaction(id: "raising_hands", emoji: "🙌", labelZh: "欢呼", labelEn: "Raising hands"),
        FluentReaction(id: "eyes", emoji: "👀", labelZh: "围观", labelEn: "Eyes"),
        FluentReaction(id: "red_heart", emoji: "❤️", labelZh: "红心", labelEn: "Red heart"),
        FluentReaction(id: "sparkles", emoji: "✨", labelZh: "闪亮", labelEn: "Sparkles"),
        FluentReaction(id: "fire", emoji: "🔥", labelZh: "火", labelEn: "Fire"),
        FluentReaction(id: "party_popper", emoji: "🎉", labelZh: "礼花", labelEn: "Party"),
        FluentReaction(id: "hundred_points", emoji: "💯", labelZh: "满分", labelEn: "100"),
        FluentReaction(id: "check_mark_button", emoji: "✅", labelZh: "完成", labelEn: "Check"),
        FluentReaction(id: "cross_mark", emoji: "❌", labelZh: "叉号", labelEn: "Cross"),
        FluentReaction(id: "star", emoji: "⭐", labelZh: "星星", labelEn: "Star"),
        FluentReaction(id: "rocket", emoji: "🚀", labelZh: "火箭", labelEn: "Rocket"),
        FluentReaction(id: "trophy", emoji: "🏆", labelZh: "奖杯", labelEn: "Trophy"),
        FluentReaction(id: "light_bulb", emoji: "💡", labelZh: "灵感", labelEn: "Idea"),
        FluentReaction(id: "hot_beverage", emoji: "☕", labelZh: "咖啡", labelEn: "Coffee"),
        FluentReaction(id: "clinking_beer_mugs", emoji: "🍻", labelZh: "干杯", labelEn: "Cheers"),
        FluentReaction(id: "wrapped_gift", emoji: "🎁", labelZh: "礼物", labelEn: "Gift"),
    ]

    private static func normalize(_ raw: String) -> String {
        raw.replacingOccurrences(of: "\u{FE0F}", with: "")
    }

    static func find(emoji: String) -> FluentReaction? {
        if let exact = all.first(where: { $0.emoji == emoji }) {
            return exact
        }
        let norm = normalize(emoji)
        return all.first(where: { normalize($0.emoji) == norm })
    }

    private static func resourceURL(forId id: String) -> URL? {
        let bundles: [Bundle] = {
            #if SWIFT_PACKAGE
            return [Bundle.module, Bundle.main]
            #else
            return [Bundle.main]
            #endif
        }()
        for bundle in bundles {
            if let url = bundle.url(forResource: id, withExtension: "png", subdirectory: "Stickers/fluent2d") {
                return url
            }
            if let url = bundle.url(forResource: id, withExtension: "png", subdirectory: "fluent2d") {
                return url
            }
            if let url = bundle.url(forResource: id, withExtension: "png") {
                return url
            }
        }
        return nil
    }

    #if canImport(UIKit)
    private static let cache = NSCache<NSString, UIImage>()

    static func uiImage(forId id: String) -> UIImage? {
        let key = id as NSString
        if let hit = cache.object(forKey: key) {
            return hit
        }
        guard let url = resourceURL(forId: id),
              let data = try? Data(contentsOf: url),
              let img = UIImage(data: data) else {
            return nil
        }
        cache.setObject(img, forKey: key)
        return img
    }
    #elseif canImport(AppKit)
    private static let cache = NSCache<NSString, NSImage>()

    static func nsImage(forId id: String) -> NSImage? {
        let key = id as NSString
        if let hit = cache.object(forKey: key) {
            return hit
        }
        guard let url = resourceURL(forId: id),
              let img = NSImage(contentsOf: url) else {
            return nil
        }
        cache.setObject(img, forKey: key)
        return img
    }
    #endif
}

struct FluentEmojiIcon: View {
    let emoji: String
    let size: CGFloat
    var fallbackFontSize: CGFloat = 14

    var body: some View {
        if let def = FluentReactions.find(emoji: emoji) {
            #if canImport(UIKit)
            if let img = FluentReactions.uiImage(forId: def.id) {
                Image(uiImage: img)
                    .resizable()
                    .interpolation(.high)
                    .scaledToFit()
                    .frame(width: size, height: size)
                    .accessibilityLabel(def.labelEn)
            } else {
                Text(emoji).font(.system(size: fallbackFontSize))
            }
            #elseif canImport(AppKit)
            if let img = FluentReactions.nsImage(forId: def.id) {
                Image(nsImage: img)
                    .resizable()
                    .interpolation(.high)
                    .scaledToFit()
                    .frame(width: size, height: size)
                    .accessibilityLabel(def.labelEn)
            } else {
                Text(emoji).font(.system(size: fallbackFontSize))
            }
            #else
            Text(emoji).font(.system(size: fallbackFontSize))
            #endif
        } else {
            Text(emoji).font(.system(size: fallbackFontSize))
        }
    }
}

struct ReactMsgItem: Identifiable {
    let msg: FfiMessageView
    var id: Data { msg.msgId }
}

struct ChatReactionPickerSheet: View {
    @Environment(\.blinkPalette) private var pal
    @Environment(\.blinkStrings) private var strings

    let onSelect: (String) -> Void
    let onDismiss: () -> Void

    private let columns = Array(repeating: GridItem(.flexible(), spacing: 8), count: 6)

    var body: some View {
        BlinkSheetScaffold(title: strings.reactAction) {
            LazyVGrid(columns: columns, spacing: 10) {
                ForEach(FluentReactions.all) { item in
                    Button {
                        onSelect(item.emoji)
                        onDismiss()
                    } label: {
                        FluentEmojiIcon(emoji: item.emoji, size: 32, fallbackFontSize: 24)
                            .frame(width: 44, height: 44)
                            .background(
                                RoundedRectangle(cornerRadius: 12, style: .continuous)
                                    .fill(pal.surfaceHigh)
                            )
                            .overlay(
                                RoundedRectangle(cornerRadius: 12, style: .continuous)
                                    .strokeBorder(pal.outlineVariant, lineWidth: 0.5)
                            )
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(item.labelEn)
                }
            }
        }
    }
}
