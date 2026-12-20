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
internal fun TotpDeleteDialog(
    entry: FfiTotpCodeView,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val label = buildString {
        append(entryDisplayTitle(entry))
        if (entry.issuer.isNotBlank() && entry.account.isNotBlank()) {
            append(" (${entry.account})")
        }
    }

    GlassDialog(
        onDismissRequest = onDismiss,
        title = strings.totpDeleteTitle,
        showCloseButton = true,
        subtitle = {
            Text(
                text = label,
                style = MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.Medium),
                color = palette.onSurface,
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
                Text(strings.actionCancel, fontSize = 13.sp, fontWeight = FontWeight.Medium)
            }
            Button(
                onClick = onConfirm,
                shape = CircleShape,
                modifier = Modifier.weight(1f).height(42.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = palette.error,
                    contentColor = palette.onError,
                ),
                elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
            ) {
                Text(strings.actionDelete, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            }
        },
    ) {
        Text(
            text = strings.totpDeleteDesc,
            style = MaterialTheme.typography.bodySmall,
            color = palette.onSurfaceVariant,
        )
    }
}

internal enum class TotpBackupTab { EXPORT, IMPORT, MIGRATE }

@Composable
internal fun TotpBackupDialog(
    isBusy: Boolean,
    onExportBackupToUri: (Uri, String, Boolean) -> Unit,
    onImportBackupFromUri: (Uri, String) -> Unit,
    onImportBatchText: (String) -> Unit,
    onExportUrisToClipboard: () -> Unit,
    onDismiss: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

    var activeTab by remember { mutableStateOf(TotpBackupTab.EXPORT) }
    var exportPass by remember { mutableStateOf("") }
    var exportConfirm by remember { mutableStateOf("") }
    var includeIdentity by remember { mutableStateOf(false) }
    var importPass by remember { mutableStateOf("") }
    var batchUris by remember { mutableStateOf("") }
    var errorText by remember { mutableStateOf<String?>(null) }

    val createDocumentLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("application/octet-stream"),
    ) { uri ->
        if (uri != null) {
            onExportBackupToUri(uri, exportPass, includeIdentity)
        }
    }

    val openDocumentLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri != null) {
            onImportBackupFromUri(uri, importPass)
        }
    }

    GlassDialog(
        onDismissRequest = onDismiss,
        title = strings.totpBackupTitle,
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
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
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
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                GlassFilterChip(
                    label = strings.totpBackupTabExport,
                    selected = activeTab == TotpBackupTab.EXPORT,
                    onClick = {
                        activeTab = TotpBackupTab.EXPORT
                        errorText = null
                    },
                )
                GlassFilterChip(
                    label = strings.totpBackupTabImport,
                    selected = activeTab == TotpBackupTab.IMPORT,
                    onClick = {
                        activeTab = TotpBackupTab.IMPORT
                        errorText = null
                    },
                )
                GlassFilterChip(
                    label = strings.totpBackupTabMigrate,
                    selected = activeTab == TotpBackupTab.MIGRATE,
                    onClick = {
                        activeTab = TotpBackupTab.MIGRATE
                        errorText = null
                    },
                )
            }

            when (activeTab) {
                TotpBackupTab.EXPORT -> {
                    Text(
                        text = strings.totpBackupExportDesc,
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.onSurfaceVariant,
                    )
                    GlassTextField(
                        value = exportPass,
                        onValueChange = {
                            exportPass = it
                            errorText = null
                        },
                        placeholder = strings.totpBackupPassphrase,
                        leadingIcon = BlinkIcons.Lock,
                        visualTransformation = PasswordVisualTransformation(),
                        keyboardOptions = KeyboardOptions(
                            keyboardType = KeyboardType.Password,
                            autoCorrectEnabled = false,
                        ),
                    )
                    GlassTextField(
                        value = exportConfirm,
                        onValueChange = {
                            exportConfirm = it
                            errorText = null
                        },
                        placeholder = strings.totpBackupPassphraseConfirm,
                        leadingIcon = BlinkIcons.Lock,
                        visualTransformation = PasswordVisualTransformation(),
                        keyboardOptions = KeyboardOptions(
                            keyboardType = KeyboardType.Password,
                            autoCorrectEnabled = false,
                        ),
                    )
                    GlassDialogSection(contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(
                                text = strings.totpBackupIncludeIdentity,
                                style = MaterialTheme.typography.bodySmall,
                                color = palette.onSurface,
                                modifier = Modifier.weight(1f).padding(end = 8.dp),
                            )
                            Switch(
                                checked = includeIdentity,
                                onCheckedChange = { includeIdentity = it },
                                colors = SwitchDefaults.colors(
                                    checkedThumbColor = palette.onPrimary,
                                    checkedTrackColor = palette.primary,
                                ),
                            )
                        }
                    }
                    errorText?.let { err ->
                        Text(
                            text = err,
                            style = MaterialTheme.typography.labelSmall,
                            color = palette.error,
                        )
                    }
                    Button(
                        onClick = {
                            when (validateBackupPassphrase(exportPass, exportConfirm)) {
                                BackupPassphraseError.TOO_SHORT -> errorText = strings.totpBackupPassphraseShort
                                BackupPassphraseError.MISMATCH -> errorText = strings.totpBackupPassphraseMismatch
                                null -> {
                                    errorText = null
                                    createDocumentLauncher.launch("blinkim-2fa-backup.blinkbackup")
                                }
                            }
                        },
                        enabled = !isBusy,
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = palette.primary,
                            contentColor = palette.onPrimary,
                        ),
                        elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                        modifier = Modifier.fillMaxWidth().height(42.dp),
                    ) {
                        Icon(
                            imageVector = BlinkIcons.Download,
                            contentDescription = null,
                            modifier = Modifier.size(16.dp),
                        )
                        Spacer(Modifier.width(6.dp))
                        Text(strings.totpBackupExportBtn)
                    }
                }
                TotpBackupTab.IMPORT -> {
                    Text(
                        text = strings.totpBackupImportDesc,
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.onSurfaceVariant,
                    )
                    GlassTextField(
                        value = importPass,
                        onValueChange = {
                            importPass = it
                            errorText = null
                        },
                        placeholder = strings.totpBackupPassphrase,
                        leadingIcon = BlinkIcons.Lock,
                        visualTransformation = PasswordVisualTransformation(),
                        keyboardOptions = KeyboardOptions(
                            keyboardType = KeyboardType.Password,
                            autoCorrectEnabled = false,
                        ),
                    )
                    errorText?.let { err ->
                        Text(
                            text = err,
                            style = MaterialTheme.typography.labelSmall,
                            color = palette.error,
                        )
                    }
                    Button(
                        onClick = {
                            if (importPass.isEmpty()) {
                                errorText = strings.totpBackupPassphraseShort
                            } else {
                                errorText = null
                                openDocumentLauncher.launch(arrayOf("*/*"))
                            }
                        },
                        enabled = !isBusy,
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = palette.primary,
                            contentColor = palette.onPrimary,
                        ),
                        elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                        modifier = Modifier.fillMaxWidth().height(42.dp),
                    ) {
                        Icon(
                            imageVector = BlinkIcons.FolderOpen,
                            contentDescription = null,
                            modifier = Modifier.size(16.dp),
                        )
                        Spacer(Modifier.width(6.dp))
                        Text(strings.totpBackupImportBtn)
                    }
                }
                TotpBackupTab.MIGRATE -> {
                    Text(
                        text = strings.totpBackupMigrateDesc,
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.onSurfaceVariant,
                    )
                    GlassTextField(
                        value = batchUris,
                        onValueChange = { batchUris = it },
                        placeholder = strings.totpBackupUriPh,
                        textStyle = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                        singleLine = false,
                        minLines = 4,
                        maxLines = 6,
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Button(
                            onClick = { onImportBatchText(batchUris) },
                            enabled = !isBusy && batchUris.isNotBlank(),
                            shape = CircleShape,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = palette.primary,
                                contentColor = palette.onPrimary,
                            ),
                            elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                            modifier = Modifier.weight(1f),
                        ) {
                            Text(strings.totpBackupUriImportBtn, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        OutlinedButton(
                            onClick = onExportUrisToClipboard,
                            enabled = !isBusy,
                            shape = CircleShape,
                            border = BorderStroke(0.5.dp, palette.subtleBorder()),
                            colors = ButtonDefaults.outlinedButtonColors(contentColor = palette.primary),
                            modifier = Modifier.weight(1f),
                        ) {
                            Icon(
                                imageVector = BlinkIcons.Copy,
                                contentDescription = null,
                                modifier = Modifier.size(15.dp),
                            )
                            Spacer(Modifier.width(5.dp))
                            Text(strings.totpBackupUriExportBtn, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
            }
        }
    }
}
