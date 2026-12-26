package dev.blinkim.android.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.BlinkViewModel
import dev.blinkim.android.formatBytes
import dev.blinkim.android.ui.components.GlassDialog
import dev.blinkim.android.ui.components.GlassDialogSection
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import uniffi.blink_ffi.FfiUpdateStateKind
import uniffi.blink_ffi.FfiUpdateStatusSnapshot

/**
 * Splits concise release notes into clean bullet lines, stripping raw Markdown headings (`#`, `###`)
 * and bullet prefixes so in-app dialogs stay readable without raw Markdown tokens.
 */
internal fun parseConciseReleaseNotes(raw: String?): List<String> =
    raw.orEmpty()
        .lineSequence()
        .map { it.trim() }
        .filter { it.isNotEmpty() && !it.startsWith("#") }
        .map { line ->
            when {
                line.startsWith("- ") -> line.removePrefix("- ").trim()
                line.startsWith("* ") -> line.removePrefix("* ").trim()
                line.startsWith("• ") -> line.removePrefix("• ").trim()
                else -> line
            }
        }
        .filter { it.isNotEmpty() }
        .toList()

@Composable
internal fun UpdatePromptDialogHost(
    state: BlinkUiState,
    vm: BlinkViewModel,
    suppressed: Boolean = false,
) {
    if (!state.isReady || !state.showUpdateDialog || suppressed) return
    val status = state.updateStatus
    if (status.kind == FfiUpdateStateKind.IDLE || status.kind == FfiUpdateStateKind.CHECKING) return

    AppUpdateDialog(
        currentVersion = state.appVersionName.ifBlank { "0.0.0" },
        status = status,
        onDismiss = vm.updater::closeUpdateDialog,
        onLater = vm.updater::dismissUpdateForLater,
        onStartDownload = vm.updater::startDownload,
        onCancelDownload = vm.updater::cancelDownload,
        onInstallUpdate = vm.updater::installVerifiedUpdate,
        onRetry = { vm.updater.checkForUpdates(manual = true) },
    )
}

@Composable
internal fun AppUpdateDialog(
    currentVersion: String,
    status: FfiUpdateStatusSnapshot,
    onDismiss: () -> Unit,
    onLater: () -> Unit,
    onStartDownload: () -> Unit,
    onCancelDownload: () -> Unit,
    onInstallUpdate: () -> Unit,
    onRetry: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val u = strings.update
    val targetVersion = status.info?.version ?: status.pending?.version.orEmpty()
    val sizeBytes = status.info?.sizeBytes ?: status.pending?.sizeBytes ?: 0uL
    val notes = parseConciseReleaseNotes(status.info?.releaseNotes)

    val title = when (status.kind) {
        FfiUpdateStateKind.AVAILABLE -> u.dialogTitleAvailable
        FfiUpdateStateKind.DOWNLOADING -> u.dialogTitleDownloading
        FfiUpdateStateKind.READY_TO_INSTALL -> u.dialogTitleReady
        FfiUpdateStateKind.FAILED -> u.dialogTitleFailed
        else -> u.title
    }

    GlassDialog(
        onDismissRequest = onDismiss,
        title = title,
        subtitle = if (targetVersion.isNotBlank()) {
            {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    StatusBadgePill(
                        text = "v$currentVersion → v$targetVersion",
                        containerColor = palette.tintSoft,
                        contentColor = palette.primary,
                    )
                    if (sizeBytes > 0uL) {
                        Text(
                            text = formatBytes(sizeBytes),
                            fontSize = 11.5.sp,
                            style = TextStyle(fontFeatureSettings = "tnum"),
                            color = palette.onSurfaceVariant,
                        )
                    }
                }
            }
        } else null,
        showCloseButton = true,
        contentSpacing = 12.dp,
        footer = {
            when (status.kind) {
                FfiUpdateStateKind.AVAILABLE -> {
                    UpdateDialogSecondaryButton(u.laterButton, onLater, Modifier.weight(1f))
                    UpdateDialogPrimaryButton(u.updateButton, BlinkIcons.Download, onStartDownload, Modifier.weight(1f))
                }
                FfiUpdateStateKind.DOWNLOADING -> {
                    UpdateDialogSecondaryButton(strings.actionCancel, onCancelDownload, Modifier.weight(1f))
                    UpdateDialogPrimaryButton(u.backgroundButton, null, onDismiss, Modifier.weight(1f))
                }
                FfiUpdateStateKind.READY_TO_INSTALL -> {
                    UpdateDialogSecondaryButton(u.laterButton, onLater, Modifier.weight(1f))
                    UpdateDialogPrimaryButton(u.installButton, BlinkIcons.Download, onInstallUpdate, Modifier.weight(1f))
                }
                FfiUpdateStateKind.FAILED -> {
                    UpdateDialogSecondaryButton(strings.actionCancel, onDismiss, Modifier.weight(1f))
                    UpdateDialogPrimaryButton(u.retryButton, BlinkIcons.RefreshCw, onRetry, Modifier.weight(1f))
                }
                else -> Unit
            }
        },
    ) {
        when (status.kind) {
            FfiUpdateStateKind.DOWNLOADING -> {
                val total = status.totalBytes
                val downloaded = status.downloadedBytes
                val progressText = if (total > 0uL) {
                    val pct = ((downloaded.toDouble() / total.toDouble()).coerceIn(0.0, 1.0) * 100.0).toInt()
                    "${formatBytes(downloaded)} / ${formatBytes(total)} ($pct%)"
                } else {
                    formatBytes(downloaded)
                }
                GlassDialogSection(contentPadding = PaddingValues(12.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(u.dialogTitleDownloading, style = MaterialTheme.typography.titleSmall, color = palette.onSurface)
                        Text(
                            text = progressText,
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
                }
            }
            FfiUpdateStateKind.READY_TO_INSTALL -> {
                val shape = RoundedCornerShape(14.dp)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(shape)
                        .background(palette.badgeBg(palette.success))
                        .border(0.5.dp, palette.success.copy(alpha = 0.35f), shape)
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(BlinkIcons.ShieldCheck, contentDescription = null, tint = palette.success, modifier = Modifier.size(16.dp))
                    Text(u.readyNotice, style = MaterialTheme.typography.bodyMedium, color = palette.onSurface)
                }
            }
            FfiUpdateStateKind.FAILED -> {
                val shape = RoundedCornerShape(14.dp)
                val errMsg = status.errorMessage.orEmpty().ifBlank { strings.toastActionFailed }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(shape)
                        .background(palette.badgeBg(palette.error))
                        .border(0.5.dp, palette.error.copy(alpha = 0.35f), shape)
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.Top,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(BlinkIcons.CircleAlert, contentDescription = null, tint = palette.error, modifier = Modifier.padding(top = 1.dp).size(16.dp))
                    Text(u.failedMessage(errMsg), style = MaterialTheme.typography.bodySmall, color = palette.onSurface)
                }
            }
            else -> Unit
        }

        if (notes.isNotEmpty() && status.kind != FfiUpdateStateKind.FAILED) {
            GlassDialogSection(contentPadding = PaddingValues(12.dp)) {
                Text(
                    text = u.releaseNotesTitle,
                    style = MaterialTheme.typography.labelMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = palette.onSurfaceVariant,
                )
                ReleaseNotesBulletList(notes = notes)
            }
        }
    }
}

@Composable
internal fun ReleaseNotesBulletList(notes: List<String>) {
    val palette = LocalBlinkPalette.current
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        notes.forEach { item ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.Top,
            ) {
                Box(
                    modifier = Modifier
                        .padding(top = 6.dp)
                        .size(5.dp)
                        .clip(CircleShape)
                        .background(palette.primary),
                )
                Text(
                    text = item,
                    style = MaterialTheme.typography.bodySmall.copy(lineHeight = 18.sp),
                    color = palette.onSurface,
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}

@Composable
private fun UpdateDialogSecondaryButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val palette = LocalBlinkPalette.current
    OutlinedButton(
        onClick = onClick,
        shape = CircleShape,
        modifier = modifier.height(42.dp),
        colors = ButtonDefaults.outlinedButtonColors(
            containerColor = palette.controlTrack,
            contentColor = palette.onSurface,
        ),
        border = BorderStroke(0.5.dp, palette.outlineVariant),
        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 0.dp),
    ) {
        Text(label, fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun UpdateDialogPrimaryButton(
    label: String,
    icon: androidx.compose.ui.graphics.vector.ImageVector?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val palette = LocalBlinkPalette.current
    Button(
        onClick = onClick,
        shape = CircleShape,
        modifier = modifier.height(42.dp),
        colors = ButtonDefaults.buttonColors(
            containerColor = palette.primary,
            contentColor = palette.onPrimary,
        ),
        elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 0.dp),
    ) {
        if (icon != null) {
            Icon(icon, contentDescription = null, modifier = Modifier.size(15.dp))
            Spacer(Modifier.width(5.dp))
        }
        Text(label, fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
