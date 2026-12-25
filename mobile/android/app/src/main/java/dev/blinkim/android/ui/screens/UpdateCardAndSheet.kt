package dev.blinkim.android.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.formatBytes
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import uniffi.blink_ffi.FfiUpdateStateKind
import uniffi.blink_ffi.FfiUpdateStatusSnapshot

@Composable
internal fun SettingsUpdateCard(
    state: BlinkUiState,
    onToggleAutoCheck: (Boolean) -> Unit,
    onCheckForUpdates: () -> Unit,
    onStartDownload: () -> Unit,
    onCancelDownload: () -> Unit,
    onInstallUpdate: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val u = LocalBlinkStrings.current.update
    val status = state.updateStatus
    val isChecking = status.kind == FfiUpdateStateKind.CHECKING

    GlassCard(modifier = Modifier.fillMaxWidth(), cornerRadius = 18.dp, contentPadding = 16.dp) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(u.title, style = MaterialTheme.typography.titleMedium, color = palette.onSurface)
                Spacer(Modifier.height(2.dp))
                Text(
                    text = u.currentVersion(state.appVersionName.ifBlank { "0.0.0" }),
                    fontSize = 12.sp,
                    style = TextStyle(fontFeatureSettings = "tnum"),
                    color = palette.onSurfaceVariant,
                )
            }
            when (status.kind) {
                FfiUpdateStateKind.AVAILABLE -> status.info?.let {
                    StatusBadgePill(u.availableBadge(it.version), palette.tintSoft, palette.primary, BlinkIcons.Download)
                }
                FfiUpdateStateKind.READY_TO_INSTALL -> {
                    val ver = status.info?.version ?: status.pending?.version.orEmpty()
                    StatusBadgePill(
                        text = if (ver.isNotBlank()) "v$ver" else u.installButton,
                        containerColor = palette.badgeBg(palette.success),
                        contentColor = palette.success,
                        icon = BlinkIcons.Check,
                    )
                }
                else -> Unit
            }
        }
        Spacer(Modifier.height(6.dp))
        Text(u.privacyNote, style = MaterialTheme.typography.bodySmall, color = palette.onSurfaceVariant)
        HorizontalDivider(modifier = Modifier.padding(vertical = 10.dp), color = palette.outlineVariant)

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(u.autoCheckLabel, style = MaterialTheme.typography.titleSmall, color = palette.onSurface, modifier = Modifier.weight(1f).padding(end = 10.dp))
            Switch(
                checked = state.autoCheckUpdates,
                onCheckedChange = onToggleAutoCheck,
                colors = SwitchDefaults.colors(checkedThumbColor = palette.onPrimary, checkedTrackColor = palette.primary),
            )
        }
        Spacer(Modifier.height(10.dp))
        UpdateStatusBody(
            status = status,
            checkedUpToDate = state.updateCheckedUpToDate,
            onCheckForUpdates = onCheckForUpdates,
            onStartDownload = onStartDownload,
            onCancelDownload = onCancelDownload,
            onInstallUpdate = onInstallUpdate,
        )
        if (status.kind != FfiUpdateStateKind.DOWNLOADING && !(status.kind == FfiUpdateStateKind.FAILED && status.manual)) {
            Spacer(Modifier.height(10.dp))
            OutlinedButton(
                onClick = onCheckForUpdates,
                enabled = state.isReady && !isChecking,
                shape = CircleShape,
                border = BorderStroke(0.75.dp, palette.outlineVariant),
                colors = ButtonDefaults.outlinedButtonColors(containerColor = palette.controlTrack, contentColor = palette.onSurface),
                contentPadding = PaddingValues(horizontal = 16.dp, vertical = 10.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                if (isChecking) {
                    CircularProgressIndicator(modifier = Modifier.size(15.dp), strokeWidth = 2.dp, color = palette.primary)
                    Spacer(Modifier.size(8.dp))
                    Text(u.checkingLabel, fontWeight = FontWeight.Medium)
                } else {
                    Icon(BlinkIcons.RefreshCw, contentDescription = null, modifier = Modifier.size(15.dp))
                    Spacer(Modifier.size(6.dp))
                    Text(u.checkButton, fontWeight = FontWeight.Medium)
                }
            }
        }
    }
}

@Composable
private fun UpdateStatusBody(
    status: FfiUpdateStatusSnapshot,
    checkedUpToDate: Boolean,
    onCheckForUpdates: () -> Unit,
    onStartDownload: () -> Unit,
    onCancelDownload: () -> Unit,
    onInstallUpdate: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val u = strings.update

    when (status.kind) {
        FfiUpdateStateKind.IDLE -> if (checkedUpToDate) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Icon(BlinkIcons.Check, contentDescription = null, tint = palette.success, modifier = Modifier.size(15.dp))
                Text(u.statusUpToDate, style = MaterialTheme.typography.bodySmall, color = palette.success)
            }
        }
        FfiUpdateStateKind.CHECKING -> Unit
        FfiUpdateStateKind.AVAILABLE -> {
            val info = status.info ?: return
            UpdateStatusBox(bg = palette.surfaceLow, border = palette.tintBorder) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                    Text(u.availableBadge(info.version), style = MaterialTheme.typography.titleSmall, color = palette.primary)
                    Text(
                        formatBytes(info.sizeBytes),
                        fontSize = 11.5.sp,
                        style = TextStyle(fontFeatureSettings = "tnum"),
                        color = palette.onSurfaceVariant,
                    )
                }
                val notes = parseConciseReleaseNotes(info.releaseNotes)
                if (notes.isNotEmpty()) {
                    ReleaseNotesBulletList(notes = notes)
                }
                UpdatePrimaryButton(u.updateButton, BlinkIcons.Download, onStartDownload)
            }
        }
        FfiUpdateStateKind.DOWNLOADING -> {
            val total = status.totalBytes
            val downloaded = status.downloadedBytes
            val progressText = if (total > 0uL) "${formatBytes(downloaded)} / ${formatBytes(total)}" else formatBytes(downloaded)
            UpdateStatusBox(bg = palette.surfaceLow, border = palette.outlineVariant) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                    Text(u.downloadingLabel(status.info?.version.orEmpty()), style = MaterialTheme.typography.titleSmall, color = palette.onSurface, modifier = Modifier.weight(1f))
                    Text(
                        progressText,
                        fontSize = 11.5.sp,
                        style = TextStyle(fontFeatureSettings = "tnum"),
                        color = palette.onSurfaceVariant,
                    )
                }
                val barMod = Modifier.fillMaxWidth().height(6.dp).clip(CircleShape)
                if (total > 0uL) {
                    val p = (downloaded.toDouble() / total.toDouble()).toFloat().coerceIn(0f, 1f)
                    LinearProgressIndicator(
                        progress = { p },
                        modifier = barMod,
                        color = palette.primary,
                        trackColor = palette.controlTrack,
                        gapSize = 0.dp,
                        drawStopIndicator = {},
                    )
                } else {
                    LinearProgressIndicator(
                        modifier = barMod,
                        color = palette.primary,
                        trackColor = palette.controlTrack,
                        gapSize = 0.dp,
                    )
                }
                OutlinedButton(
                    onClick = onCancelDownload,
                    shape = CircleShape,
                    border = BorderStroke(0.75.dp, palette.outlineVariant),
                    colors = ButtonDefaults.outlinedButtonColors(containerColor = palette.controlTrack, contentColor = palette.onSurface),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Icon(BlinkIcons.X, contentDescription = null, modifier = Modifier.size(15.dp))
                    Spacer(Modifier.size(6.dp))
                    Text(strings.actionCancel, fontWeight = FontWeight.Medium)
                }
            }
        }
        FfiUpdateStateKind.READY_TO_INSTALL -> {
            UpdateStatusBox(bg = palette.badgeBg(palette.success), border = palette.success.copy(alpha = 0.35f)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Icon(BlinkIcons.ShieldCheck, contentDescription = null, tint = palette.success, modifier = Modifier.size(16.dp))
                    Text(u.readyNotice, style = MaterialTheme.typography.titleSmall, color = palette.onSurface)
                }
                val notes = parseConciseReleaseNotes(status.info?.releaseNotes)
                if (notes.isNotEmpty()) {
                    ReleaseNotesBulletList(notes = notes)
                }
                UpdatePrimaryButton(u.installButton, BlinkIcons.Download, onInstallUpdate)
            }
        }
        FfiUpdateStateKind.FAILED -> if (status.manual) {
            val errMsg = status.errorMessage.orEmpty().ifBlank { strings.toastActionFailed }
            UpdateStatusBox(bg = palette.badgeBg(palette.error), border = palette.error.copy(alpha = 0.35f)) {
                Row(verticalAlignment = Alignment.Top, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Icon(BlinkIcons.CircleAlert, contentDescription = null, tint = palette.error, modifier = Modifier.padding(top = 1.dp).size(16.dp))
                    Text(u.failedMessage(errMsg), style = MaterialTheme.typography.bodySmall, color = palette.onSurface, modifier = Modifier.weight(1f))
                }
                UpdatePrimaryButton(u.retryButton, BlinkIcons.RefreshCw, onCheckForUpdates)
            }
        }
    }
}

@Composable
private fun UpdateStatusBox(bg: Color, border: Color, content: @Composable ColumnScope.() -> Unit) {
    val shape = RoundedCornerShape(14.dp)
    Column(
        modifier = Modifier.fillMaxWidth().clip(shape).background(bg).border(0.5.dp, border, shape).padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
        content = content,
    )
}

@Composable
private fun UpdatePrimaryButton(label: String, icon: ImageVector, onClick: () -> Unit) {
    val palette = LocalBlinkPalette.current
    Button(
        onClick = onClick,
        shape = CircleShape,
        colors = ButtonDefaults.buttonColors(containerColor = palette.primary, contentColor = palette.onPrimary),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Icon(icon, contentDescription = null, modifier = Modifier.size(16.dp))
        Spacer(Modifier.size(6.dp))
        Text(label, fontWeight = FontWeight.Medium)
    }
}
