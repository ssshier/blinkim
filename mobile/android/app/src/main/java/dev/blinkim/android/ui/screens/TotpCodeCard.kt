package dev.blinkim.android.ui.screens

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.net.Uri
import android.view.WindowManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BackupPassphraseError
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.PendingTotpPreview
import dev.blinkim.android.formatTotpCode
import dev.blinkim.android.toHexPrefix
import dev.blinkim.android.validateBackupPassphrase
import dev.blinkim.android.ui.components.DeviceIconBadge
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.GlassCircleIconButton
import dev.blinkim.android.ui.components.GlassDialog
import dev.blinkim.android.ui.components.GlassDialogSection
import dev.blinkim.android.ui.components.GlassFilterChip
import dev.blinkim.android.ui.components.GlassSearchBar
import dev.blinkim.android.ui.components.GlassTextField
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.components.deviceOsIcon
import dev.blinkim.android.ui.components.subtleBorder
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import kotlinx.coroutines.delay
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiTotpCodeView
import kotlin.math.abs
import uniffi.blink_ffi.FfiTotpAlgorithm
import uniffi.blink_ffi.FfiTrustLevel

internal val TOTP_TRUST_SELF_CLUSTER = FfiTrustLevel.SELF_CLUSTER
internal const val NEXT_CODE_PREVIEW_SECS = 5L
internal const val CRITICAL_SECS = 3L

internal tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}

internal fun maskTotpCode(digits: Int): String =
    if (digits == 8) "•••• ••••" else "••• •••"

internal fun algorithmLabel(algorithm: FfiTotpAlgorithm): String = when (algorithm) {
    FfiTotpAlgorithm.SHA256 -> "SHA-256"
    FfiTotpAlgorithm.SHA512 -> "SHA-512"
    FfiTotpAlgorithm.SHA1 -> "SHA-1"
}

internal fun entryDisplayTitle(entry: FfiTotpCodeView): String =
    entry.issuer.ifBlank { entry.account.ifBlank { "TOTP" } }

internal fun monogramFor(label: String): String {
    val parts = label.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
    return when {
        parts.isEmpty() -> "?"
        parts.size == 1 -> parts[0].take(2).uppercase()
        else -> "${parts[0].first()}${parts[1].first()}".uppercase()
    }
}

internal fun effectiveRemaining(baseRemaining: UInt, period: UInt, fetchedAtSec: Long, nowSec: Long): Long {
    val safePeriod = period.toLong().coerceAtLeast(1L)
    if (fetchedAtSec <= 0L) return baseRemaining.toLong().coerceIn(1L, safePeriod)
    val elapsed = nowSec - fetchedAtSec
    if (elapsed < 0L) return baseRemaining.toLong().coerceIn(1L, safePeriod)
    return (baseRemaining.toLong() - elapsed).coerceIn(1L, safePeriod)
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun TotpEntryCard(
    entry: FfiTotpCodeView,
    remainingSecs: Long,
    masked: Boolean,
    primaryCopied: Boolean,
    nextCopied: Boolean,
    onCopyPrimary: () -> Unit,
    onCopyNext: () -> Unit,
    onOpenMenu: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val title = entryDisplayTitle(entry)
    val subtitle = buildString {
        if (entry.issuer.isNotBlank() && entry.account.isNotBlank()) {
            append(entry.account)
        }
        if (entry.note.isNotBlank()) {
            if (isNotEmpty()) append(" · ")
            append(entry.note)
        }
    }

    val accentColor = remember(title, palette) {
        val accents = listOf(palette.primary, palette.purple, palette.success, palette.warning)
        accents[abs(title.hashCode()) % accents.size]
    }
    val urgencyColor = when {
        remainingSecs <= CRITICAL_SECS -> palette.error
        remainingSecs <= NEXT_CODE_PREVIEW_SECS -> palette.warning
        else -> palette.primary
    }
    val codeColor = when {
        remainingSecs <= CRITICAL_SECS -> palette.error
        remainingSecs <= NEXT_CODE_PREVIEW_SECS -> palette.warning
        else -> palette.onSurface
    }
    val digits = entry.digits.toInt().coerceAtLeast(6)
    val displayCode = if (masked) maskTotpCode(digits) else formatTotpCode(entry.code)
    val displayNext = if (masked) maskTotpCode(digits) else formatTotpCode(entry.nextCode)
    val showNextPill = remainingSecs <= NEXT_CODE_PREVIEW_SECS && entry.nextCode.isNotBlank()

    GlassCard(
        modifier = Modifier.fillMaxWidth(),
        cornerRadius = 16.dp,
        onClick = onCopyPrimary,
        onLongClick = onOpenMenu,
        contentPadding = 16.dp,
    ) {
        Column(modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(38.dp)
                        .clip(CircleShape)
                        .background(accentColor.copy(alpha = 0.14f)),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = monogramFor(title),
                        style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                        color = accentColor,
                        maxLines = 1,
                    )
                }

                Column(modifier = Modifier.weight(1f)) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Text(
                            text = title,
                            style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                            color = palette.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false),
                        )
                        if (entry.pinned) {
                            Icon(
                                imageVector = BlinkIcons.Pin,
                                contentDescription = null,
                                tint = palette.primary,
                                modifier = Modifier.size(13.dp),
                            )
                        }
                    }
                    if (subtitle.isNotEmpty()) {
                        Text(
                            text = subtitle,
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }

                GlassCircleIconButton(
                    onClick = onOpenMenu,
                    icon = BlinkIcons.Ellipsis,
                    contentDescription = strings.totpEdit,
                    size = 32.dp,
                    iconSize = 17.dp,
                    containerColor = Color.Transparent,
                    contentColor = palette.onSurfaceVariant,
                    borderColor = Color.Transparent,
                )
            }

            Spacer(modifier = Modifier.height(12.dp))

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = displayCode,
                        style = MaterialTheme.typography.headlineMedium.copy(
                            fontFamily = FontFamily.Monospace,
                            fontSize = if (digits >= 8) 24.sp else 28.sp,
                            fontWeight = FontWeight.Bold,
                            letterSpacing = 1.5.sp,
                            fontFeatureSettings = "tnum",
                        ),
                        color = codeColor,
                        maxLines = 1,
                    )

                    if (primaryCopied || showNextPill) {
                        Spacer(modifier = Modifier.height(6.dp))
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            AnimatedVisibility(
                                visible = primaryCopied,
                                enter = fadeIn(tween(120)),
                                exit = fadeOut(tween(160)),
                                modifier = Modifier.align(Alignment.CenterVertically),
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                                ) {
                                    Icon(
                                        imageVector = BlinkIcons.Check,
                                        contentDescription = null,
                                        tint = palette.success,
                                        modifier = Modifier.size(13.dp),
                                    )
                                    Text(
                                        text = strings.totpCopied,
                                        style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Medium),
                                        color = palette.success,
                                    )
                                }
                            }

                            if (showNextPill) {
                                Row(
                                    modifier = Modifier
                                        .clip(CircleShape)
                                        .background(palette.surfaceHigh.copy(alpha = 0.9f))
                                        .border(0.5.dp, palette.subtleBorder(), CircleShape)
                                        .clickable(onClick = onCopyNext)
                                        .padding(horizontal = 9.dp, vertical = 3.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                                ) {
                                    if (nextCopied) {
                                        Icon(
                                            imageVector = BlinkIcons.Check,
                                            contentDescription = null,
                                            tint = palette.success,
                                            modifier = Modifier.size(12.dp),
                                        )
                                        Text(
                                            text = strings.totpCopied,
                                            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Medium),
                                            color = palette.success,
                                        )
                                    } else {
                                        Text(
                                            text = "${strings.totpNextPrefix} $displayNext",
                                            style = MaterialTheme.typography.labelSmall.copy(
                                                fontFamily = FontFamily.Monospace,
                                                fontFeatureSettings = "tnum",
                                                fontWeight = FontWeight.Medium,
                                            ),
                                            color = palette.onSurfaceVariant,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }

                TotpCountdownRing(
                    remainingSecs = remainingSecs,
                    periodSecs = entry.period.toLong().coerceAtLeast(1L),
                    color = urgencyColor,
                    size = 40.dp,
                )
            }
        }
    }
}

@Composable
internal fun TotpCountdownRing(
    remainingSecs: Long,
    periodSecs: Long,
    color: Color,
    size: Dp = 36.dp,
) {
    val palette = LocalBlinkPalette.current
    val targetProgress = (remainingSecs.toFloat() / periodSecs.toFloat()).coerceIn(0f, 1f)
    val animatedProgress by animateFloatAsState(
        targetValue = targetProgress,
        animationSpec = tween(durationMillis = 260),
        label = "totp_ring_progress",
    )
    val trackColor = palette.outlineVariant.copy(alpha = 0.3f)

    Box(
        modifier = Modifier.size(size),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val strokeWidth = 3.dp.toPx()
            val inset = strokeWidth / 2f
            val arcSize = Size(this.size.width - strokeWidth, this.size.height - strokeWidth)
            drawArc(
                color = trackColor,
                startAngle = -90f,
                sweepAngle = 360f,
                useCenter = false,
                topLeft = Offset(inset, inset),
                size = arcSize,
                style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
            )
            drawArc(
                color = color,
                startAngle = -90f,
                sweepAngle = 360f * animatedProgress,
                useCenter = false,
                topLeft = Offset(inset, inset),
                size = arcSize,
                style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
            )
        }
        Text(
            text = remainingSecs.toString(),
            style = MaterialTheme.typography.labelMedium.copy(
                fontWeight = FontWeight.SemiBold,
                fontFeatureSettings = "tnum",
            ),
            color = color,
            maxLines = 1,
        )
    }
}

