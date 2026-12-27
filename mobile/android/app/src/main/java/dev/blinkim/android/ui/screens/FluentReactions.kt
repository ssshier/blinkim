package dev.blinkim.android.ui.screens

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp
import java.util.concurrent.ConcurrentHashMap

internal data class FluentReaction(
    val id: String,
    val emoji: String,
    val labelZh: String,
    val labelEn: String,
)

internal val QUICK_REACTION_EMOJIS: List<String> = listOf("👍", "❤️", "😂", "🔥", "🎉", "👏")

internal val FLUENT_2D_REACTIONS: List<FluentReaction> = listOf(
    FluentReaction("grinning_face", "😀", "露齿笑", "Grinning"),
    FluentReaction("face_with_tears_of_joy", "😂", "笑哭", "Tears of joy"),
    FluentReaction("rolling_on_the_floor_laughing", "🤣", "笑翻", "ROFL"),
    FluentReaction("smiling_face_with_smiling_eyes", "😊", "微笑", "Smiling"),
    FluentReaction("smiling_face_with_hearts", "🥰", "喜爱", "Hearts"),
    FluentReaction("smiling_face_with_heart_eyes", "😍", "花痴", "Heart eyes"),
    FluentReaction("face_blowing_a_kiss", "😘", "飞吻", "Kiss"),
    FluentReaction("winking_face", "😉", "眨眼", "Wink"),
    FluentReaction("thinking_face", "🤔", "思考", "Thinking"),
    FluentReaction("smirking_face", "😏", "得意", "Smirk"),
    FluentReaction("smiling_face_with_sunglasses", "😎", "酷", "Cool"),
    FluentReaction("face_with_rolling_eyes", "🙄", "无语", "Eye roll"),
    FluentReaction("flushed_face", "😳", "脸红", "Flushed"),
    FluentReaction("loudly_crying_face", "😭", "大哭", "Loudly crying"),
    FluentReaction("crying_face", "😢", "难过", "Crying"),
    FluentReaction("pleading_face", "🥺", "拜托", "Pleading"),
    FluentReaction("face_screaming_in_fear", "😱", "震惊", "Screaming"),
    FluentReaction("exploding_head", "🤯", "炸裂", "Mind blown"),
    FluentReaction("sleeping_face", "😴", "睡觉", "Sleeping"),
    FluentReaction("partying_face", "🥳", "庆祝", "Partying"),
    FluentReaction("melting_face", "🫠", "融化", "Melting"),
    FluentReaction("saluting_face", "🫡", "敬礼", "Saluting"),
    FluentReaction("face_holding_back_tears", "🥹", "感动", "Holding tears"),
    FluentReaction("pouting_face", "😡", "生气", "Angry"),
    FluentReaction("skull", "💀", "笑死", "Skull"),
    FluentReaction("ghost", "👻", "幽灵", "Ghost"),
    FluentReaction("thumbs_up", "👍", "点赞", "Thumbs up"),
    FluentReaction("thumbs_down", "👎", "踩", "Thumbs down"),
    FluentReaction("clapping_hands", "👏", "鼓掌", "Clap"),
    FluentReaction("folded_hands", "🙏", "感谢", "Thanks"),
    FluentReaction("handshake", "🤝", "握手", "Handshake"),
    FluentReaction("victory_hand", "✌️", "耶", "Victory"),
    FluentReaction("waving_hand", "👋", "挥手", "Wave"),
    FluentReaction("flexed_biceps", "💪", "加油", "Muscle"),
    FluentReaction("raising_hands", "🙌", "欢呼", "Raising hands"),
    FluentReaction("eyes", "👀", "围观", "Eyes"),
    FluentReaction("red_heart", "❤️", "红心", "Red heart"),
    FluentReaction("sparkles", "✨", "闪亮", "Sparkles"),
    FluentReaction("fire", "🔥", "火", "Fire"),
    FluentReaction("party_popper", "🎉", "礼花", "Party"),
    FluentReaction("hundred_points", "💯", "满分", "100"),
    FluentReaction("check_mark_button", "✅", "完成", "Check"),
    FluentReaction("cross_mark", "❌", "叉号", "Cross"),
    FluentReaction("star", "⭐", "星星", "Star"),
    FluentReaction("rocket", "🚀", "火箭", "Rocket"),
    FluentReaction("trophy", "🏆", "奖杯", "Trophy"),
    FluentReaction("light_bulb", "💡", "灵感", "Idea"),
    FluentReaction("hot_beverage", "☕", "咖啡", "Coffee"),
    FluentReaction("clinking_beer_mugs", "🍻", "干杯", "Cheers"),
    FluentReaction("wrapped_gift", "🎁", "礼物", "Gift"),
)

private val fluentEmojiCache = ConcurrentHashMap<String, ImageBitmap>()

private fun normalizeEmoji(raw: String): String = raw.replace("\uFE0F", "")

internal fun findFluentReactionByEmoji(emoji: String): FluentReaction? {
    FLUENT_2D_REACTIONS.firstOrNull { it.emoji == emoji }?.let { return it }
    val norm = normalizeEmoji(emoji)
    return FLUENT_2D_REACTIONS.firstOrNull { normalizeEmoji(it.emoji) == norm }
}

@Composable
internal fun rememberFluentReactionBitmap(id: String): ImageBitmap? {
    val context = LocalContext.current
    return remember(id) {
        fluentEmojiCache[id] ?: runCatching {
            context.assets.open("stickers/fluent2d/$id.png").use { stream ->
                BitmapFactory.decodeStream(stream)?.asImageBitmap()
            }
        }.getOrNull()?.also { fluentEmojiCache[id] = it }
    }
}

@Composable
internal fun FluentEmojiIcon(
    emoji: String,
    size: Dp,
    contentDescription: String? = null,
    fallbackFontSize: TextUnit = 18.sp,
) {
    val def = remember(emoji) { findFluentReactionByEmoji(emoji) }
    val bitmap = def?.let { rememberFluentReactionBitmap(it.id) }
    if (bitmap != null) {
        Image(
            bitmap = bitmap,
            contentDescription = contentDescription ?: def.labelEn,
            contentScale = ContentScale.Fit,
            modifier = Modifier.size(size),
        )
    } else {
        Text(text = emoji, fontSize = fallbackFontSize, maxLines = 1)
    }
}
