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
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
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
fun GlassFilterChip(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    badgeCount: Int = 0,
    modifier: Modifier = Modifier,
) {
    val palette = LocalBlinkPalette.current
    val bg by animateColorAsState(
        targetValue = if (selected) palette.primary else palette.controlTrack,
        label = "chip_bg",
    )
    val fg by animateColorAsState(
        targetValue = if (selected) palette.onPrimary else palette.onSurfaceVariant,
        label = "chip_fg",
    )

    Row(
        modifier = modifier
            .clip(CircleShape)
            .background(bg)
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Text(
            text = label,
            fontSize = 12.5.sp,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
            color = fg,
            maxLines = 1,
        )
        if (badgeCount > 0) {
            CountBadge(
                count = badgeCount,
                containerColor = if (selected) palette.onPrimary.copy(alpha = 0.22f) else palette.tintSoft,
                contentColor = if (selected) palette.onPrimary else palette.primary,
                size = 17.dp,
                fontSize = 10.5.sp,
            )
        }
    }
}

/**
 * Circular numeric badge for single digits (`1`..`9`) expanding into a balanced pill for `10`..`99+`.
 */
@Suppress("DEPRECATION")
@Composable
fun CountBadge(
    count: Int,
    containerColor: Color,
    contentColor: Color,
    size: Dp = 18.dp,
    fontSize: TextUnit = 10.sp,
    modifier: Modifier = Modifier,
) {
    if (count <= 0) return
    val label = formatBadgeCount(count)
    val horizontalPadding = when {
        label.length <= 1 -> 0.dp
        size >= 20.dp -> 6.dp
        else -> 4.dp
    }
    Box(
        modifier = modifier
            .height(size)
            .defaultMinSize(minWidth = size, minHeight = size)
            .clip(CircleShape)
            .background(containerColor)
            .padding(horizontal = horizontalPadding),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = contentColor,
            maxLines = 1,
            softWrap = false,
            textAlign = TextAlign.Center,
            style = TextStyle(
                fontSize = fontSize,
                lineHeight = fontSize,
                fontWeight = FontWeight.Bold,
                fontFeatureSettings = "tnum",
                platformStyle = PlatformTextStyle(includeFontPadding = false),
                lineHeightStyle = LineHeightStyle(
                    alignment = LineHeightStyle.Alignment.Center,
                    trim = LineHeightStyle.Trim.Both,
                ),
            ),
        )
    }
}

@Immutable
data class NavBarItemSpec(
    val id: String,
    val label: String,
    val icon: ImageVector,
    val badgeCount: Int = 0,
    val showDot: Boolean = false,
    val dotContentDescription: String? = null,
)

/**
 * Floating frosted glass pill bottom navigation bar with a draw-phase sliding active indicator.
 */
@Composable
fun FloatingGlassNavBar(
    items: List<NavBarItemSpec>,
    selectedId: String,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (items.isEmpty()) return
    val palette = LocalBlinkPalette.current
    val pillColor = remember(palette) { palette.tintSoft }
    val selectedIndex = items.indexOfFirst { it.id == selectedId }.coerceAtLeast(0)
    val animatedIndex = animateFloatAsState(
        targetValue = selectedIndex.toFloat(),
        animationSpec = spring(
            dampingRatio = Spring.DampingRatioNoBouncy,
            stiffness = Spring.StiffnessMediumLow,
        ),
        label = "nav_pill_index",
    )

    val backdropFade = remember(palette) {
        Brush.verticalGradient(
            0.0f to Color.Transparent,
            0.38f to palette.bgBottom.copy(alpha = if (palette.isDark) 0.88f else 0.90f),
            1.0f to palette.bgBottom.copy(alpha = 0.98f),
        )
    }

    Box(
        modifier = modifier
            .fillMaxWidth()
            .background(backdropFade)
            .navigationBarsPadding()
            .padding(horizontal = 18.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        BoxWithConstraints(
            modifier = Modifier
                .fillMaxWidth()
                .graphicsLayer {}
                .shadow(
                    elevation = if (palette.isDark) 14.dp else 10.dp,
                    shape = CircleShape,
                    ambientColor = palette.glassShadow,
                    spotColor = palette.glassShadow,
                )
                .clip(CircleShape)
                .background(palette.floatingNavBarBrush())
                .border(0.75.dp, palette.glassBorder, CircleShape)
                .padding(horizontal = 6.dp, vertical = 5.dp)
                .height(50.dp),
        ) {
            val slotWidth = maxWidth / items.size
            Box(
                modifier = Modifier
                    .width(slotWidth)
                    .fillMaxHeight()
                    .graphicsLayer {
                        translationX = animatedIndex.value * size.width
                    }
                    .background(pillColor, CircleShape),
            )
            Row(
                modifier = Modifier.fillMaxSize(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                items.forEach { item ->
                    key(item.id) {
                        FloatingNavBarItem(
                            item = item,
                            isSelected = item.id == selectedId,
                            palette = palette,
                            onSelect = onSelect,
                            modifier = Modifier.weight(1f).fillMaxHeight(),
                        )
                    }
                }
            }
        }
    }
}

@Suppress("DEPRECATION")
@Composable
private fun FloatingNavBarItem(
    item: NavBarItemSpec,
    isSelected: Boolean,
    palette: DshPalette,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val interactionSource = remember { MutableInteractionSource() }
    val tint by animateColorAsState(
        targetValue = if (isSelected) palette.primary else palette.onSurfaceVariant,
        animationSpec = tween(durationMillis = 160),
        label = "nav_tint",
    )
    Column(
        modifier = modifier
            .clip(CircleShape)
            .clickable(
                interactionSource = interactionSource,
                indication = null,
                role = Role.Tab,
                onClick = { if (!isSelected) onSelect(item.id) },
            ),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
    ) {
        Box {
            Icon(
                imageVector = item.icon,
                contentDescription = item.label,
                tint = tint,
                modifier = Modifier.size(20.dp),
            )
            if (item.badgeCount > 0) {
                CountBadge(
                    count = item.badgeCount,
                    containerColor = palette.primary,
                    contentColor = palette.onPrimary,
                    size = 16.dp,
                    fontSize = 10.5.sp,
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .offset(x = 8.dp, y = (-5).dp),
                )
            } else if (item.showDot) {
                Box(
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .offset(x = 4.dp, y = (-2).dp)
                        .size(7.dp)
                        .clip(CircleShape)
                        .background(palette.primary)
                        .then(
                            if (item.dotContentDescription != null) {
                                Modifier.semantics { contentDescription = item.dotContentDescription }
                            } else {
                                Modifier
                            },
                        ),
                )
            }
        }
        Text(
            text = item.label,
            color = tint,
            maxLines = 1,
            softWrap = false,
            style = TextStyle(
                fontSize = 10.sp,
                lineHeight = 12.sp,
                fontWeight = FontWeight.Medium,
                platformStyle = PlatformTextStyle(includeFontPadding = false),
                lineHeightStyle = LineHeightStyle(
                    alignment = LineHeightStyle.Alignment.Center,
                    trim = LineHeightStyle.Trim.Both,
                ),
            ),
        )
    }
}

/**
 * Semantic trust/status badge pill matching PC `blink-app` badges.
 */
@Composable
fun StatusBadgePill(
    text: String,
    containerColor: Color,
    contentColor: Color,
    icon: ImageVector? = null,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .clip(CircleShape)
            .background(containerColor)
            .padding(horizontal = 8.dp, vertical = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = contentColor,
                modifier = Modifier.size(12.dp),
            )
        }
        Text(
            text = text,
            fontSize = 10.5.sp,
            fontWeight = FontWeight.Medium,
            color = contentColor,
            maxLines = 1,
        )
    }
}

/**
 * Multi-line semantic warning notice banner for long guidance such as backup restart prompts.
 */
@Composable
fun WarningNoticeBanner(
    text: String,
    modifier: Modifier = Modifier,
) {
    val palette = LocalBlinkPalette.current
    val shape = RoundedCornerShape(14.dp)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(shape)
            .background(palette.warning.copy(alpha = 0.14f))
            .border(0.5.dp, palette.warning.copy(alpha = 0.35f), shape)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        verticalAlignment = Alignment.Top,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Icon(
            imageVector = BlinkIcons.CircleAlert,
            contentDescription = null,
            tint = palette.warning,
            modifier = Modifier
                .padding(top = 1.dp)
                .size(16.dp),
        )
        Text(
            text = text,
            style = MaterialTheme.typography.bodySmall,
            color = palette.onSurface,
            modifier = Modifier.weight(1f),
        )
    }
}

/**
 * Soft hairline border that stays visible in light mode (where [DshPalette.glassBorder] is transparent).
 */
internal fun DshPalette.subtleBorder(): Color = if (isDark) glassBorder else outlineVariant

/**
 * Unified floating elevated segmented control used across Settings, Quick Drop, etc.
 */
