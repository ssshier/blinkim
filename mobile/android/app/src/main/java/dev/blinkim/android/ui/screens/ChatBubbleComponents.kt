package dev.blinkim.android.ui.screens

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.IntrinsicMeasurable
import androidx.compose.ui.layout.IntrinsicMeasureScope
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.MeasurePolicy
import androidx.compose.ui.layout.MeasureResult
import androidx.compose.ui.layout.MeasureScope
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.ceil
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.theme.DshPalette
import uniffi.blink_ffi.FfiDeliveryState

@Composable
internal fun MessageMetaRow(
    timeText: String,
    isSelf: Boolean,
    deliveryState: FfiDeliveryState,
    palette: DshPalette,
    onImage: Boolean,
) {
    if (timeText.isEmpty() && !isSelf) return
    val textTint = when {
        onImage -> Color.White
        isSelf -> palette.primary.copy(alpha = if (palette.isDark) 0.82f else 0.78f)
        else -> palette.onSurfaceVariant.copy(alpha = 0.68f)
    }
    val iconTint = when {
        deliveryState == FfiDeliveryState.FAILED -> if (onImage) lerp(palette.error, Color.White, 0.45f) else palette.error
        else -> textTint
    }
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(2.5.dp),
    ) {
        if (timeText.isNotEmpty()) {
            Text(
                text = timeText,
                fontSize = 10.sp,
                lineHeight = 12.sp,
                color = textTint,
                maxLines = 1,
            )
        }
        if (isSelf) {
            val icon = when (deliveryState) {
                FfiDeliveryState.SENDING -> BlinkIcons.Clock
                FfiDeliveryState.SENT -> BlinkIcons.Check
                FfiDeliveryState.DELIVERED, FfiDeliveryState.READ -> BlinkIcons.CheckCheck
                FfiDeliveryState.FAILED -> BlinkIcons.CircleAlert
            }
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = iconTint,
                modifier = Modifier.size(12.dp),
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ReactionsRow(
    reactions: List<String>,
    isSelf: Boolean,
    palette: DshPalette,
    onReact: ((String) -> Unit)?,
    modifier: Modifier = Modifier,
) {
    FlowRow(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        reactions.forEach { reaction ->
            val emoji = reaction.substringBefore(' ')
            val countText = reaction.substringAfter(' ', "")
            val pillBg = if (isSelf) {
                palette.primary.copy(alpha = 0.14f)
            } else {
                palette.onSurface.copy(alpha = if (palette.isDark) 0.08f else 0.06f)
            }
            Row(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(pillBg)
                    .then(
                        if (onReact != null && emoji.isNotEmpty()) Modifier.clickable { onReact(emoji) }
                        else Modifier
                    )
                    .padding(horizontal = 7.dp, vertical = 3.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(3.dp),
            ) {
                FluentEmojiIcon(emoji = emoji, size = 14.dp, fallbackFontSize = 11.5.sp)
                if (countText.isNotEmpty()) {
                    Text(
                        text = countText,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Medium,
                        color = if (isSelf) palette.onPrimaryContainer else palette.onSurface,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}

@Composable
internal fun BubbleFooterRow(
    reactions: List<String>,
    timeText: String,
    isSelf: Boolean,
    deliveryState: FfiDeliveryState,
    palette: DshPalette,
    onReact: ((String) -> Unit)?,
) {
    if (reactions.isEmpty()) {
        if (timeText.isNotEmpty() || isSelf) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End,
            ) {
                MessageMetaRow(timeText, isSelf, deliveryState, palette, onImage = false)
            }
        }
    } else {
        Row(
            modifier = Modifier.fillMaxWidth().padding(top = 2.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.Bottom,
        ) {
            ReactionsRow(
                reactions = reactions,
                isSelf = isSelf,
                palette = palette,
                onReact = onReact,
                modifier = Modifier.weight(1f, fill = false).padding(end = 8.dp),
            )
            Box(modifier = Modifier.padding(bottom = 2.dp)) {
                MessageMetaRow(timeText, isSelf, deliveryState, palette, onImage = false)
            }
        }
    }
}

@Composable
internal fun MessageTextWithMeta(
    text: String,
    mentionNames: List<String>,
    style: TextStyle,
    color: Color,
    timeText: String,
    isSelf: Boolean,
    deliveryState: FfiDeliveryState,
    palette: DshPalette,
    modifier: Modifier = Modifier,
) {
    val styledText = remember(text, mentionNames, palette.primary) {
        messageWithMentions(text, mentionNames, palette.primary)
    }
    val textMeasurer = rememberTextMeasurer()
    val density = LocalDensity.current
    val gapPx = with(density) { 8.dp.roundToPx() }
    val vGapPx = with(density) { 2.dp.roundToPx() }
    val measurePolicy = remember(text, styledText, style, gapPx, vGapPx, textMeasurer) {
        object : MeasurePolicy {
            override fun MeasureScope.measure(
                measurables: List<Measurable>,
                constraints: Constraints,
            ): MeasureResult {
                val maxW = if (constraints.hasBoundedWidth) constraints.maxWidth.coerceAtLeast(1) else Int.MAX_VALUE
                val loose = Constraints(minWidth = 0, maxWidth = if (maxW == Int.MAX_VALUE) Constraints.Infinity else maxW)
                val textPlaceable = measurables[0].measure(loose)
                val metaPlaceable = measurables[1].measure(loose)
                if (metaPlaceable.width == 0 && metaPlaceable.height == 0) {
                    val w = textPlaceable.width.coerceAtLeast(constraints.minWidth)
                    return layout(w, textPlaceable.height) { textPlaceable.placeRelative(0, 0) }
                }
                val layoutResult = textMeasurer.measure(
                    text = styledText,
                    style = style,
                    constraints = Constraints(maxWidth = if (maxW == Int.MAX_VALUE) Constraints.Infinity else maxW),
                )
                val lastLine = (layoutResult.lineCount - 1).coerceAtLeast(0)
                val lastLineW = ceil(layoutResult.getLineRight(lastLine) - layoutResult.getLineLeft(lastLine)).toInt()
                val fitsInline = maxW == Int.MAX_VALUE || lastLineW + gapPx + metaPlaceable.width <= maxW
                return if (fitsInline) {
                    val contentW = maxOf(textPlaceable.width, lastLineW + gapPx + metaPlaceable.width)
                    val w = if (maxW == Int.MAX_VALUE) maxOf(contentW, constraints.minWidth) else contentW.coerceIn(constraints.minWidth, maxW)
                    val h = maxOf(textPlaceable.height, metaPlaceable.height)
                    layout(w, h) {
                        textPlaceable.placeRelative(0, 0)
                        metaPlaceable.placeRelative(w - metaPlaceable.width, (h - metaPlaceable.height).coerceAtLeast(0))
                    }
                } else {
                    val contentW = maxOf(textPlaceable.width, metaPlaceable.width)
                    val w = contentW.coerceIn(constraints.minWidth, maxW)
                    val h = textPlaceable.height + vGapPx + metaPlaceable.height
                    layout(w, h) {
                        textPlaceable.placeRelative(0, 0)
                        metaPlaceable.placeRelative(w - metaPlaceable.width, textPlaceable.height + vGapPx)
                    }
                }
            }

            override fun IntrinsicMeasureScope.minIntrinsicWidth(
                measurables: List<IntrinsicMeasurable>,
                height: Int,
            ): Int = maxOf(measurables[0].minIntrinsicWidth(height), measurables[1].minIntrinsicWidth(height))

            override fun IntrinsicMeasureScope.maxIntrinsicWidth(
                measurables: List<IntrinsicMeasurable>,
                height: Int,
            ): Int {
                val m = measurables[1].maxIntrinsicWidth(height)
                val t = measurables[0].maxIntrinsicWidth(height)
                if (m == 0) return t
                if (!text.contains('\n')) return t + gapPx + m
                val lr = textMeasurer.measure(text = styledText, style = style)
                val last = ceil(lr.getLineRight((lr.lineCount - 1).coerceAtLeast(0))).toInt()
                return maxOf(t, last + gapPx + m)
            }
        }
    }
    Layout(
        modifier = modifier,
        content = {
            Text(text = styledText, style = style, color = color)
            Box(modifier = Modifier.padding(bottom = 1.dp)) {
                MessageMetaRow(timeText, isSelf, deliveryState, palette, onImage = false)
            }
        },
        measurePolicy = measurePolicy,
    )
}

internal const val CLIP_COLLAPSE_LINES = 8
internal const val CLIP_COLLAPSE_CHARS = 260


@Composable
internal fun StructuredCardIconTile(
    icon: ImageVector,
    isSelf: Boolean,
    palette: DshPalette,
) {
    val bg = if (isSelf && !palette.isDark) Color.White.copy(alpha = 0.62f) else palette.tintSoft
    Box(
        modifier = Modifier
            .size(36.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(bg),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = palette.primary,
            modifier = Modifier.size(18.dp),
        )
    }
}

@Composable
internal fun StructuredCardActionButton(
    label: String,
    icon: ImageVector,
    contentColor: Color,
    onClick: (() -> Unit)? = null,
) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(7.dp))
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = 6.dp, vertical = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = contentColor,
            modifier = Modifier.size(13.dp),
        )
        Text(
            text = label,
            fontSize = 12.sp,
            lineHeight = 16.sp,
            fontWeight = FontWeight.Medium,
            color = contentColor,
            maxLines = 1,
            softWrap = false,
        )
    }
}

@Composable
internal fun StructuredCardFooter(
    reactions: List<String>,
    timeText: String,
    isSelf: Boolean,
    deliveryState: FfiDeliveryState,
    palette: DshPalette,
    onReact: ((String) -> Unit)?,
    actionContent: @Composable () -> Unit,
) {
    if (reactions.isNotEmpty()) {
        ReactionsRow(
            reactions = reactions,
            isSelf = isSelf,
            palette = palette,
            onReact = onReact,
            modifier = Modifier.fillMaxWidth(),
        )
    }
    val dividerColor = if (isSelf && !palette.isDark) {
        palette.primary.copy(alpha = 0.12f)
    } else {
        palette.outlineVariant
    }
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(0.5.dp)
                .background(dividerColor),
        )
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Box(modifier = Modifier.weight(1f, fill = false)) {
                actionContent()
            }
            MessageMetaRow(timeText, isSelf, deliveryState, palette, onImage = false)
        }
    }
}

@Composable
internal fun ReplyQuoteStrip(
    senderLabel: String?,
    senderId: ByteArray?,
    snippet: String,
    imagePath: String?,
    isSelf: Boolean,
    insideBubble: Boolean,
    maxWidth: Dp,
    palette: DshPalette,
    isGroup: Boolean = false,
    isSelfSender: Boolean = false,
) {
    val sender = senderLabel?.trim()?.takeIf { it.isNotEmpty() }
    val accent = senderNameColor(senderId, palette, isGroup = isGroup, isSelfSender = isSelfSender)
    val thumb = imagePath?.let { rememberChatImage(it, thumbnail = true) }
    val quoteBg = when {
        palette.isDark && isSelf && insideBubble -> palette.surface.copy(alpha = 0.55f)
        palette.isDark -> palette.surfaceHigh.copy(alpha = 0.68f)
        isSelf && insideBubble -> palette.surfaceHigh.copy(alpha = 0.76f)
        insideBubble -> lerp(palette.bgTop, palette.surfaceHigh, 0.35f)
        else -> palette.surfaceHigh.copy(alpha = 0.92f)
    }
    Row(
        modifier = Modifier
            .then(if (insideBubble) Modifier.fillMaxWidth() else Modifier.widthIn(max = maxWidth))
            .clip(RoundedCornerShape(6.dp))
            .background(quoteBg)
            .padding(horizontal = 8.dp, vertical = 5.dp),
        horizontalArrangement = Arrangement.spacedBy(7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .width(2.5.dp)
                .height(if (sender != null) 30.dp else 16.dp)
                .clip(CircleShape)
                .background(accent),
        )
        if (thumb != null) {
            Image(
                bitmap = thumb,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.size(28.dp).clip(RoundedCornerShape(4.dp)),
            )
        }
        Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
            if (sender != null) {
                Text(
                    text = sender,
                    fontSize = 11.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = accent,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Text(
                text = snippet,
                style = MaterialTheme.typography.bodySmall,
                color = palette.onSurface.copy(alpha = 0.84f),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
