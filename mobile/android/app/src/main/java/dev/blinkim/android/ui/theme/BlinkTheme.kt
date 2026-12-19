package dev.blinkim.android.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

/**
 * Appearance mode — aligned with PC BlinkIM (Mist Light / Night Slate / Follow System).
 */
enum class ThemeMode {
    LIGHT,
    DARK,
    SYSTEM,
}

/**
 * Six low-saturation accent presets — exact hex parity with
 * `crates/blink-app/src/theme.rs` (`DshAccent`).
 */
enum class DshAccent(
    val key: String,
    val swatchLight: Color,
    val swatchDark: Color,
) {
    MIST("mist", Color(0xFF4B67B4), Color(0xFF97B1F0)),
    DAIQING("daiqing", Color(0xFF236185), Color(0xFF8CB9D7)),
    DUSK("dusk", Color(0xFF726291), Color(0xFFB8ABD2)),
    TURQUOISE("turquoise", Color(0xFF34766F), Color(0xFF8DBEB7)),
    AMBER("amber", Color(0xFF8D6636), Color(0xFFCCAC87)),
    GRAPHITE("graphite", Color(0xFF2C2E32), Color(0xFFE5E8ED)),
}

/**
 * Exact port of PC `DshPalette` (`crates/blink-app/src/theme.rs`), preserving all
 * light/dark glass surfaces, borders, shadows, 6-accent bubble gradients, and semantic colors.
 */
@Immutable
data class DshPalette(
    val isDark: Boolean,
    val accent: DshAccent,
    val background: Color,
    val bgTop: Color,
    val bgBottom: Color,
    val glassTop: Color,
    val glassBottom: Color,
    val glassBorder: Color,
    val glassShadow: Color,
    val surface: Color,
    val surfaceLow: Color,
    val surfaceContainer: Color,
    val surfaceHigh: Color,
    val surfaceHighest: Color,
    val primary: Color,
    val onPrimary: Color,
    val primaryContainer: Color,
    val onPrimaryContainer: Color,
    val userBubbleBg: Color,
    val userBubbleBot: Color,
    val userBubbleFg: Color,
    val userBubbleMeta: Color,
    val onSurface: Color,
    val onSurfaceVariant: Color,
    val outlineVariant: Color,
    val outline: Color = if (isDark) Color(0xFFFFFFFF).copy(alpha = 0.12f) else Color(0xFF1E232E).copy(alpha = 0.10f),
    val success: Color,
    val warning: Color,
    val purple: Color,
    val error: Color,
    val onError: Color = if (isDark) Color(0xFF3E1211) else Color(0xFFFFFFFF),
) {
    /** Unified soft tint fill for selected cards, icon badges, and subtle highlights. */
    val tintSoft: Color get() = primary.copy(alpha = if (isDark) 0.18f else 0.10f)

    /** Unified soft hairline border for selected cards and focused controls. */
    val tintBorder: Color get() = primary.copy(alpha = if (isDark) 0.44f else 0.34f)

    /** Unified neutral track fill for segmented controls, tonal pills, and secondary buttons. */
    val controlTrack: Color
        get() = if (isDark) surfaceContainer.copy(alpha = 0.72f)
        else Color(0xFF1E232E).copy(alpha = 0.055f)

    /** Unified soft background tint for semantic status badges and icon circles. */
    fun badgeBg(color: Color): Color = color.copy(alpha = if (isDark) 0.18f else 0.11f)
    private val cachedBackdropBrush: Brush = Brush.linearGradient(
        colors = if (isDark) listOf(bgTop, bgBottom) else listOf(
            lerp(bgTop, Color(0xFFDFE6F0), 0.14f),
            lerp(bgBottom, bgTop, 0.52f),
        ),
        start = Offset(0f, 0f),
        end = Offset(450f, 1600f),
    )

    private val cachedGlassBrush: Brush = Brush.verticalGradient(
        colors = listOf(
            glassTop.copy(alpha = if (isDark) 0.86f else 0.98f),
            glassBottom.copy(alpha = if (isDark) 0.82f else 0.95f),
        ),
    )

    private val cachedGlassBarBrush: Brush = Brush.verticalGradient(
        colors = listOf(
            glassTop.copy(alpha = if (isDark) 0.88f else 0.94f),
            glassBottom.copy(alpha = if (isDark) 0.82f else 0.90f),
        ),
    )

    private val cachedFloatingNavBarBrush: Brush = Brush.verticalGradient(
        colors = listOf(
            glassTop.copy(alpha = if (isDark) 0.94f else 0.97f),
            glassBottom.copy(alpha = if (isDark) 0.90f else 0.94f),
        ),
    )

    private val cachedUserBubbleBrush: Brush = Brush.linearGradient(
        colors = listOf(userBubbleBg, userBubbleBot),
        start = Offset(0f, 0f),
        end = Offset(380f, 520f),
    )

    private val cachedPeerBubbleBrush: Brush = Brush.verticalGradient(
        colors = listOf(
            glassTop.copy(alpha = if (isDark) 0.92f else 0.94f),
            glassBottom.copy(alpha = if (isDark) 0.88f else 0.90f),
        ),
    )

    /** PC 160° ambient mist backdrop gradient (`bg_top -> bg_bottom`). */
    fun backdropBrush(): Brush = cachedBackdropBrush

    /** PC vertical frosted glass panel gradient (`glass_top -> glass_bottom`). */
    fun glassBrush(alpha: Float = if (isDark) 0.86f else 0.88f): Brush {
        val defaultAlpha = if (isDark) 0.86f else 0.88f
        if (alpha == defaultAlpha) return cachedGlassBrush
        return Brush.verticalGradient(
            colors = listOf(
                glassTop.copy(alpha = alpha),
                glassBottom.copy(alpha = (alpha - 0.04f).coerceAtLeast(0.55f)),
            ),
        )
    }

    /** Header frosted glass fill. */
    fun glassBarBrush(): Brush = cachedGlassBarBrush

    /** Floating bottom navigation pill fill with higher opacity to avoid bleed flicker on tab switch. */
    fun floatingNavBarBrush(): Brush = cachedFloatingNavBarBrush

    /** PC 155° outgoing user bubble gradient (`user_bubble_bg -> user_bubble_bot`). */
    fun userBubbleBrush(): Brush = cachedUserBubbleBrush

    /** PC incoming peer bubble frosted glass gradient. */
    fun peerBubbleBrush(): Brush = cachedPeerBubbleBrush
}

fun dshPalette(dark: Boolean, accent: DshAccent): DshPalette {
    data class AccentSpec(
        val seedL: Long,
        val containerL: Long,
        val onContainerL: Long,
        val bubbleL: Long,
        val seedD: Long,
        val onSeedD: Long,
        val containerD: Long,
        val onContainerD: Long,
        val bubbleD: Long,
        val bgTopL: Long,
        val bgBotL: Long,
        val bgTopD: Long,
        val bgBotD: Long,
    )

    val spec = when (accent) {
        DshAccent.MIST -> AccentSpec(
            0xFF4B67B4, 0xFFDEE8FF, 0xFF213262, 0xFFD9E4FD,
            0xFF97B1F0, 0xFF121C34, 0xFF2E3C5F, 0xFFD8E1F6, 0xFF293144,
            0xFFE7EFFD, 0xFFF5F4FB, 0xFF1D2332, 0xFF181A22,
        )
        DshAccent.DAIQING -> AccentSpec(
            0xFF236185, 0xFFDBEAF5, 0xFF123950, 0xFFD6E7F3,
            0xFF8CB9D7, 0xFF0D1F2B, 0xFF274152, 0xFFD5E3ED, 0xFF26333C,
            0xFFE5F1F8, 0xFFF3F6FA, 0xFF1A242E, 0xFF171B21,
        )
        DshAccent.DUSK -> AccentSpec(
            0xFF726291, 0xFFEAE5F4, 0xFF392F4C, 0xFFE6E1F1,
            0xFFB8ABD2, 0xFF1F1A29, 0xFF40394F, 0xFFE2DEEC, 0xFF332F3B,
            0xFFEFEBF8, 0xFFF8F4F7, 0xFF221F2D, 0xFF1A1820,
        )
        DshAccent.TURQUOISE -> AccentSpec(
            0xFF34766F, 0xFFDBECE9, 0xFF123D39, 0xFFD6E8E6,
            0xFF8DBEB7, 0xFF0D211F, 0xFF274340, 0xFFD6E5E2, 0xFF263533,
            0xFFE5F2F0, 0xFFF3F7F7, 0xFF192524, 0xFF171C1C,
        )
        DshAccent.AMBER -> AccentSpec(
            0xFF8D6636, 0xFFF2E6D9, 0xFF483011, 0xFFEEE2D3,
            0xFFCCAC87, 0xFF271A0C, 0xFF4C3A25, 0xFFEADFD3, 0xFF392F24,
            0xFFF6EFE7, 0xFFFAF7F4, 0xFF26211B, 0xFF1C1916,
        )
        DshAccent.GRAPHITE -> AccentSpec(
            0xFF2C2E32, 0xFFE3E6EC, 0xFF2C2E32, 0xFFE0E3E8,
            0xFFE5E8ED, 0xFF191B1E, 0xFF3B3D41, 0xFFDEE1E7, 0xFF2E3034,
            0xFFECEEF2, 0xFFF6F7F9, 0xFF1E2024, 0xFF18191C,
        )
    }

    return if (!dark) {
        DshPalette(
            isDark = false,
            accent = accent,
            background = Color(0xFFEAEFF8),
            bgTop = Color(spec.bgTopL),
            bgBottom = Color(spec.bgBotL),
            glassTop = Color(0xFFFFFFFF),
            glassBottom = Color(0xFFFCFDFF),
            glassBorder = Color(0xFF1E232E).copy(alpha = 0.06f),
            glassShadow = Color(0xFF0B152D).copy(alpha = 0.095f),
            surface = Color(0xFFFFFFFF),
            surfaceLow = Color(0xFFF3F6FB),
            surfaceContainer = Color(0xFFEAF0F7),
            surfaceHigh = Color(0xFFFFFFFF),
            surfaceHighest = Color(0xFFDCE3EE),
            primary = Color(spec.seedL),
            onPrimary = Color(0xFFFFFFFF),
            primaryContainer = Color(spec.containerL),
            onPrimaryContainer = Color(spec.onContainerL),
            userBubbleBg = Color(spec.containerL),
            userBubbleBot = Color(spec.bubbleL),
            userBubbleFg = Color(0xFF1E232E),
            userBubbleMeta = Color(0xFF646974),
            onSurface = Color(0xFF1E232E),
            onSurfaceVariant = Color(0xFF4F5562),
            outlineVariant = Color(0xFF1E232E).copy(alpha = 0.07f),
            success = Color(0xFF1F7A4C),
            warning = Color(0xFF995300),
            purple = Color(0xFF6B578F),
            error = Color(0xFFA54743),
        )
    } else {
        DshPalette(
            isDark = true,
            accent = accent,
            background = Color(0xFF1C1F28),
            bgTop = Color(spec.bgTopD),
            bgBottom = Color(spec.bgBotD),
            glassTop = Color(0xFF262B36),
            glassBottom = Color(0xFF1F232D),
            glassBorder = Color(0xFF383F4F),
            glassShadow = Color(0xFF03060D).copy(alpha = 0.28f),
            surface = Color(0xFF232732),
            surfaceLow = Color(0xFF292E3B),
            surfaceContainer = Color(0xFF2E3442),
            surfaceHigh = Color(0xFF343B4B),
            surfaceHighest = Color(0xFF3A4152),
            primary = Color(spec.seedD),
            onPrimary = Color(spec.onSeedD),
            primaryContainer = Color(spec.containerD),
            onPrimaryContainer = Color(spec.onContainerD),
            userBubbleBg = Color(spec.containerD),
            userBubbleBot = Color(spec.bubbleD),
            userBubbleFg = Color(0xFFE6E9F0),
            userBubbleMeta = Color(0xFF9A9EA9),
            onSurface = Color(0xFFE6E9F0),
            onSurfaceVariant = Color(0xFFB6BBC5),
            outlineVariant = Color(0xFFFFFFFF).copy(alpha = 0.07f),
            success = Color(0xFF6BCB95),
            warning = Color(0xFFFFBF69),
            purple = Color(0xFFBEAEDE),
            error = Color(0xFFE69089),
        )
    }
}

val LocalBlinkPalette = staticCompositionLocalOf { dshPalette(false, DshAccent.MIST) }

private val BlinkTypography = Typography(
    headlineSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 18.sp,
        lineHeight = 24.sp,
        letterSpacing = (-0.2).sp,
    ),
    titleMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 15.sp,
        lineHeight = 20.sp,
    ),
    titleSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 13.5.sp,
        lineHeight = 18.sp,
    ),
    bodyLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 14.5.sp,
        lineHeight = 20.sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 13.sp,
        lineHeight = 18.sp,
    ),
    bodySmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 11.5.sp,
        lineHeight = 16.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 11.5.sp,
        lineHeight = 15.sp,
    ),
    labelSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 10.sp,
        lineHeight = 13.sp,
    ),
)

@Composable
fun BlinkTheme(
    themeMode: ThemeMode,
    accent: DshAccent,
    content: @Composable () -> Unit,
) {
    val isDark = when (themeMode) {
        ThemeMode.LIGHT -> false
        ThemeMode.DARK -> true
        ThemeMode.SYSTEM -> isSystemInDarkTheme()
    }
    val palette = remember(isDark, accent) { dshPalette(isDark, accent) }
    val colorScheme = remember(palette) {
        if (palette.isDark) {
            darkColorScheme(
                primary = palette.primary,
                onPrimary = palette.onPrimary,
                primaryContainer = palette.primaryContainer,
                onPrimaryContainer = palette.onPrimaryContainer,
                background = palette.background,
                onBackground = palette.onSurface,
                surface = palette.surface,
                onSurface = palette.onSurface,
                surfaceVariant = palette.surfaceContainer,
                onSurfaceVariant = palette.onSurfaceVariant,
                outline = Color(0xFFFFFFFF).copy(alpha = 0.12f),
                outlineVariant = palette.outlineVariant,
                error = palette.error,
                onError = palette.onError,
            )
        } else {
            lightColorScheme(
                primary = palette.primary,
                onPrimary = palette.onPrimary,
                primaryContainer = palette.primaryContainer,
                onPrimaryContainer = palette.onPrimaryContainer,
                background = palette.background,
                onBackground = palette.onSurface,
                surface = palette.surface,
                onSurface = palette.onSurface,
                surfaceVariant = palette.surfaceContainer,
                onSurfaceVariant = palette.onSurfaceVariant,
                outline = Color(0xFF1E232E).copy(alpha = 0.10f),
                outlineVariant = palette.outlineVariant,
                error = palette.error,
                onError = palette.onError,
            )
        }
    }

    CompositionLocalProvider(LocalBlinkPalette provides palette) {
        MaterialTheme(
            colorScheme = colorScheme,
            typography = BlinkTypography,
            content = content,
        )
    }
}
