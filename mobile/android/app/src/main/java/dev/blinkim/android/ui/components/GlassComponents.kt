package dev.blinkim.android.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import dev.blinkim.android.formatBadgeCount
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.DshPalette
import dev.blinkim.android.ui.theme.LocalBlinkPalette

/**
 * Full-screen PC-aligned ambient mist backdrop (`160° bg_top -> bg_bottom` + subtle radial mist glow).
 */
@Composable
fun MistGlassBackdrop(
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val glowPrimary = remember(palette) { palette.primaryContainer.copy(alpha = if (palette.isDark) 0.24f else 0.08f) }
    val glowSecondary = remember(palette) { palette.primary.copy(alpha = if (palette.isDark) 0.10f else 0.015f) }

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(palette.backdropBrush())
            .drawWithCache {
                val primaryCenter = Offset(size.width * 0.12f, size.height * 0.08f)
                val primaryRadius = (size.width * 0.85f).coerceAtLeast(1f)
                val secondaryCenter = Offset(size.width * 0.88f, size.height * 0.78f)
                val secondaryRadius = (size.width * 0.75f).coerceAtLeast(1f)
                val primaryBrush = Brush.radialGradient(
                    colors = listOf(glowPrimary, Color.Transparent),
                    center = primaryCenter,
                    radius = primaryRadius,
                )
                val secondaryBrush = Brush.radialGradient(
                    colors = listOf(glowSecondary, Color.Transparent),
                    center = secondaryCenter,
                    radius = secondaryRadius,
                )
                onDrawBehind {
                    drawCircle(brush = primaryBrush, radius = primaryRadius, center = primaryCenter)
                    drawCircle(brush = secondaryBrush, radius = secondaryRadius, center = secondaryCenter)
                }
            },
        content = content,
    )
}

/**
 * Shared card with a subtle shadow and a dark-mode outline.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun GlassCard(
    modifier: Modifier = Modifier,
    cornerRadius: Dp = 18.dp,
    onClick: (() -> Unit)? = null,
    onLongClick: (() -> Unit)? = null,
    contentPadding: Dp = 16.dp,
    content: @Composable ColumnScope.() -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val shape = RoundedCornerShape(cornerRadius)
    val clickableMod = when {
        onLongClick != null -> Modifier.combinedClickable(onClick = onClick ?: {}, onLongClick = onLongClick)
        onClick != null -> Modifier.clickable(onClick = onClick)
        else -> Modifier
    }

    Column(
        modifier = modifier
            .shadow(
                elevation = if (palette.isDark) 10.dp else 7.dp,
                shape = shape,
                ambientColor = palette.glassShadow,
                spotColor = palette.glassShadow,
            )
            .clip(shape)
            .background(palette.glassBrush())
            .border(0.75.dp, palette.glassBorder, shape)
            .then(clickableMod)
            .padding(contentPadding),
        content = content,
    )
}

@Composable
internal fun BoxScope.PresenceDot(size: Dp, online: Boolean = true) {
    val palette = LocalBlinkPalette.current
    Box(
        Modifier
            .align(Alignment.BottomEnd)
            .size(size)
            .background(if (online) palette.success else palette.onSurfaceVariant.copy(alpha = 0.4f), CircleShape),
    )
}

@Composable
fun SelfAvatarBadge(
    size: Dp = 32.dp,
    modifier: Modifier = Modifier,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    Box(modifier = modifier.size(size)) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .clip(CircleShape)
                .background(palette.primary),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = strings.selfAvatar,
                color = palette.onPrimary,
                fontSize = 11.5.sp,
                fontWeight = FontWeight.SemiBold,
            )
        }
        PresenceDot(8.dp)
    }
}

/**
 * Borderless top header sitting directly on the continuous mist backdrop (iOS style).
 */
@Composable
fun GlassHeader(
    title: String,
    badgeText: String? = null,
    actionIcon: ImageVector? = null,
    actionContentDescription: String? = null,
    onActionClick: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val palette = LocalBlinkPalette.current
    Row(
        modifier = modifier
            .fillMaxWidth()
            .statusBarsPadding()
            .padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            modifier = Modifier.weight(1f),
        ) {
            SelfAvatarBadge(size = 34.dp)
            Text(
                text = title,
                fontSize = 20.sp,
                fontWeight = FontWeight.Bold,
                letterSpacing = (-0.3).sp,
                color = palette.onSurface,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            if (!badgeText.isNullOrBlank()) {
                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(palette.controlTrack)
                        .padding(horizontal = 9.dp, vertical = 3.dp),
                ) {
                    Text(
                        text = badgeText,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Medium,
                        style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                        color = palette.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }

        if (actionIcon != null && onActionClick != null) {
            GlassCircleIconButton(
                onClick = onActionClick,
                icon = actionIcon,
                contentDescription = actionContentDescription,
                size = 36.dp,
                iconSize = 18.dp,
                containerColor = palette.surfaceHigh.copy(alpha = if (palette.isDark) 0.92f else 0.98f),
                contentColor = palette.primary,
                borderColor = palette.outlineVariant,
            )
        }
    }
}

/**
 * Search field shared by chats, devices and clipboard.
 */
@Composable
fun GlassSearchBar(
    query: String,
    onQueryChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val searchShape = RoundedCornerShape(14.dp)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(42.dp)
            .clip(searchShape)
            .background(palette.controlTrack)
            .border(0.5.dp, palette.outlineVariant, searchShape)
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = BlinkIcons.Search,
            contentDescription = null,
            tint = palette.onSurfaceVariant,
            modifier = Modifier.size(18.dp),
        )
        Spacer(Modifier.width(8.dp))
        Box(modifier = Modifier.weight(1f)) {
            if (query.isEmpty()) {
                Text(
                    text = placeholder,
                    style = MaterialTheme.typography.bodyMedium,
                    color = palette.onSurfaceVariant.copy(alpha = 0.75f),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            BasicTextField(
                value = query,
                onValueChange = onQueryChange,
                singleLine = true,
                textStyle = MaterialTheme.typography.bodyMedium.copy(color = palette.onSurface),
                cursorBrush = SolidColor(palette.primary),
                modifier = Modifier.fillMaxWidth(),
            )
        }
        if (query.isNotEmpty()) {
            GlassCircleIconButton(
                onClick = { onQueryChange("") },
                icon = BlinkIcons.X,
                contentDescription = strings.actionClear,
                size = 24.dp,
                iconSize = 14.dp,
                containerColor = Color.Transparent,
                contentColor = palette.onSurfaceVariant,
                borderColor = Color.Transparent,
            )
        }
    }
}

/**
 * Compact pill filter chip (matching `_2`, `_5`).
 */
