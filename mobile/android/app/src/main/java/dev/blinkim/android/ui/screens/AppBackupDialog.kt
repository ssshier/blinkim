package dev.blinkim.android.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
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
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.AppBackupPassphraseError
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.formatStorageBytes
import dev.blinkim.android.ui.components.GlassDialog
import dev.blinkim.android.ui.components.GlassDialogSection
import dev.blinkim.android.ui.components.GlassFilterChip
import dev.blinkim.android.ui.components.GlassTextField
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import dev.blinkim.android.validateAppBackupPassphrase

private enum class AppBackupTab { EXPORT, RESTORE }

@Composable
internal fun AppBackupDialog(
    state: BlinkUiState,
    defaultBackupFilename: () -> String,
    onExportToUri: (Uri, String, Boolean, Boolean, Boolean) -> Unit,
    onInspectFromUri: (Uri, String) -> Unit,
    onRetryInspect: (String) -> Unit,
    onMergeInspected: (String, () -> Unit) -> Unit,
    onReplaceIdentity: (String, () -> Unit) -> Unit,
    onClearInspection: () -> Unit,
    onDismiss: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

    var tab by remember { mutableStateOf(AppBackupTab.EXPORT) }
    var exportPass by remember { mutableStateOf("") }
    var exportConfirm by remember { mutableStateOf("") }
    var includeIdentity by remember { mutableStateOf(true) }
    var includeBlobs by remember { mutableStateOf(true) }
    var includeClipboard by remember { mutableStateOf(true) }
    var restorePass by remember { mutableStateOf("") }
    var showReplaceConfirm by remember { mutableStateOf(false) }
    var errorText by remember { mutableStateOf<String?>(null) }

    val createLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("application/octet-stream"),
    ) { uri ->
        if (uri != null) {
            onExportToUri(uri, exportPass, includeIdentity, includeBlobs, includeClipboard)
            exportPass = ""
            exportConfirm = ""
        }
    }

    val openLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri != null) {
            onInspectFromUri(uri, restorePass)
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            exportPass = ""
            exportConfirm = ""
            restorePass = ""
            onClearInspection()
        }
    }

    if (showReplaceConfirm) {
        GlassDialog(
            onDismissRequest = { showReplaceConfirm = false },
            title = strings.appBackupReplaceTitle,
            showCloseButton = true,
            footer = {
                OutlinedButton(
                    onClick = { showReplaceConfirm = false },
                    shape = CircleShape,
                    modifier = Modifier.weight(1f).height(42.dp),
                    border = BorderStroke(0.5.dp, palette.outlineVariant),
                ) { Text(strings.actionCancel) }
                Button(
                    onClick = {
                        showReplaceConfirm = false
                        onReplaceIdentity(restorePass) {
                            restorePass = ""
                        }
                    },
                    shape = CircleShape,
                    modifier = Modifier.weight(1f).height(42.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.error,
                        contentColor = palette.onError,
                    ),
                ) { Text(strings.appBackupReplaceConfirm) }
            },
        ) {
            Text(
                text = strings.appBackupReplaceWarning,
                style = MaterialTheme.typography.bodySmall,
                color = palette.onSurfaceVariant,
            )
        }
    }

    GlassDialog(
        onDismissRequest = onDismiss,
        title = strings.appBackupTitle,
        showCloseButton = true,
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
            ) {
                Text(strings.actionClose, fontSize = 13.sp, fontWeight = FontWeight.Medium)
            }
        },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f, fill = false)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            if (state.appBackupRestartRequired) {
                StatusBadgePill(
                    text = strings.appBackupRestartNotice,
                    containerColor = palette.warning.copy(alpha = 0.14f),
                    contentColor = palette.warning,
                )
            }

            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                GlassFilterChip(
                    label = strings.appBackupTabExport,
                    selected = tab == AppBackupTab.EXPORT,
                    onClick = {
                        tab = AppBackupTab.EXPORT
                        errorText = null
                    },
                )
                GlassFilterChip(
                    label = strings.appBackupTabRestore,
                    selected = tab == AppBackupTab.RESTORE,
                    onClick = {
                        tab = AppBackupTab.RESTORE
                        errorText = null
                    },
                )
            }

            if (tab == AppBackupTab.EXPORT) {
                Text(
                    text = strings.appBackupExportDesc,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.onSurfaceVariant,
                )
                BackupPassField(exportPass, strings.appBackupPassphrase) {
                    exportPass = it
                    errorText = null
                }
                BackupPassField(exportConfirm, strings.appBackupPassphraseConfirm) {
                    exportConfirm = it
                    errorText = null
                }
                BackupToggleRow(strings.appBackupIncludeIdentity, includeIdentity) { includeIdentity = it }
                BackupToggleRow(strings.appBackupIncludeBlobs, includeBlobs) { includeBlobs = it }
                BackupToggleRow(strings.appBackupIncludeClipboard, includeClipboard) { includeClipboard = it }
                errorText?.let { Text(it, style = MaterialTheme.typography.labelSmall, color = palette.error) }
                Button(
                    onClick = {
                        when (validateAppBackupPassphrase(exportPass, exportConfirm)) {
                            AppBackupPassphraseError.TOO_SHORT -> errorText = strings.appBackupPassphraseShort
                            AppBackupPassphraseError.MISMATCH -> errorText = strings.appBackupPassphraseMismatch
                            null -> {
                                errorText = null
                                createLauncher.launch(defaultBackupFilename())
                            }
                        }
                    },
                    enabled = !state.isProcessingBackup,
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.primary,
                        contentColor = palette.onPrimary,
                    ),
                    modifier = Modifier.fillMaxWidth().height(42.dp),
                ) {
                    Icon(BlinkIcons.Download, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(strings.appBackupExportBtn)
                }
            } else {
                Text(
                    text = strings.appBackupRestoreDesc,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.onSurfaceVariant,
                )
                BackupPassField(restorePass, strings.appBackupPassphrase) {
                    restorePass = it
                    errorText = null
                }
                errorText?.let { Text(it, style = MaterialTheme.typography.labelSmall, color = palette.error) }
                Button(
                    onClick = {
                        if (validateAppBackupPassphrase(restorePass) != null) {
                            errorText = strings.appBackupPassphraseShort
                        } else {
                            errorText = null
                            openLauncher.launch(arrayOf("*/*"))
                        }
                    },
                    enabled = !state.isProcessingBackup,
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.primary,
                        contentColor = palette.onPrimary,
                    ),
                    modifier = Modifier.fillMaxWidth().height(42.dp),
                ) {
                    Icon(BlinkIcons.FolderOpen, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(strings.appBackupPickFile)
                }

                state.appBackupSelectedName?.let { name ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            text = name,
                            fontSize = 11.5.sp,
                            fontFamily = FontFamily.Monospace,
                            color = palette.onSurfaceVariant,
                            modifier = Modifier.weight(1f),
                        )
                        if (state.appBackupSummary == null) {
                            OutlinedButton(
                                onClick = {
                                    if (validateAppBackupPassphrase(restorePass) != null) {
                                        errorText = strings.appBackupPassphraseShort
                                    } else {
                                        errorText = null
                                        onRetryInspect(restorePass)
                                    }
                                },
                                enabled = !state.isProcessingBackup,
                                shape = CircleShape,
                                border = BorderStroke(0.5.dp, palette.outlineVariant),
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                            ) {
                                Text(strings.appBackupRetryInspectBtn, fontSize = 12.sp)
                            }
                        }
                    }
                }

                state.appBackupSummary?.let { summary ->
                    HorizontalDivider(color = palette.outlineVariant)
                    GlassDialogSection(contentPadding = PaddingValues(12.dp)) {
                        Text(
                            text = strings.appBackupSummaryTitle,
                            style = MaterialTheme.typography.labelMedium,
                            color = palette.onSurface,
                        )
                        Text(
                            text = "${strings.appBackupStatDevices}: ${summary.deviceCount} · " +
                                "${strings.appBackupStatChats}: ${summary.conversationCount} · " +
                                "${strings.appBackupStatMsgs}: ${summary.messageCount}",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.onSurfaceVariant,
                        )
                        Text(
                            text = "TOTP: ${summary.totpCount} · ${strings.toolboxToolClipboard}: ${summary.clipboardCount} · " +
                                formatStorageBytes(summary.archiveSizeBytes),
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.onSurfaceVariant,
                        )
                        if (summary.includesIdentity) {
                            StatusBadgePill(
                                text = strings.appBackupHasIdentity,
                                containerColor = palette.warning.copy(alpha = 0.14f),
                                contentColor = palette.warning,
                            )
                        }
                    }
                    Button(
                        onClick = {
                            onMergeInspected(restorePass) {
                                restorePass = ""
                                onDismiss()
                            }
                        },
                        enabled = !state.isProcessingBackup,
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = palette.primary,
                            contentColor = palette.onPrimary,
                        ),
                        modifier = Modifier.fillMaxWidth().height(42.dp),
                    ) { Text(strings.appBackupMergeBtn) }

                    if (summary.includesIdentity) {
                        Button(
                            onClick = { showReplaceConfirm = true },
                            enabled = !state.isProcessingBackup,
                            shape = CircleShape,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = palette.error,
                                contentColor = palette.onError,
                            ),
                            modifier = Modifier.fillMaxWidth().height(42.dp),
                        ) { Text(strings.appBackupReplaceBtn) }
                    }
                }
            }
        }
    }
}

@Composable
private fun BackupPassField(value: String, placeholder: String, onValueChange: (String) -> Unit) {
    GlassTextField(
        value = value,
        onValueChange = onValueChange,
        placeholder = placeholder,
        leadingIcon = BlinkIcons.Lock,
        visualTransformation = PasswordVisualTransformation(),
        keyboardOptions = KeyboardOptions(
            keyboardType = KeyboardType.Password,
            autoCorrectEnabled = false,
        ),
    )
}

@Composable
private fun BackupToggleRow(label: String, checked: Boolean, onCheckedChange: (Boolean) -> Unit) {
    val palette = LocalBlinkPalette.current
    GlassDialogSection(contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = label,
                style = MaterialTheme.typography.bodySmall,
                color = palette.onSurface,
                modifier = Modifier.weight(1f).padding(end = 8.dp),
            )
            Switch(
                checked = checked,
                onCheckedChange = onCheckedChange,
                colors = SwitchDefaults.colors(
                    checkedThumbColor = palette.onPrimary,
                    checkedTrackColor = palette.primary,
                ),
            )
        }
    }
}
