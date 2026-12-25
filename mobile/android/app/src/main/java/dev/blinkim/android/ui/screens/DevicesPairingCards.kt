package dev.blinkim.android.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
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
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.IncomingPairingPrompt
import dev.blinkim.android.OutgoingPairingState
import dev.blinkim.android.SelfUpgradePrompt
import dev.blinkim.android.toHexPrefix
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.GlassCircleIconButton
import dev.blinkim.android.ui.components.GlassTextField
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette

@Composable
internal fun OutgoingPairingGlassCard(
    outgoing: OutgoingPairingState,
    onJoinSelf: () -> Unit,
    onDismiss: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val formattedPin = if (outgoing.pin.length == 6) {
        "${outgoing.pin.substring(0, 3)} ${outgoing.pin.substring(3, 6)}"
    } else {
        outgoing.pin
    }

    GlassCard(
        modifier = Modifier.fillMaxWidth(),
        cornerRadius = 18.dp,
        contentPadding = 16.dp,
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            StatusBadgePill(
                text = strings.spakeWaiting,
                containerColor = palette.warning.copy(alpha = 0.16f),
                contentColor = palette.warning,
                icon = BlinkIcons.Shield,
            )
            IconButton(
                onClick = onDismiss,
                modifier = Modifier.size(28.dp),
            ) {
                Icon(
                    imageVector = BlinkIcons.X,
                    contentDescription = strings.actionCancel,
                    tint = palette.onSurfaceVariant,
                    modifier = Modifier.size(16.dp),
                )
            }
        }
        Spacer(Modifier.height(10.dp))
        Text(
            text = "${outgoing.nickname} · ${strings.spakePinLabel}",
            style = MaterialTheme.typography.titleSmall,
            color = palette.onSurface,
        )
        Spacer(Modifier.height(10.dp))
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(14.dp))
                .background(palette.primaryContainer.copy(alpha = 0.85f))
                .border(0.5.dp, palette.glassBorder, RoundedCornerShape(14.dp))
                .padding(vertical = 14.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = formattedPin,
                fontSize = 30.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace,
                letterSpacing = 4.sp,
                color = palette.primary,
            )
        }
        Spacer(Modifier.height(8.dp))
        OutlinedButton(
            onClick = onJoinSelf,
            modifier = Modifier.fillMaxWidth(),
            shape = CircleShape,
            border = BorderStroke(0.5.dp, palette.outlineVariant),
            colors = ButtonDefaults.outlinedButtonColors(
                containerColor = palette.controlTrack,
                contentColor = palette.primary,
            ),
        ) {
            Text(strings.actionJoinSelf, color = palette.primary, fontWeight = FontWeight.Medium)
        }
    }
}

@Composable
internal fun IncomingPairingGlassCard(
    incoming: IncomingPairingPrompt,
    onConfirm: (String, Boolean) -> Unit,
    onDismiss: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    var pinInput by remember(incoming.deviceId.toHexPrefix(16)) { mutableStateOf("") }

    GlassCard(
        modifier = Modifier.fillMaxWidth(),
        cornerRadius = 18.dp,
        contentPadding = 16.dp,
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            StatusBadgePill(
                text = strings.spakeWaiting,
                containerColor = palette.warning.copy(alpha = 0.16f),
                contentColor = palette.warning,
                icon = BlinkIcons.Shield,
            )
            IconButton(
                onClick = onDismiss,
                modifier = Modifier.size(28.dp),
            ) {
                Icon(
                    imageVector = BlinkIcons.X,
                    contentDescription = strings.actionCancel,
                    tint = palette.onSurfaceVariant,
                    modifier = Modifier.size(16.dp),
                )
            }
        }
        Spacer(Modifier.height(8.dp))
        Text(
            text = "${incoming.nickname} (${incoming.shortFingerprint})",
            style = MaterialTheme.typography.titleMedium,
            color = palette.onSurface,
        )
        Spacer(Modifier.height(10.dp))
        GlassTextField(
            value = pinInput,
            onValueChange = { if (it.length <= 6) pinInput = it.filter(Char::isDigit) },
            placeholder = strings.spakePinPlaceholder,
            leadingIcon = BlinkIcons.KeyRound,
            textStyle = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
        )
        Spacer(Modifier.height(12.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Button(
                onClick = { onConfirm(pinInput, false) },
                enabled = pinInput.length == 6,
                shape = CircleShape,
                colors = ButtonDefaults.buttonColors(
                    containerColor = palette.primary,
                    contentColor = palette.onPrimary,
                ),
                modifier = Modifier.weight(1f),
            ) {
                Text(strings.actionTrustPeer, maxLines = 1, overflow = TextOverflow.Ellipsis, fontSize = 12.5.sp)
            }
            OutlinedButton(
                onClick = { onConfirm(pinInput, true) },
                enabled = pinInput.length == 6,
                shape = CircleShape,
                border = BorderStroke(0.5.dp, palette.outlineVariant),
                colors = ButtonDefaults.outlinedButtonColors(
                    containerColor = palette.controlTrack,
                    contentColor = palette.primary,
                    disabledContainerColor = palette.surfaceLow,
                    disabledContentColor = palette.onSurfaceVariant.copy(alpha = 0.45f),
                ),
                modifier = Modifier.weight(1f),
            ) {
                Text(strings.actionJoinSelf, maxLines = 1, overflow = TextOverflow.Ellipsis, fontSize = 12.5.sp)
            }
        }
    }
}

@Composable
internal fun OutgoingSelfUpgradeGlassCard(
    prompt: SelfUpgradePrompt,
    onCancel: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

    GlassCard(
        modifier = Modifier.fillMaxWidth(),
        cornerRadius = 18.dp,
        contentPadding = 16.dp,
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            StatusBadgePill(
                text = strings.selfUpgradeBadgeWait,
                containerColor = palette.tintSoft,
                contentColor = palette.primary,
                icon = BlinkIcons.ShieldCheck,
            )
            GlassCircleIconButton(
                onClick = onCancel,
                icon = BlinkIcons.X,
                contentDescription = strings.actionCancel,
                size = 30.dp,
                iconSize = 15.dp,
            )
        }
        Spacer(Modifier.height(10.dp))
        Text(
            text = strings.selfUpgradeOutgoingTitle,
            style = MaterialTheme.typography.titleMedium,
            color = palette.onSurface,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            text = "${prompt.nickname} (${prompt.shortFingerprint})",
            style = MaterialTheme.typography.bodyMedium,
            fontWeight = FontWeight.Medium,
            color = palette.onSurface,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            text = strings.selfUpgradeOutgoingDesc,
            style = MaterialTheme.typography.bodySmall,
            color = palette.onSurfaceVariant,
        )
    }
}

@Composable
internal fun IncomingSelfUpgradeGlassCard(
    prompt: SelfUpgradePrompt,
    onAccept: () -> Unit,
    onDecline: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

    GlassCard(
        modifier = Modifier.fillMaxWidth(),
        cornerRadius = 18.dp,
        contentPadding = 16.dp,
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            StatusBadgePill(
                text = strings.selfUpgradeBadgeReq,
                containerColor = palette.tintSoft,
                contentColor = palette.primary,
                icon = BlinkIcons.ShieldCheck,
            )
            GlassCircleIconButton(
                onClick = onDecline,
                icon = BlinkIcons.X,
                contentDescription = strings.actionDeclineUpgrade,
                size = 30.dp,
                iconSize = 15.dp,
            )
        }
        Spacer(Modifier.height(10.dp))
        Text(
            text = strings.selfUpgradeIncomingTitle,
            style = MaterialTheme.typography.titleMedium,
            color = palette.onSurface,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            text = "${prompt.nickname} (${prompt.shortFingerprint})",
            style = MaterialTheme.typography.bodyMedium,
            fontWeight = FontWeight.Medium,
            color = palette.onSurface,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            text = strings.selfUpgradeIncomingDesc,
            style = MaterialTheme.typography.bodySmall,
            color = palette.onSurfaceVariant,
        )
        Spacer(Modifier.height(12.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            OutlinedButton(
                onClick = onDecline,
                shape = CircleShape,
                border = BorderStroke(0.5.dp, palette.outlineVariant),
                colors = ButtonDefaults.outlinedButtonColors(
                    contentColor = palette.onSurfaceVariant,
                ),
                modifier = Modifier.weight(1f),
            ) {
                Text(strings.actionDeclineUpgrade, maxLines = 1, overflow = TextOverflow.Ellipsis, fontSize = 12.5.sp)
            }
            Button(
                onClick = onAccept,
                shape = CircleShape,
                colors = ButtonDefaults.buttonColors(
                    containerColor = palette.primary,
                    contentColor = palette.onPrimary,
                ),
                elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                modifier = Modifier.weight(1f),
            ) {
                Icon(
                    imageVector = BlinkIcons.ShieldCheck,
                    contentDescription = null,
                    modifier = Modifier.size(15.dp),
                )
                Spacer(Modifier.size(6.dp))
                Text(strings.actionAcceptUpgrade, maxLines = 1, overflow = TextOverflow.Ellipsis, fontSize = 12.5.sp)
            }
        }
    }
}

