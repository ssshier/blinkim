//! Built-in Microsoft Fluent UI Emoji 2D (Color) Top 50 reaction catalog (MIT license).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

use cpui::Bitmap;

const ATLAS_PNG: &[u8] = include_bytes!("../../../assets/stickers/fluent2d-atlas.png");
const TILE_SIZE: u32 = 128;
const TILE_BYTES: usize = (TILE_SIZE as usize) * (TILE_SIZE as usize) * 4;

#[derive(Clone, Copy, Debug)]
pub(crate) struct StickerDef {
    pub id: &'static str,
    pub emoji: &'static str,
    pub label_zh: &'static str,
    pub label_en: &'static str,
}

pub(crate) const FLUENT_2D_STICKERS: &[StickerDef] = &[
    StickerDef { id: "grinning_face", emoji: "😀", label_zh: "露齿笑", label_en: "Grinning" },
    StickerDef { id: "face_with_tears_of_joy", emoji: "😂", label_zh: "笑哭", label_en: "Tears of joy" },
    StickerDef { id: "rolling_on_the_floor_laughing", emoji: "🤣", label_zh: "笑翻", label_en: "ROFL" },
    StickerDef { id: "smiling_face_with_smiling_eyes", emoji: "😊", label_zh: "微笑", label_en: "Smiling" },
    StickerDef { id: "smiling_face_with_hearts", emoji: "🥰", label_zh: "喜爱", label_en: "Hearts" },
    StickerDef { id: "smiling_face_with_heart_eyes", emoji: "😍", label_zh: "花痴", label_en: "Heart eyes" },
    StickerDef { id: "face_blowing_a_kiss", emoji: "😘", label_zh: "飞吻", label_en: "Kiss" },
    StickerDef { id: "winking_face", emoji: "😉", label_zh: "眨眼", label_en: "Wink" },
    StickerDef { id: "thinking_face", emoji: "🤔", label_zh: "思考", label_en: "Thinking" },
    StickerDef { id: "smirking_face", emoji: "😏", label_zh: "得意", label_en: "Smirk" },
    StickerDef { id: "smiling_face_with_sunglasses", emoji: "😎", label_zh: "酷", label_en: "Cool" },
    StickerDef { id: "face_with_rolling_eyes", emoji: "🙄", label_zh: "无语", label_en: "Eye roll" },
    StickerDef { id: "flushed_face", emoji: "😳", label_zh: "脸红", label_en: "Flushed" },
    StickerDef { id: "loudly_crying_face", emoji: "😭", label_zh: "大哭", label_en: "Loudly crying" },
    StickerDef { id: "crying_face", emoji: "😢", label_zh: "难过", label_en: "Crying" },
    StickerDef { id: "pleading_face", emoji: "🥺", label_zh: "拜托", label_en: "Pleading" },
    StickerDef { id: "face_screaming_in_fear", emoji: "😱", label_zh: "震惊", label_en: "Screaming" },
    StickerDef { id: "exploding_head", emoji: "🤯", label_zh: "炸裂", label_en: "Mind blown" },
    StickerDef { id: "sleeping_face", emoji: "😴", label_zh: "睡觉", label_en: "Sleeping" },
    StickerDef { id: "partying_face", emoji: "🥳", label_zh: "庆祝", label_en: "Partying" },
    StickerDef { id: "melting_face", emoji: "🫠", label_zh: "融化", label_en: "Melting" },
    StickerDef { id: "saluting_face", emoji: "🫡", label_zh: "敬礼", label_en: "Saluting" },
    StickerDef { id: "face_holding_back_tears", emoji: "🥹", label_zh: "感动", label_en: "Holding tears" },
    StickerDef { id: "pouting_face", emoji: "😡", label_zh: "生气", label_en: "Angry" },
    StickerDef { id: "skull", emoji: "💀", label_zh: "笑死", label_en: "Skull" },
    StickerDef { id: "ghost", emoji: "👻", label_zh: "幽灵", label_en: "Ghost" },
    StickerDef { id: "thumbs_up", emoji: "👍", label_zh: "点赞", label_en: "Thumbs up" },
    StickerDef { id: "thumbs_down", emoji: "👎", label_zh: "踩", label_en: "Thumbs down" },
    StickerDef { id: "clapping_hands", emoji: "👏", label_zh: "鼓掌", label_en: "Clap" },
    StickerDef { id: "folded_hands", emoji: "🙏", label_zh: "感谢", label_en: "Thanks" },
    StickerDef { id: "handshake", emoji: "🤝", label_zh: "握手", label_en: "Handshake" },
    StickerDef { id: "victory_hand", emoji: "✌️", label_zh: "耶", label_en: "Victory" },
    StickerDef { id: "waving_hand", emoji: "👋", label_zh: "挥手", label_en: "Wave" },
    StickerDef { id: "flexed_biceps", emoji: "💪", label_zh: "加油", label_en: "Muscle" },
    StickerDef { id: "raising_hands", emoji: "🙌", label_zh: "欢呼", label_en: "Raising hands" },
    StickerDef { id: "eyes", emoji: "👀", label_zh: "围观", label_en: "Eyes" },
    StickerDef { id: "red_heart", emoji: "❤️", label_zh: "红心", label_en: "Red heart" },
    StickerDef { id: "sparkles", emoji: "✨", label_zh: "闪亮", label_en: "Sparkles" },
    StickerDef { id: "fire", emoji: "🔥", label_zh: "火", label_en: "Fire" },
    StickerDef { id: "party_popper", emoji: "🎉", label_zh: "礼花", label_en: "Party" },
    StickerDef { id: "hundred_points", emoji: "💯", label_zh: "满分", label_en: "100" },
    StickerDef { id: "check_mark_button", emoji: "✅", label_zh: "完成", label_en: "Check" },
    StickerDef { id: "cross_mark", emoji: "❌", label_zh: "叉号", label_en: "Cross" },
    StickerDef { id: "star", emoji: "⭐", label_zh: "星星", label_en: "Star" },
    StickerDef { id: "rocket", emoji: "🚀", label_zh: "火箭", label_en: "Rocket" },
    StickerDef { id: "trophy", emoji: "🏆", label_zh: "奖杯", label_en: "Trophy" },
    StickerDef { id: "light_bulb", emoji: "💡", label_zh: "灵感", label_en: "Idea" },
    StickerDef { id: "hot_beverage", emoji: "☕", label_zh: "咖啡", label_en: "Coffee" },
    StickerDef { id: "clinking_beer_mugs", emoji: "🍻", label_zh: "干杯", label_en: "Cheers" },
    StickerDef { id: "wrapped_gift", emoji: "🎁", label_zh: "礼物", label_en: "Gift" },
];

fn atlas_rgba() -> &'static [u8] {
    static RGBA: OnceLock<Vec<u8>> = OnceLock::new();
    RGBA.get_or_init(|| {
        let img = image::load_from_memory_with_format(ATLAS_PNG, image::ImageFormat::Png)
            .expect("bundled Fluent 2D reaction atlas is valid PNG")
            .to_rgba8();
        debug_assert_eq!(img.width(), TILE_SIZE);
        debug_assert_eq!(img.height(), TILE_SIZE * FLUENT_2D_STICKERS.len() as u32);
        img.into_raw()
    })
}

fn normalize_emoji(raw: &str) -> String {
    raw.chars().filter(|&c| c != '\u{fe0f}').collect()
}

fn index_by_emoji(emoji: &str) -> Option<usize> {
    if let Some(i) = FLUENT_2D_STICKERS.iter().position(|s| s.emoji == emoji) {
        return Some(i);
    }
    let norm = normalize_emoji(emoji);
    FLUENT_2D_STICKERS
        .iter()
        .position(|s| normalize_emoji(s.emoji) == norm)
}

fn bitmap_at(idx: usize) -> Option<Bitmap> {
    thread_local! {
        static CACHE: RefCell<HashMap<usize, Bitmap>> = RefCell::new(HashMap::new());
    }
    CACHE.with(|cache| {
        if let Some(existing) = cache.borrow().get(&idx) {
            return Some(existing.clone());
        }
        let start = idx * TILE_BYTES;
        let slice = &atlas_rgba()[start..start + TILE_BYTES];
        let bmp = Bitmap::from_rgba(TILE_SIZE, TILE_SIZE, slice.to_vec())?;
        cache.borrow_mut().insert(idx, bmp.clone());
        Some(bmp)
    })
}

/// Returns a cached 128×128 RGBA `cpui::Bitmap` for a Fluent 2D sticker ID.
pub(crate) fn bitmap(sticker_id: &str) -> Option<Bitmap> {
    let idx = FLUENT_2D_STICKERS.iter().position(|s| s.id == sticker_id)?;
    bitmap_at(idx)
}

/// Returns a cached 128×128 RGBA `cpui::Bitmap` matching a reaction emoji string.
pub(crate) fn bitmap_for_emoji(emoji: &str) -> Option<Bitmap> {
    let idx = index_by_emoji(emoji)?;
    bitmap_at(idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_50_fluent_2d_reactions_decode_and_resolve_by_emoji() {
        assert_eq!(FLUENT_2D_STICKERS.len(), 50);
        for s in FLUENT_2D_STICKERS {
            let by_id = bitmap(s.id).unwrap_or_else(|| panic!("missing bitmap for {}", s.id));
            assert_eq!(by_id.size(), (TILE_SIZE, TILE_SIZE));
            let by_emoji = bitmap_for_emoji(s.emoji)
                .unwrap_or_else(|| panic!("missing emoji lookup for {}", s.emoji));
            assert_eq!(by_emoji.size(), (TILE_SIZE, TILE_SIZE));
        }
        // Variation-selector stripped heart should also match red_heart.
        assert!(bitmap_for_emoji("❤").is_some());
    }
}
