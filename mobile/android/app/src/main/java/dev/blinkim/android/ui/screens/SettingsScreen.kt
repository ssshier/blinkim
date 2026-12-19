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
import androidx.compose.material3.OutlinedTextField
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
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.GlassHeader
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.DshAccent
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import dev.blinkim.android.ui.theme.ThemeMode

@Composable
fun SettingsScreen(
    state: BlinkUiState,
    onSetDeviceName: (String?) -> Unit,
    onSelectThemeMode: (ThemeMode) -> Unit,
    onSelectAccent: (DshAccent) -> Unit,
    onSelectLocale: (BlinkLocale) -> Unit,
    onToggleAutoClipboard: (Boolean) -> Unit,
    onCopyFingerprint: () -> Unit,
    onToggleKeepAlive: (Boolean) -> Unit = {},
    onRefreshStorageStats: () -> Unit = {},
    onCleanCache: () -> Unit = {},
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

    LaunchedEffect(Unit) {
        onRefreshStorageStats()
    }

    Column(modifier = Modifier.fillMaxSize()) {
        GlassHeader(
            title = strings.settingsTitle,
            badgeText = state.selfFingerprint,
        )

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 104.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // 1. Self Identity Glass Card (matching reference _1)
            item(key = "self_identity") {
                var draft by rememberSaveable(state.deviceName) { mutableStateOf(state.deviceName) }
                val name = draft.trim()
                val valid = name.codePointCount(0, name.length) in 1..60 && name.none { it.isISOControl() }
                GlassCard(
                    modifier = Modifier.fillMaxWidth(),
                    cornerRadius = 18.dp,
                    contentPadding = 16.dp,
                ) {
                    Text(
                        text = strings.settingsIdentityTitle,
                        style = MaterialTheme.typography.labelMedium,
                        color = palette.primary,
                    )
                    Spacer(Modifier.height(10.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(44.dp)
                                .clip(CircleShape)
                                .background(palette.primaryContainer),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = BlinkIcons.Smartphone,
                                contentDescription = null,
                                tint = palette.primary,
                                modifier = Modifier.size(22.dp),
                            )
                        }
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = state.deviceName,
                                style = MaterialTheme.typography.titleMedium,
                                color = palette.onSurface,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = "Ed25519 · ${state.selfFingerprint}",
                                fontSize = 12.sp,
                                fontFamily = FontFamily.Monospace,
                                color = palette.onSurfaceVariant,
                            )
                        }
                        Icon(
                            imageVector = BlinkIcons.ShieldCheck,
                            contentDescription = null,
                            tint = palette.success,
                            modifier = Modifier.size(22.dp),
                        )
                    }
                    Spacer(Modifier.height(14.dp))
                    OutlinedTextField(
                        value = draft,
                        onValueChange = { draft = it },
                        label = { Text(strings.deviceNameLabel) },
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                        isError = state.isReady && !valid,
                        enabled = state.isReady,
                    )
                    if (state.isReady && !valid) {
                        Text(strings.invalidName, color = MaterialTheme.colorScheme.error)
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.End,
                    ) {
                        TextButton(
                            enabled = state.isReady,
                            onClick = {
                                draft = state.deviceName
                                onSetDeviceName(null)
                            },
                        ) { Text(strings.resetName) }
                        TextButton(
                            enabled = state.isReady && valid && name != state.deviceName,
                            onClick = { onSetDeviceName(name) },
                        ) { Text(strings.saveName) }
                    }
                    Button(
                        onClick = onCopyFingerprint,
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = palette.primaryContainer,
                            contentColor = palette.onPrimaryContainer,
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Icon(
                            imageVector = BlinkIcons.Copy,
                            contentDescription = null,
                            modifier = Modifier.size(15.dp),
                        )
                        Spacer(Modifier.size(6.dp))
                        Text(strings.actionCopyFp, fontWeight = FontWeight.Medium)
                    }
                }
            }

            // 2. Appearance & 6 Accents Glass Card (aligned with PC theme.rs)
            item(key = "appearance_card") {
                GlassCard(
                    modifier = Modifier.fillMaxWidth(),
                    cornerRadius = 18.dp,
                    contentPadding = 16.dp,
                ) {
                    Text(
                        text = strings.settingsThemeTitle,
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.onSurface,
                    )
                    Spacer(Modifier.height(3.dp))
                    Text(
                        text = strings.settingsThemeDesc,
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(12.dp))

                    // 3-Segment Theme Mode Selector (Light / Dark / System)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(CircleShape)
                            .background(palette.surfaceContainer)
                            .border(0.5.dp, palette.outlineVariant, CircleShape)
                            .padding(4.dp),
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        ThemeModeSegment(
                            label = strings.modeLight,
                            icon = BlinkIcons.Sun,
                            selected = state.themeMode == ThemeMode.LIGHT,
                            onClick = { onSelectThemeMode(ThemeMode.LIGHT) },
                            modifier = Modifier.weight(1f),
                        )
                        ThemeModeSegment(
                            label = strings.modeDark,
                            icon = BlinkIcons.Moon,
                            selected = state.themeMode == ThemeMode.DARK,
                            onClick = { onSelectThemeMode(ThemeMode.DARK) },
                            modifier = Modifier.weight(1f),
                        )
                        ThemeModeSegment(
                            label = strings.modeSystem,
                            icon = BlinkIcons.SunMoon,
                            selected = state.themeMode == ThemeMode.SYSTEM,
                            onClick = { onSelectThemeMode(ThemeMode.SYSTEM) },
                            modifier = Modifier.weight(1f),
                        )
                    }

                    Spacer(Modifier.height(14.dp))

                    // 6 Accent Swatches (2 rows x 3 columns)
                    val accents = DshAccent.entries
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        accents.chunked(3).forEach { rowAccents ->
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                rowAccents.forEach { acc ->
                                    val selected = state.accent == acc
                                    val dotColor = if (palette.isDark) acc.swatchDark else acc.swatchLight
                                    Row(
                                        modifier = Modifier
                                            .weight(1f)
                                            .clip(RoundedCornerShape(12.dp))
                                            .background(
                                                if (selected) palette.primaryContainer.copy(alpha = 0.85f)
                                                else palette.surfaceContainer.copy(alpha = 0.72f)
                                            )
                                            .border(
                                                width = if (selected) 1.5.dp else 0.5.dp,
                                                color = if (selected) palette.primary else palette.outlineVariant,
                                                shape = RoundedCornerShape(12.dp),
                                            )
                                            .clickable { onSelectAccent(acc) }
                                            .padding(horizontal = 8.dp, vertical = 9.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        Box(
                                            modifier = Modifier
                                                .size(16.dp)
                                                .clip(CircleShape)
                                                .background(dotColor),
                                            contentAlignment = Alignment.Center,
                                        ) {
                                            if (selected) {
                                                Icon(
                                                    imageVector = BlinkIcons.Check,
                                                    contentDescription = null,
                                                    tint = palette.onPrimary,
                                                    modifier = Modifier.size(11.dp),
                                                )
                                            }
                                        }
                                        Text(
                                            text = strings.accentName(acc).substringBefore(" "),
                                            fontSize = 11.5.sp,
                                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                                            color = if (selected) palette.onPrimaryContainer else palette.onSurface,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 3. Multi-Language Selector (4 PC locales: zh-CN, en-US, ja-JP, ko-KR)
            item(key = "language_card") {
                GlassCard(
                    modifier = Modifier.fillMaxWidth(),
                    cornerRadius = 18.dp,
                    contentPadding = 16.dp,
                ) {
                    Text(
                        text = strings.settingsLangTitle,
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.onSurface,
                    )
                    Spacer(Modifier.height(3.dp))
                    Text(
                        text = strings.settingsLangDesc,
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(12.dp))

                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        BlinkLocale.entries.chunked(2).forEach { rowLocales ->
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                rowLocales.forEach { loc ->
                                    val selected = state.locale == loc
                                    Row(
                                        modifier = Modifier
                                            .weight(1f)
                                            .clip(RoundedCornerShape(12.dp))
                                            .background(
                                                if (selected) palette.primaryContainer.copy(alpha = 0.9f)
                                                else palette.surfaceContainer.copy(alpha = 0.72f)
                                            )
                                            .border(
                                                width = if (selected) 1.5.dp else 0.5.dp,
                                                color = if (selected) palette.primary else palette.outlineVariant,
                                                shape = RoundedCornerShape(12.dp),
                                            )
                                            .clickable { onSelectLocale(loc) }
                                            .padding(horizontal = 12.dp, vertical = 10.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                    ) {
                                        Text(
                                            text = loc.nativeName,
                                            fontSize = 13.sp,
                                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                                            color = if (selected) palette.onPrimaryContainer else palette.onSurface,
                                        )
                                        Box(
                                            modifier = Modifier
                                                .clip(CircleShape)
                                                .background(
                                                    if (selected) palette.primary else palette.surfaceHigh
                                                )
                                                .padding(horizontal = 6.dp, vertical = 2.dp),
                                        ) {
                                            Text(
                                                text = loc.shortCode,
                                                fontSize = 10.sp,
                                                fontWeight = FontWeight.Bold,
                                                color = if (selected) palette.onPrimary else palette.onSurfaceVariant,
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 4. LAN Transport & Encrypted Storage Policy Card
            item(key = "transport_card") {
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
                            containerColor = palette.success.copy(alpha = 0.15f),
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
                            border = BorderStroke(1.dp, palette.outlineVariant),
                            colors = ButtonDefaults.outlinedButtonColors(
                                containerColor = palette.surfaceLow,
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
        }
    }
}

@Composable
private fun ThemeModeSegment(
    label: String,
    icon: ImageVector,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val palette = LocalBlinkPalette.current
    Row(
        modifier = modifier
            .clip(CircleShape)
            .background(if (selected) palette.primary else palette.surfaceContainer)
            .clickable(onClick = onClick)
            .padding(horizontal = 6.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = if (selected) palette.onPrimary else palette.onSurfaceVariant,
            modifier = Modifier.size(14.dp),
        )
        Spacer(Modifier.size(4.dp))
        Text(
            text = label,
            fontSize = 11.sp,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
            color = if (selected) palette.onPrimary else palette.onSurfaceVariant,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
