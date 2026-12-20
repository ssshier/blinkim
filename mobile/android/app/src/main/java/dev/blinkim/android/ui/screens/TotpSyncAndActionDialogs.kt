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

@Composable
internal fun TotpSyncDevicesDialog(
    peers: List<FfiDeviceInfo>,
    onSyncNow: () -> Unit,
    onDismiss: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

    GlassDialog(
        onDismissRequest = onDismiss,
        title = strings.totpSyncTitle,
        showCloseButton = true,
        subtitle = {
            Text(
                text = strings.totpSyncDesc,
                style = MaterialTheme.typography.bodySmall,
                color = palette.onSurfaceVariant,
            )
        },
        footer = {
            OutlinedButton(
                onClick = onDismiss,
                shape = CircleShape,
                modifier = Modifier.weight(1f).height(42.dp),
                colors = ButtonDefaults.outlinedButtonColors(
                    containerColor = palette.controlTrack,
                    contentColor = palette.onSurface,
                ),
                border = BorderStroke(0.5.dp, palette.outlineVariant),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
            ) {
                Text(strings.actionClose, fontSize = 13.sp, fontWeight = FontWeight.Medium)
            }
            Button(
                onClick = onSyncNow,
                enabled = peers.isNotEmpty(),
                shape = CircleShape,
                modifier = Modifier.weight(1f).height(42.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = palette.primary,
                    contentColor = palette.onPrimary,
                    disabledContainerColor = palette.controlTrack,
                    disabledContentColor = palette.onSurfaceVariant.copy(alpha = 0.45f),
                ),
                elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
            ) {
                Icon(
                    imageVector = BlinkIcons.RefreshCw,
                    contentDescription = null,
                    modifier = Modifier.size(15.dp),
                )
                Spacer(modifier = Modifier.width(6.dp))
                Text(strings.totpSyncNow, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            }
        },
    ) {
        if (peers.isEmpty()) {
            GlassDialogSection(modifier = Modifier.fillMaxWidth()) {
                Text(
                    text = strings.totpSyncNone,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.onSurfaceVariant,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        } else {
            GlassDialogSection(
                modifier = Modifier.fillMaxWidth(),
                contentPadding = PaddingValues(0.dp),
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 300.dp)
                        .verticalScroll(rememberScrollState()),
                ) {
                    peers.forEachIndexed { index, dev ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            DeviceIconBadge(
                                icon = deviceOsIcon(dev.osName),
                                size = 34.dp,
                                iconSize = 17.dp,
                                containerColor = if (dev.online) {
                                    palette.tintSoft
                                } else {
                                    palette.surfaceHigh
                                },
                                contentColor = if (dev.online) palette.primary else palette.onSurfaceVariant,
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = dev.nickname,
                                    style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                                    color = palette.onSurface,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = dev.shortFingerprint,
                                    style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
                                    color = palette.onSurfaceVariant,
                                    maxLines = 1,
                                )
                            }
                            StatusBadgePill(
                                text = if (dev.online) strings.totpOnline else strings.totpOffline,
                                containerColor = if (dev.online) {
                                    palette.success.copy(alpha = 0.14f)
                                } else {
                                    palette.surfaceHigh
                                },
                                contentColor = if (dev.online) palette.success else palette.onSurfaceVariant,
                            )
                        }
                        if (index < peers.lastIndex) {
                            HorizontalDivider(
                                modifier = Modifier.padding(horizontal = 12.dp),
                                thickness = 0.5.dp,
                                color = palette.outlineVariant,
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun TotpEntryActionsDialog(
    entry: FfiTotpCodeView,
    onTogglePin: () -> Unit,
    onEdit: () -> Unit,
    onDelete: () -> Unit,
    onDismiss: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val title = entryDisplayTitle(entry)

    GlassDialog(
        onDismissRequest = onDismiss,
        title = title,
        showCloseButton = true,
        subtitle = if (entry.issuer.isNotBlank() && entry.account.isNotBlank()) {
            {
                Text(
                    text = entry.account,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.onSurfaceVariant,
                )
            }
        } else {
            null
        },
        footer = {
            OutlinedButton(
                onClick = onDismiss,
                shape = CircleShape,
                modifier = Modifier.fillMaxWidth().height(42.dp),
                colors = ButtonDefaults.outlinedButtonColors(
                    containerColor = palette.controlTrack,
                    contentColor = palette.onSurface,
                ),
                border = BorderStroke(0.5.dp, palette.outlineVariant),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
            ) {
                Text(strings.actionCancel, fontSize = 13.sp, fontWeight = FontWeight.Medium)
            }
        },
    ) {
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            DialogActionRow(
                icon = BlinkIcons.Pin,
                label = if (entry.pinned) strings.totpUnpin else strings.totpPin,
                tint = palette.onSurface,
                onClick = onTogglePin,
            )
            DialogActionRow(
                icon = BlinkIcons.SquarePen,
                label = strings.totpEdit,
                tint = palette.onSurface,
                onClick = onEdit,
            )
            DialogActionRow(
                icon = BlinkIcons.Trash2,
                label = strings.actionDelete,
                tint = palette.error,
                onClick = onDelete,
            )
        }
    }
}

@Composable
internal fun DialogActionRow(
    icon: ImageVector,
    label: String,
    tint: Color,
    onClick: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(palette.controlTrack)
            .border(0.5.dp, palette.subtleBorder(), RoundedCornerShape(14.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(18.dp),
        )
        Text(
            text = label,
            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
            color = tint,
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
internal fun FieldLabel(text: String) {
    val palette = LocalBlinkPalette.current
    Text(
        text = text,
        style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Medium),
        color = palette.onSurfaceVariant,
        modifier = Modifier.padding(bottom = 5.dp),
    )
}


@Composable
internal fun TotpDialogsHost(
    state: BlinkUiState,
    selfPeers: List<FfiDeviceInfo>,
    nowSec: Long,
    showSyncDialog: Boolean,
    onDismissSyncDialog: () -> Unit,
    showBackupDialog: Boolean,
    onDismissBackupDialog: () -> Unit,
    showManualAddDialog: Boolean,
    onDismissManualAdd: () -> Unit,
    actionTarget: FfiTotpCodeView?,
    onActionTargetChange: (FfiTotpCodeView?) -> Unit,
    editTarget: FfiTotpCodeView?,
    onEditTargetChange: (FfiTotpCodeView?) -> Unit,
    deleteTarget: FfiTotpCodeView?,
    onDeleteTargetChange: (FfiTotpCodeView?) -> Unit,
    onSyncNow: () -> Unit,
    onTogglePin: (ByteArray, Boolean) -> Unit,
    onAddManual: (String, String, String, FfiTotpAlgorithm, UByte, UInt, String) -> Unit,
    onUpdateEntry: (ByteArray, String, String, String, Boolean) -> Unit,
    onDeleteEntry: (ByteArray) -> Unit,
    onConfirmPreview: (String, String, String, Boolean) -> Unit,
    onDismissPreview: () -> Unit,
    onExportBackupToUri: (Uri, String, Boolean) -> Unit,
    onImportBackupFromUri: (Uri, String) -> Unit,
    onImportBatchText: (String) -> Unit,
    onExportUrisToClipboard: () -> Unit,
) {
    if (showSyncDialog) {
        TotpSyncDevicesDialog(
            peers = selfPeers,
            onSyncNow = {
                onSyncNow()
                onDismissSyncDialog()
            },
            onDismiss = { onDismissSyncDialog() },
        )
    }

    if (showBackupDialog) {
        TotpBackupDialog(
            isBusy = state.isProcessingBackup,
            onExportBackupToUri = { uri, passphrase, includeIdentity ->
                onExportBackupToUri(uri, passphrase, includeIdentity)
                onDismissBackupDialog()
            },
            onImportBackupFromUri = { uri, passphrase ->
                onImportBackupFromUri(uri, passphrase)
                onDismissBackupDialog()
            },
            onImportBatchText = { rawText ->
                onImportBatchText(rawText)
                onDismissBackupDialog()
            },
            onExportUrisToClipboard = onExportUrisToClipboard,
            onDismiss = { onDismissBackupDialog() },
        )
    }

    actionTarget?.let { target ->
        TotpEntryActionsDialog(
            entry = target,
            onTogglePin = {
                onTogglePin(target.id, !target.pinned)
                onActionTargetChange(null)
            },
            onEdit = {
                onActionTargetChange(null)
                onEditTargetChange(target)
            },
            onDelete = {
                onActionTargetChange(null)
                onDeleteTargetChange(target)
            },
            onDismiss = { onActionTargetChange(null) },
        )
    }

    if (showManualAddDialog) {
        TotpFormDialog(
            editing = null,
            onDismiss = onDismissManualAdd,
            onSubmitAdd = { issuer, account, secretOrUri, algorithm, digits, period, note ->
                onAddManual(issuer, account, secretOrUri, algorithm, digits, period, note)
                onDismissManualAdd()
            },
            onSubmitEdit = { _, _, _ -> },
        )
    }

    editTarget?.let { target ->
        TotpFormDialog(
            editing = target,
            onDismiss = { onEditTargetChange(null) },
            onSubmitAdd = { _, _, _, _, _, _, _ -> },
            onSubmitEdit = { issuer, account, note ->
                onUpdateEntry(target.id, issuer, account, note, target.pinned)
                onEditTargetChange(null)
            },
        )
    }

    state.totpPendingPreview?.let { pending ->
        TotpPreviewDialog(
            pending = pending,
            nowSec = nowSec,
            onConfirm = { issuer, account, note, replaceDuplicate ->
                onConfirmPreview(issuer, account, note, replaceDuplicate)
            },
            onDismiss = onDismissPreview,
        )
    }

    deleteTarget?.let { target ->
        TotpDeleteDialog(
            entry = target,
            onConfirm = {
                onDeleteEntry(target.id)
                onDeleteTargetChange(null)
            },
            onDismiss = { onDeleteTargetChange(null) },
        )
    }
}
