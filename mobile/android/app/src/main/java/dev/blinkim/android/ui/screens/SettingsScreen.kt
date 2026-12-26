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
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.ui.components.BlinkSegmentedControl
import dev.blinkim.android.ui.components.BlinkSegmentedOption
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.GlassHeader
import dev.blinkim.android.ui.components.GlassTextField
import dev.blinkim.android.ui.components.WarningNoticeBanner
import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.icons.BlinkIcons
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
    onOpenAppBackup: () -> Unit = {},
    onToggleAutoCheckUpdates: (Boolean) -> Unit = {},
    onCheckForUpdates: () -> Unit = {},
    onStartUpdateDownload: () -> Unit = {},
    onCancelUpdateDownload: () -> Unit = {},
    onInstallUpdate: () -> Unit = {},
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
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 104.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            // ── Section 1: General & Appearance ───────────────────────────
            item(key = "sec_general") { SettingsSectionHeader(strings.settingsCatGeneral) }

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

                    BlinkSegmentedControl(
                        options = listOf(
                            BlinkSegmentedOption(ThemeMode.LIGHT, strings.modeLight, BlinkIcons.Sun),
                            BlinkSegmentedOption(ThemeMode.DARK, strings.modeDark, BlinkIcons.Moon),
                            BlinkSegmentedOption(ThemeMode.SYSTEM, strings.modeSystem, BlinkIcons.SunMoon),
                        ),
                        selected = state.themeMode,
                        onSelect = onSelectThemeMode,
                    )

                    Spacer(Modifier.height(14.dp))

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
                                            .background(if (selected) palette.tintSoft else palette.surfaceLow)
                                            .border(
                                                width = if (selected) 1.dp else 0.5.dp,
                                                color = if (selected) palette.tintBorder else palette.outlineVariant,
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
                                            text = strings.accentShortName(acc),
                                            fontSize = 11.5.sp,
                                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                                            color = if (selected) palette.primary else palette.onSurface,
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
                                            .background(if (selected) palette.tintSoft else palette.surfaceLow)
                                            .border(
                                                width = if (selected) 1.dp else 0.5.dp,
                                                color = if (selected) palette.tintBorder else palette.outlineVariant,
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
                                            color = if (selected) palette.primary else palette.onSurface,
                                        )
                                        Box(
                                            modifier = Modifier
                                                .clip(CircleShape)
                                                .background(if (selected) palette.primary else palette.surfaceHigh)
                                                .padding(horizontal = 6.dp, vertical = 2.dp),
                                        ) {
                                            Text(
                                                text = loc.shortCode,
                                                fontSize = 10.5.sp,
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

            // ── Section 2: Transfer & Sync ────────────────────────────────
            item(key = "sec_transfer") { SettingsSectionHeader(strings.settingsCatTransfer) }

            item(key = "transport_card") {
                SettingsTransportCard(
                    state = state,
                    onToggleAutoClipboard = onToggleAutoClipboard,
                    onToggleKeepAlive = onToggleKeepAlive,
                )
            }

            // ── Section 3: Storage & Backup ───────────────────────────────
            item(key = "sec_storage") { SettingsSectionHeader(strings.settingsCatStorage) }

            item(key = "storage_card") {
                SettingsStorageCard(
                    state = state,
                    onCleanCache = onCleanCache,
                )
            }

            item(key = "app_backup_card") {
                GlassCard(
                    modifier = Modifier.fillMaxWidth(),
                    cornerRadius = 18.dp,
                    contentPadding = 16.dp,
                ) {
                    Text(
                        text = strings.appBackupTitle,
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.onSurface,
                    )
                    Spacer(Modifier.height(3.dp))
                    Text(
                        text = strings.appBackupCardDesc,
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.onSurfaceVariant,
                    )
                    if (state.appBackupRestartRequired) {
                        Spacer(Modifier.height(8.dp))
                        WarningNoticeBanner(text = strings.appBackupRestartNotice)
                    }
                    Spacer(Modifier.height(12.dp))
                    Button(
                        onClick = onOpenAppBackup,
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = palette.primary,
                            contentColor = palette.onPrimary,
                        ),
                        elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                        modifier = Modifier.fillMaxWidth().height(42.dp),
                    ) {
                        Icon(BlinkIcons.Lock, contentDescription = null, modifier = Modifier.size(15.dp))
                        Spacer(Modifier.size(6.dp))
                        Text(strings.appBackupManageBtn, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                    }
                }
            }

            // ── Section 4: Identity & About ───────────────────────────────
            item(key = "sec_about") { SettingsSectionHeader(strings.settingsCatAbout) }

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
                                .background(palette.tintSoft),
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
                    Text(
                        text = strings.deviceNameLabel,
                        style = MaterialTheme.typography.labelMedium,
                        color = palette.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(5.dp))
                    GlassTextField(
                        value = draft,
                        onValueChange = { draft = it },
                        placeholder = strings.deviceNameLabel,
                        containerColor = palette.surfaceLow,
                    )
                    if (state.isReady && !valid) {
                        Spacer(Modifier.height(4.dp))
                        Text(strings.invalidName, color = palette.error, style = MaterialTheme.typography.bodySmall)
                    }
                    Spacer(Modifier.height(10.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                    ) {
                        OutlinedButton(
                            enabled = state.isReady,
                            onClick = {
                                draft = state.deviceName
                                onSetDeviceName(null)
                            },
                            shape = CircleShape,
                            border = BorderStroke(0.5.dp, palette.outlineVariant),
                            colors = ButtonDefaults.outlinedButtonColors(
                                containerColor = palette.controlTrack,
                                contentColor = palette.onSurface,
                            ),
                            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
                            modifier = Modifier.height(36.dp),
                        ) {
                            Text(strings.resetName, fontSize = 12.5.sp, fontWeight = FontWeight.Medium)
                        }
                        Button(
                            enabled = state.isReady && valid && name != state.deviceName,
                            onClick = { onSetDeviceName(name) },
                            shape = CircleShape,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = palette.primary,
                                contentColor = palette.onPrimary,
                            ),
                            elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 0.dp),
                            modifier = Modifier.height(36.dp),
                        ) {
                            Text(strings.saveName, fontSize = 12.5.sp, fontWeight = FontWeight.Medium)
                        }
                    }
                    Spacer(Modifier.height(10.dp))
                    OutlinedButton(
                        onClick = onCopyFingerprint,
                        shape = CircleShape,
                        border = BorderStroke(0.5.dp, palette.outlineVariant),
                        colors = ButtonDefaults.outlinedButtonColors(
                            containerColor = palette.controlTrack,
                            contentColor = palette.primary,
                        ),
                        modifier = Modifier.fillMaxWidth().height(42.dp),
                    ) {
                        Icon(
                            imageVector = BlinkIcons.Copy,
                            contentDescription = null,
                            modifier = Modifier.size(15.dp),
                        )
                        Spacer(Modifier.size(6.dp))
                        Text(strings.actionCopyFp, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                    }
                }
            }

            item(key = "app_update_card") {
                SettingsUpdateCard(
                    state = state,
                    onToggleAutoCheck = onToggleAutoCheckUpdates,
                    onCheckForUpdates = onCheckForUpdates,
                    onStartDownload = onStartUpdateDownload,
                    onCancelDownload = onCancelUpdateDownload,
                    onInstallUpdate = onInstallUpdate,
                )
            }
        }
    }
}
