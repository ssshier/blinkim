package dev.blinkim.android.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.IncomingPairingPrompt
import dev.blinkim.android.OutgoingPairingState
import dev.blinkim.android.SelfUpgradePrompt
import dev.blinkim.android.toHexPrefix
import dev.blinkim.android.ui.components.DeviceIconBadge
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.GlassCircleIconButton
import dev.blinkim.android.ui.components.GlassDialog
import dev.blinkim.android.ui.components.GlassDialogSection
import dev.blinkim.android.ui.components.GlassHeader
import dev.blinkim.android.ui.components.GlassSearchBar
import dev.blinkim.android.ui.components.GlassTextField
import dev.blinkim.android.ui.components.PresenceDot
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.components.deviceOsIcon
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiTrustLevel

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun DeviceGlassCard(
    device: FfiDeviceInfo,
    isUpgradeOutgoing: Boolean,
    isUpgradeIncoming: Boolean,
    onOpenDirectChat: () -> Unit,
    onStartPairing: () -> Unit,
    onRequestSelfUpgrade: () -> Unit,
    onRemove: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

    val (trustLabel, trustBg, trustFg) = when (device.trustLevel) {
        FfiTrustLevel.SELF_CLUSTER -> Triple(strings.trustSelf, palette.tintSoft, palette.primary)
        FfiTrustLevel.VERIFIED -> Triple(strings.trustVerified, palette.badgeBg(palette.success), palette.success)
        FfiTrustLevel.UNVERIFIED -> Triple(strings.trustUnverified, palette.badgeBg(palette.warning), palette.warning)
    }

    val osIcon = remember(device.osName) { deviceOsIcon(device.osName) }

    GlassCard(
        modifier = Modifier.fillMaxWidth(),
        cornerRadius = 16.dp,
        contentPadding = 14.dp,
        onClick = onOpenDirectChat,
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(modifier = Modifier.size(44.dp)) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .clip(CircleShape)
                        .background(palette.primaryContainer.copy(alpha = 0.85f))
                        .border(0.5.dp, palette.glassBorder, CircleShape),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = osIcon,
                        contentDescription = null,
                        tint = palette.primary,
                        modifier = Modifier.size(22.dp),
                    )
                }
                PresenceDot(9.dp, online = device.online)
            }

            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(3.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = device.nickname.ifBlank { device.shortFingerprint },
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    if (device.trustLevel != FfiTrustLevel.UNVERIFIED) {
                        Icon(
                            imageVector = BlinkIcons.ShieldCheck,
                            contentDescription = null,
                            tint = palette.success,
                            modifier = Modifier.size(14.dp),
                        )
                    }
                }
                Text(
                    text = device.shortFingerprint,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    color = palette.onSurfaceVariant,
                    maxLines = 1,
                )
                Text(
                    text = "${device.lastIp ?: "LAN"}:${device.port}",
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    color = palette.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            StatusBadgePill(
                text = trustLabel,
                containerColor = trustBg,
                contentColor = trustFg,
            )
        }

        Spacer(Modifier.height(10.dp))

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            FlowRow(
                modifier = Modifier.weight(1f),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                OutlinedButton(
                    onClick = onOpenDirectChat,
                    shape = CircleShape,
                    border = BorderStroke(0.5.dp, palette.outlineVariant),
                    colors = ButtonDefaults.outlinedButtonColors(
                        containerColor = palette.controlTrack,
                        contentColor = palette.primary,
                    ),
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp),
                ) {
                    Icon(
                        imageVector = BlinkIcons.MessageSquare,
                        contentDescription = null,
                        tint = palette.primary,
                        modifier = Modifier.size(14.dp),
                    )
                    Spacer(Modifier.size(5.dp))
                    Text(
                        text = strings.actionOpenChat,
                        fontSize = 12.sp,
                        color = palette.primary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                when (device.trustLevel) {
                    FfiTrustLevel.UNVERIFIED -> OutlinedButton(
                        onClick = onStartPairing,
                        shape = CircleShape,
                        border = BorderStroke(0.5.dp, palette.outlineVariant),
                        colors = ButtonDefaults.outlinedButtonColors(
                            containerColor = palette.controlTrack,
                            contentColor = palette.primary,
                        ),
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                    ) {
                        Icon(
                            imageVector = BlinkIcons.KeyRound,
                            contentDescription = null,
                            tint = palette.primary,
                            modifier = Modifier.size(14.dp),
                        )
                        Spacer(Modifier.size(5.dp))
                        Text(
                            text = strings.actionStartPair,
                            fontSize = 12.sp,
                            color = palette.primary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    FfiTrustLevel.VERIFIED -> {
                        val canUpgrade = device.online && !isUpgradeOutgoing && !isUpgradeIncoming
                        val accent = if (canUpgrade) palette.primary else palette.onSurfaceVariant.copy(alpha = 0.5f)
                        OutlinedButton(
                            onClick = onRequestSelfUpgrade,
                            enabled = canUpgrade,
                            shape = CircleShape,
                            border = BorderStroke(0.5.dp, palette.outlineVariant),
                            colors = ButtonDefaults.outlinedButtonColors(
                                containerColor = palette.controlTrack,
                                contentColor = palette.primary,
                                disabledContainerColor = palette.surfaceLow,
                                disabledContentColor = palette.onSurfaceVariant.copy(alpha = 0.5f),
                            ),
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                        ) {
                            Icon(
                                imageVector = BlinkIcons.ShieldCheck,
                                contentDescription = null,
                                tint = accent,
                                modifier = Modifier.size(14.dp),
                            )
                            Spacer(Modifier.size(5.dp))
                            Text(
                                text = if (isUpgradeOutgoing) strings.selfUpgradeBadgeWait else strings.actionUpgradeSelf,
                                fontSize = 12.sp,
                                color = accent,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                    FfiTrustLevel.SELF_CLUSTER -> Unit
                }
            }
            GlassCircleIconButton(
                onClick = onRemove,
                icon = BlinkIcons.Trash2,
                contentDescription = "${strings.actionRemoveDevice} · ${device.shortFingerprint}",
                contentColor = palette.onSurfaceVariant,
                containerColor = palette.surfaceContainer.copy(alpha = 0.5f),
                borderColor = androidx.compose.ui.graphics.Color.Transparent,
                size = 32.dp,
                iconSize = 16.dp,
            )
        }
    }
}
