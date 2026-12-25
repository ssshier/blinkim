package dev.blinkim.android.ui.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.theme.LocalBlinkPalette

internal enum class ToastTone {
    INFO,
    SUCCESS,
    WARNING,
    ERROR,
}

private val ERROR_KEYWORDS = listOf(
    "失败", "错误", "无效", "无法",
    "fail", "error", "invalid", "unable", "expired",
    "失敗", "エラー", "無効",
    "실패", "오류", "유효하지",
)

private val WARNING_KEYWORDS = listOf(
    "为空", "没有", "无可", "取消", "拒绝",
    "empty", "nothing", "cancel", "declined", "unavailable",
    "空です", "ありません", "キャンセル", "拒否",
    "비어", "없습니다", "취소", "거절",
)

private val SUCCESS_KEYWORDS = listOf(
    "已", "成功", "完成", "保存",
    "copied", "sent", "saved", "verified", "synced", "created",
    "deleted", "removed", "cleaned", "pinned", "unpinned",
    "forwarded", "pushed", "left", "rotated", "submitted", "added", "updated",
    "完了", "コピー", "送信", "保存", "作成", "削除", "しました",
    "했습니다", "완료", "복사", "전송",
)

internal fun classifyToastTone(message: String): ToastTone {
    val lower = message.lowercase()
    return when {
        ERROR_KEYWORDS.any { lower.contains(it) } -> ToastTone.ERROR
        WARNING_KEYWORDS.any { lower.contains(it) } -> ToastTone.WARNING
        SUCCESS_KEYWORDS.any { lower.contains(it) } -> ToastTone.SUCCESS
        else -> ToastTone.INFO
    }
}

/**
 * Compact Floating Mist Glass capsule toast displayed above the bottom navigation bar or composer.
 */
@Composable
fun BlinkFloatingToast(
    message: String?,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val palette = LocalBlinkPalette.current
    var renderedMessage by remember { mutableStateOf(message.orEmpty()) }
    if (message != null) {
        renderedMessage = message
    }

    AnimatedVisibility(
        visible = message != null,
        modifier = modifier,
        enter = fadeIn(tween(durationMillis = 180)) +
            slideInVertically(
                animationSpec = tween(durationMillis = 220, easing = FastOutSlowInEasing),
                initialOffsetY = { it / 2 },
            ),
        exit = fadeOut(tween(durationMillis = 160)) +
            slideOutVertically(
                animationSpec = tween(durationMillis = 180, easing = FastOutSlowInEasing),
                targetOffsetY = { it / 2 },
            ),
    ) {
        val tone = remember(renderedMessage) { classifyToastTone(renderedMessage) }
        val accent = when (tone) {
            ToastTone.ERROR -> palette.error
            ToastTone.WARNING -> palette.warning
            ToastTone.SUCCESS -> palette.success
            ToastTone.INFO -> palette.primary
        }
        val shape = RoundedCornerShape(22.dp)
        val borderColor = if (palette.isDark) palette.glassBorder else palette.outlineVariant

        Row(
            modifier = Modifier
                .semantics { liveRegion = LiveRegionMode.Polite }
                .widthIn(max = 360.dp)
                .shadow(
                    elevation = if (palette.isDark) 12.dp else 8.dp,
                    shape = shape,
                    ambientColor = palette.glassShadow,
                    spotColor = palette.glassShadow,
                )
                .clip(shape)
                .background(palette.floatingNavBarBrush())
                .border(0.75.dp, borderColor, shape)
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = onDismiss,
                )
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(20.dp)
                    .clip(CircleShape)
                    .background(accent.copy(alpha = if (palette.isDark) 0.22f else 0.14f)),
                contentAlignment = Alignment.Center,
            ) {
                when (tone) {
                    ToastTone.SUCCESS -> Icon(
                        imageVector = BlinkIcons.Check,
                        contentDescription = null,
                        tint = accent,
                        modifier = Modifier.size(12.dp),
                    )
                    ToastTone.WARNING, ToastTone.ERROR -> Icon(
                        imageVector = BlinkIcons.CircleAlert,
                        contentDescription = null,
                        tint = accent,
                        modifier = Modifier.size(12.dp),
                    )
                    ToastTone.INFO -> Box(
                        modifier = Modifier
                            .size(7.dp)
                            .clip(CircleShape)
                            .background(accent),
                    )
                }
            }
            Text(
                text = renderedMessage,
                color = palette.onSurface,
                fontSize = 13.sp,
                lineHeight = 18.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
