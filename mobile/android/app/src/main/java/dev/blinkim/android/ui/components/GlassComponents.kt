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
    cornerRadius: Dp = 16.dp,
    onClick: (() -> Unit)? = null,
    onLongClick: (() -> Unit)? = null,
    contentPadding: Dp = 14.dp,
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
                elevation = if (palette.isDark) 8.dp else 5.dp,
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
                GlassCircleIconButton(
                    onClick = onActionClick,
                    icon = actionIcon,
                    contentDescription = actionContentDescription,
                    size = 36.dp,
                    iconSize = 19.dp,
                    containerColor = palette.primaryContainer.copy(alpha = 0.85f),
                    contentColor = palette.primary,
                )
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
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(42.dp)
            .clip(CircleShape)
            .background(palette.surfaceContainer)
            .border(1.dp, palette.glassBorder, CircleShape)
            .padding(horizontal = 14.dp),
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
                contentDescription = null,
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
        targetValue = if (selected) palette.primary else palette.surfaceContainer,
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
            .background(
                Brush.verticalGradient(
                    0.0f to Color.Transparent,
                    0.45f to palette.bgBottom.copy(alpha = 0.78f),
                    1.0f to palette.bgBottom.copy(alpha = 0.98f),
                )
            )
            .navigationBarsPadding()
            .padding(horizontal = 16.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        BoxWithConstraints(
            modifier = Modifier
                .fillMaxWidth()
                .graphicsLayer {}
                .shadow(
                    elevation = if (palette.isDark) 14.dp else 6.dp,
                    shape = CircleShape,
                    ambientColor = palette.glassShadow,
                    spotColor = palette.glassShadow,
                )
                .clip(CircleShape)
                .background(palette.surfaceHigh.copy(alpha = 0.97f))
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

/**
 * Soft hairline border that stays visible in light mode (where [DshPalette.glassBorder] is transparent).
 */
internal fun DshPalette.subtleBorder(): Color = if (isDark) glassBorder else outlineVariant

/**
 * Unified floating elevated segmented control used across Settings, Quick Drop, etc.
 */
data class BlinkSegmentedOption<T>(
    val value: T,
    val label: String,
    val icon: ImageVector? = null,
)

@Composable
fun <T> BlinkSegmentedControl(
    options: List<BlinkSegmentedOption<T>>,
    selected: T,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    cornerRadius: Dp = 14.dp,
) {
    val palette = LocalBlinkPalette.current
    val trackShape = RoundedCornerShape(cornerRadius)
    val itemShape = RoundedCornerShape((cornerRadius - 3.dp).coerceAtLeast(8.dp))
    val activeBg = if (palette.isDark) palette.surfaceHigh else Color.White

    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(trackShape)
            .background(palette.controlTrack)
            .border(0.5.dp, palette.outlineVariant, trackShape)
            .padding(3.dp),
        horizontalArrangement = Arrangement.spacedBy(3.dp),
    ) {
        options.forEach { opt ->
            val active = opt.value == selected
            Row(
                modifier = Modifier
                    .weight(1f)
                    .clip(itemShape)
                    .then(
                        if (active) {
                            Modifier
                                .background(activeBg)
                                .border(0.5.dp, palette.outlineVariant, itemShape)
                        } else {
                            Modifier
                        },
                    )
                    .clickable { onSelect(opt.value) }
                    .padding(horizontal = 6.dp, vertical = 9.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.Center,
            ) {
                if (opt.icon != null) {
                    Icon(
                        imageVector = opt.icon,
                        contentDescription = null,
                        tint = if (active) palette.primary else palette.onSurfaceVariant,
                        modifier = Modifier.size(14.dp),
                    )
                    Spacer(Modifier.width(4.dp))
                }
                Text(
                    text = opt.label,
                    color = if (active) palette.primary else palette.onSurfaceVariant,
                    fontSize = 12.sp,
                    fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                    maxLines = 1,
                    softWrap = false,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/**
 * Maps a peer OS string to a matching BlinkIM vector glyph.
 */
fun deviceOsIcon(osName: String): ImageVector {
    val os = osName.lowercase()
    return when {
        os.contains("mac") || os.contains("darwin") -> BlinkIcons.Laptop
        os.contains("android") || os.contains("ios") -> BlinkIcons.Smartphone
        os.contains("win") || os.contains("linux") -> BlinkIcons.Monitor
        else -> BlinkIcons.MonitorSmartphone
    }
}

/**
 * Exact-size circular icon button that avoids Material 3 IconButton's 48dp minimum-size layout bleed.
 */
@Composable
fun GlassCircleIconButton(
    onClick: () -> Unit,
    icon: ImageVector,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    size: Dp = 36.dp,
    iconSize: Dp = 18.dp,
    enabled: Boolean = true,
    containerColor: Color = LocalBlinkPalette.current.surfaceContainer.copy(alpha = 0.85f),
    contentColor: Color = LocalBlinkPalette.current.onSurface,
    borderColor: Color = LocalBlinkPalette.current.subtleBorder(),
) {
    val borderMod = if (borderColor.alpha > 0f) {
        Modifier.border(0.5.dp, borderColor, CircleShape)
    } else {
        Modifier
    }
    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .background(containerColor)
            .then(borderMod)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = contentDescription,
            tint = contentColor,
            modifier = Modifier.size(iconSize),
        )
    }
}

/**
 * Circular device/entity icon badge shared across dialogs and pickers.
 */
@Composable
fun DeviceIconBadge(
    icon: ImageVector,
    modifier: Modifier = Modifier,
    size: Dp = 34.dp,
    iconSize: Dp = 17.dp,
    containerColor: Color = LocalBlinkPalette.current.surfaceContainer,
    contentColor: Color = LocalBlinkPalette.current.onSurfaceVariant,
) {
    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .background(containerColor),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = contentColor,
            modifier = Modifier.size(iconSize),
        )
    }
}

/**
 * Compact themed selection checkmark for rows using `Modifier.toggleable`.
 */
@Composable
fun SelectionCheckIndicator(
    checked: Boolean,
    modifier: Modifier = Modifier,
) {
    val palette = LocalBlinkPalette.current
    val shape = RoundedCornerShape(6.dp)
    val bg by animateColorAsState(
        targetValue = if (checked) palette.primary else Color.Transparent,
        label = "select_check_bg",
    )
    val border by animateColorAsState(
        targetValue = if (checked) palette.primary else palette.onSurfaceVariant.copy(alpha = 0.38f),
        label = "select_check_border",
    )
    Box(
        modifier = modifier
            .size(20.dp)
            .clip(shape)
            .background(bg)
            .border(1.5.dp, border, shape),
        contentAlignment = Alignment.Center,
    ) {
        if (checked) {
            Icon(
                imageVector = BlinkIcons.Check,
                contentDescription = null,
                tint = palette.onPrimary,
                modifier = Modifier.size(13.dp),
            )
        }
    }
}

/**
 * Dsh-styled text field aligned with [GlassSearchBar] with non-wrapping single-line placeholder.
 */
@Composable
fun GlassTextField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    leadingIcon: ImageVector? = null,
    containerColor: Color = LocalBlinkPalette.current.surfaceContainer,
    textStyle: TextStyle = MaterialTheme.typography.bodyMedium,
    singleLine: Boolean = true,
    minLines: Int = 1,
    maxLines: Int = if (singleLine) 1 else Int.MAX_VALUE,
    visualTransformation: VisualTransformation = VisualTransformation.None,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
) {
    val palette = LocalBlinkPalette.current
    val interactionSource = remember { MutableInteractionSource() }
    val focused by interactionSource.collectIsFocusedAsState()
    val borderColor by animateColorAsState(
        targetValue = if (focused) palette.primary else palette.subtleBorder(),
        label = "glass_field_border",
    )
    val iconTint by animateColorAsState(
        targetValue = if (focused) palette.primary else palette.onSurfaceVariant.copy(alpha = 0.8f),
        label = "glass_field_icon",
    )
    val shape = RoundedCornerShape(12.dp)

    Row(
        modifier = modifier
            .fillMaxWidth()
            .then(if (singleLine) Modifier.height(44.dp) else Modifier.defaultMinSize(minHeight = 44.dp))
            .clip(shape)
            .background(containerColor)
            .border(if (focused) 1.25.dp else 0.75.dp, borderColor, shape)
            .padding(horizontal = 12.dp, vertical = if (singleLine) 0.dp else 10.dp),
        verticalAlignment = if (singleLine) Alignment.CenterVertically else Alignment.Top,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (leadingIcon != null) {
            Icon(
                imageVector = leadingIcon,
                contentDescription = null,
                tint = iconTint,
                modifier = Modifier.size(16.dp),
            )
        }
        Box(
            modifier = Modifier.weight(1f),
            contentAlignment = if (singleLine) Alignment.CenterStart else Alignment.TopStart,
        ) {
            if (value.isEmpty()) {
                Text(
                    text = placeholder,
                    style = textStyle,
                    color = palette.onSurfaceVariant.copy(alpha = 0.65f),
                    maxLines = if (singleLine) 1 else maxLines,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            BasicTextField(
                value = value,
                onValueChange = onValueChange,
                singleLine = singleLine,
                minLines = minLines,
                maxLines = maxLines,
                visualTransformation = visualTransformation,
                interactionSource = interactionSource,
                textStyle = textStyle.copy(color = palette.onSurface),
                cursorBrush = SolidColor(palette.primary),
                keyboardOptions = keyboardOptions,
                keyboardActions = keyboardActions,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

/**
 * Soft grouped panel used inside [GlassDialog] to separate sections and member lists.
 */
@Composable
fun GlassDialogSection(
    modifier: Modifier = Modifier,
    cornerRadius: Dp = 16.dp,
    contentPadding: PaddingValues = PaddingValues(12.dp),
    verticalArrangement: Arrangement.Vertical = Arrangement.Top,
    content: @Composable ColumnScope.() -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val shape = RoundedCornerShape(cornerRadius)
    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(shape)
            .background(palette.surfaceLow)
            .border(0.75.dp, palette.subtleBorder(), shape)
            .padding(contentPadding),
        verticalArrangement = verticalArrangement,
        content = content,
    )
}

/**
 * Unified Dsh-themed modal dialog with balanced width, optional close button, and compact footer.
 */
@Composable
fun GlassDialog(
    onDismissRequest: () -> Unit,
    title: String,
    modifier: Modifier = Modifier,
    subtitle: (@Composable () -> Unit)? = null,
    showCloseButton: Boolean = false,
    footer: (@Composable RowScope.() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val shape = RoundedCornerShape(24.dp)

    Dialog(
        onDismissRequest = onDismissRequest,
        properties = DialogProperties(
            usePlatformDefaultWidth = false,
            decorFitsSystemWindows = false,
        ),
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .systemBarsPadding()
                .imePadding(),
            contentAlignment = Alignment.Center,
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .pointerInput(onDismissRequest) {
                        detectTapGestures(onTap = { onDismissRequest() })
                    },
            )
            Column(
                modifier = modifier
                    .padding(horizontal = 20.dp, vertical = 16.dp)
                    .widthIn(max = 420.dp)
                    .fillMaxWidth()
                    .pointerInput(Unit) {}
                    .shadow(
                        elevation = if (palette.isDark) 20.dp else 14.dp,
                        shape = shape,
                        ambientColor = palette.glassShadow,
                        spotColor = palette.glassShadow,
                    )
                    .clip(shape)
                    .background(palette.surfaceHigh)
                    .border(0.75.dp, palette.subtleBorder(), shape)
                    .padding(20.dp),
            ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = if (subtitle == null) Alignment.CenterVertically else Alignment.Top,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = title,
                        style = MaterialTheme.typography.titleMedium.copy(
                            fontSize = 16.5.sp,
                            lineHeight = 22.sp,
                        ),
                        color = palette.onSurface,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    subtitle?.invoke()
                }
                if (showCloseButton) {
                    GlassCircleIconButton(
                        onClick = onDismissRequest,
                        icon = BlinkIcons.X,
                        contentDescription = strings.actionClose,
                        size = 32.dp,
                        iconSize = 16.dp,
                        containerColor = palette.surfaceContainer.copy(alpha = 0.9f),
                        contentColor = palette.onSurfaceVariant,
                    )
                }
            }
            Spacer(Modifier.height(16.dp))
            content()
            if (footer != null) {
                Spacer(Modifier.height(18.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                    verticalAlignment = Alignment.CenterVertically,
                    content = footer,
                )
            }
        }
        }
    }
}
