package dev.blinkim.android.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.formatBadgeCount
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
    val glowPrimary = remember(palette) { palette.primaryContainer.copy(alpha = if (palette.isDark) 0.24f else 0.50f) }
    val glowSecondary = remember(palette) { palette.primary.copy(alpha = if (palette.isDark) 0.10f else 0.08f) }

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
 * Frosted glass card matching PC `glass_gradient()` + `1.dp glass_border` + subtle shadow.
 */
@Composable
fun GlassCard(
    modifier: Modifier = Modifier,
    cornerRadius: Dp = 16.dp,
    onClick: (() -> Unit)? = null,
    contentPadding: Dp = 14.dp,
    content: @Composable ColumnScope.() -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val shape = RoundedCornerShape(cornerRadius)
    val clickableMod = if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier

    Column(
        modifier = modifier
            .shadow(
                elevation = if (palette.isDark) 8.dp else 4.dp,
                shape = shape,
                ambientColor = palette.glassShadow,
                spotColor = palette.glassShadow,
            )
            .clip(shape)
            .background(palette.glassBrush())
            .border(1.dp, palette.glassBorder, shape)
            .then(clickableMod)
            .padding(contentPadding),
        content = content,
    )
}

/**
 * 32dp circular self-avatar with 10dp green online dot and glass border ring (from reference `_1`–`_5`).
 */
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
        Box(
            modifier = Modifier
                .align(Alignment.BottomEnd)
                .offset(x = 1.dp, y = 1.dp)
                .size(10.dp)
                .clip(CircleShape)
                .background(palette.glassTop)
                .padding(1.5.dp)
                .clip(CircleShape)
                .background(palette.success),
        )
    }
}

/**
 * Sticky top frosted glass header matching mobile reference screens `_1`, `_2`, `_3`, `_5`.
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
    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(palette.glassBarBrush())
            .statusBarsPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier.weight(1f),
            ) {
                SelfAvatarBadge(size = 32.dp)
                Text(
                    text = title,
                    style = MaterialTheme.typography.headlineSmall,
                    color = palette.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (!badgeText.isNullOrBlank()) {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(palette.surfaceContainer.copy(alpha = 0.85f))
                            .border(0.5.dp, palette.outlineVariant, CircleShape)
                            .padding(horizontal = 8.dp, vertical = 3.dp),
                    ) {
                        Text(
                            text = badgeText,
                            fontSize = 10.5.sp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.Medium,
                            color = palette.onSurfaceVariant,
                            maxLines = 1,
                        )
                    }
                }
            }

            if (actionIcon != null && onActionClick != null) {
                Box(
                    modifier = Modifier
                        .size(36.dp)
                        .clip(CircleShape)
                        .background(palette.primaryContainer.copy(alpha = 0.85f))
                        .border(0.5.dp, palette.glassBorder, CircleShape)
                        .clickable(onClick = onActionClick),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = actionIcon,
                        contentDescription = actionContentDescription,
                        tint = palette.primary,
                        modifier = Modifier.size(19.dp),
                    )
                }
            }
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(0.5.dp)
                .background(palette.outlineVariant),
        )
    }
}

/**
 * Pill-shaped frosted glass search bar (matching `_2`, `_3`, `_5`).
 */
@Composable
fun GlassSearchBar(
    query: String,
    onQueryChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
) {
    val palette = LocalBlinkPalette.current
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(42.dp)
            .clip(CircleShape)
            .background(palette.glassBrush(alpha = if (palette.isDark) 0.78f else 0.84f))
            .border(1.dp, palette.glassBorder, CircleShape)
            .padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = Icons.Rounded.Search,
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
            IconButton(
                onClick = { onQueryChange("") },
                modifier = Modifier.size(24.dp),
            ) {
                Icon(
                    imageVector = Icons.Rounded.Close,
                    contentDescription = null,
                    tint = palette.onSurfaceVariant,
                    modifier = Modifier.size(16.dp),
                )
            }
        }
    }
}

/**
 * Compact pill filter chip (matching `_2`, `_5`).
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
        targetValue = if (selected) palette.primary else palette.glassTop.copy(alpha = if (palette.isDark) 0.75f else 0.85f),
        label = "chip_bg",
    )
    val fg by animateColorAsState(
        targetValue = if (selected) palette.onPrimary else palette.onSurfaceVariant,
        label = "chip_fg",
    )
    val border = if (selected) palette.primary else palette.glassBorder

    Row(
        modifier = modifier
            .clip(CircleShape)
            .background(bg)
            .border(1.dp, border, CircleShape)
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
                containerColor = if (selected) palette.onPrimary.copy(alpha = 0.22f) else palette.primaryContainer,
                contentColor = if (selected) palette.onPrimary else palette.onPrimaryContainer,
                size = 17.dp,
                fontSize = 10.sp,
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
    val horizontalPadding = if (label.length <= 1) 0.dp else 4.dp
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
    val pillColor = remember(palette) { palette.primaryContainer.copy(alpha = 0.96f) }
    val selectedIndex = items.indexOfFirst { it.id == selectedId }.coerceAtLeast(0)
    val animatedIndex = animateFloatAsState(
        targetValue = selectedIndex.toFloat(),
        animationSpec = spring(
            dampingRatio = Spring.DampingRatioNoBouncy,
            stiffness = Spring.StiffnessMediumLow,
        ),
        label = "nav_pill_index",
    )

    Box(
        modifier = modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .padding(horizontal = 16.dp, vertical = 10.dp),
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
                .border(1.dp, palette.glassBorder, CircleShape)
                .padding(horizontal = 6.dp, vertical = 5.dp)
                .height(48.dp),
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
                    fontSize = 9.5.sp,
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .offset(x = 8.dp, y = (-5).dp),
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
