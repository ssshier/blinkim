package dev.blinkim.android.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.TextButton
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.formatStorageBytes
import dev.blinkim.android.ui.components.BlinkSegmentedControl
import dev.blinkim.android.ui.components.BlinkSegmentedOption
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.GlassHeader
import dev.blinkim.android.ui.components.GlassTextField
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.DshAccent
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import dev.blinkim.android.ui.theme.ThemeMode

@Composable
internal fun SettingsTransportCard(
    state: BlinkUiState,
    onToggleAutoClipboard: (Boolean) -> Unit,
    onToggleKeepAlive: (Boolean) -> Unit,
    onCleanCache: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    GlassCard(
        modifier = Modifier.fillMaxWidth(),
        cornerRadius = 18.dp,
        contentPadding = 16.dp,
    ) {
        Text(
            text = strings.settingsTransportTitle,
            style = MaterialTheme.typography.titleMedium,
            color = palette.onSurface,
        )
        Spacer(Modifier.height(12.dp))

        // Auto Clipboard Sync Switch
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = strings.settingsAutoSync,
                    style = MaterialTheme.typography.titleSmall,
                    color = palette.onSurface,
                )
                Text(
                    text = strings.settingsAutoSyncDesc,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.onSurfaceVariant,
                )
            }
            Switch(
                checked = state.autoClipboardSync,
                onCheckedChange = onToggleAutoClipboard,
                colors = SwitchDefaults.colors(
                    checkedThumbColor = palette.onPrimary,
                    checkedTrackColor = palette.primary,
                ),
            )
        }

        HorizontalDivider(
            modifier = Modifier.padding(vertical = 10.dp),
            color = palette.outlineVariant,
        )

        // Background Keep-Alive Foreground Service Switch (opt-in)
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = strings.settingsKeepAlive,
                    style = MaterialTheme.typography.titleSmall,
                    color = palette.onSurface,
                )
                Text(
                    text = strings.settingsKeepAliveDesc,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.onSurfaceVariant,
                )
            }
            Switch(
                checked = state.keepAliveEnabled,
                onCheckedChange = onToggleKeepAlive,
                colors = SwitchDefaults.colors(
                    checkedThumbColor = palette.onPrimary,
                    checkedTrackColor = palette.primary,
                ),
            )
        }

        KeepAliveHealthStrip()

        HorizontalDivider(
            modifier = Modifier.padding(vertical = 10.dp),
            color = palette.outlineVariant,
        )

        // QUIC Listen Port + mDNS Active Status
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = strings.settingsQuicPort,
                    style = MaterialTheme.typography.titleSmall,
                    color = palette.onSurface,
                )
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(7.dp)
                            .clip(CircleShape)
                            .background(palette.success),
                    )
                    Text(
                        text = strings.mdnsActive,
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.success,
                    )
                }
            }
            Text(
                text = ":${state.localPort}",
                fontSize = 13.sp,
                fontFamily = FontFamily.Monospace,
                fontWeight = FontWeight.SemiBold,
                color = palette.primary,
            )
        }

        HorizontalDivider(
            modifier = Modifier.padding(vertical = 10.dp),
            color = palette.outlineVariant,
        )

        // Auto-download threshold
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = strings.settingsAutoDl,
                style = MaterialTheme.typography.titleSmall,
                color = palette.onSurface,
            )
            Text(
                text = "25 MB",
                fontSize = 12.5.sp,
                fontFamily = FontFamily.Monospace,
                fontWeight = FontWeight.Medium,
                color = palette.onSurfaceVariant,
            )
        }

        HorizontalDivider(
            modifier = Modifier.padding(vertical = 10.dp),
            color = palette.outlineVariant,
        )

        // Encrypted Storage Status
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = strings.settingsStorage,
                style = MaterialTheme.typography.bodySmall,
                color = palette.onSurfaceVariant,
                modifier = Modifier.weight(1f).padding(end = 8.dp),
            )
            StatusBadgePill(
                text = strings.stateEncryptedOk,
                containerColor = palette.badgeBg(palette.success),
                contentColor = palette.success,
                icon = BlinkIcons.Lock,
            )
        }

        HorizontalDivider(
            modifier = Modifier.padding(vertical = 10.dp),
            color = palette.outlineVariant,
        )

        // Managed Blob Cache Stats & Manual Cleanup
        val stats = state.storageStats
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                Text(
                    text = strings.settingsStorageCache,
                    style = MaterialTheme.typography.titleSmall,
                    color = palette.onSurface,
                )
                val summary = if (stats != null) {
                    "${strings.settingsStorageManaged}: ${formatStorageBytes(stats.managedBytes)} (${stats.managedBlobs}) · " +
                        "${strings.settingsStorageOrphans}: ${formatStorageBytes(stats.orphanManagedBytes)} · " +
                        "${strings.settingsStorageExternal}: ${formatStorageBytes(stats.externalBytes)}"
                } else {
                    "—"
                }
                Text(
                    text = summary,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.onSurfaceVariant,
                )
            }
            OutlinedButton(
                onClick = onCleanCache,
                enabled = !state.isCleaningCache,
                shape = CircleShape,
                border = BorderStroke(0.5.dp, palette.outlineVariant),
                colors = ButtonDefaults.outlinedButtonColors(
                    containerColor = palette.controlTrack,
                    contentColor = palette.onSurface,
                ),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp),
            ) {
                if (state.isCleaningCache) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(14.dp),
                        strokeWidth = 2.dp,
                        color = palette.primary,
                    )
                } else {
                    Text(
                        text = strings.actionCleanCache,
                        style = MaterialTheme.typography.labelMedium,
                        color = palette.onSurface,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}
