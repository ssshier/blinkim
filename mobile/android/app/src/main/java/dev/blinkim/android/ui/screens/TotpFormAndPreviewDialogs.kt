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
internal fun TotpFormDialog(
    editing: FfiTotpCodeView?,
    onDismiss: () -> Unit,
    onSubmitAdd: (String, String, String, FfiTotpAlgorithm, UByte, UInt, String) -> Unit,
    onSubmitEdit: (String, String, String) -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val isEdit = editing != null

    var issuer by remember(editing) { mutableStateOf(editing?.issuer.orEmpty()) }
    var account by remember(editing) { mutableStateOf(editing?.account.orEmpty()) }
    var secretOrUri by remember(editing) { mutableStateOf("") }
    var note by remember(editing) { mutableStateOf(editing?.note.orEmpty()) }
    var algorithm by remember(editing) { mutableStateOf(editing?.algorithm ?: FfiTotpAlgorithm.SHA1) }
    var digits by remember(editing) { mutableStateOf(editing?.digits ?: 6.toUByte()) }
    var period by remember(editing) { mutableStateOf(editing?.period ?: 30u) }

    val looksLikeUri = !isEdit && secretOrUri.trim().startsWith("otpauth://", ignoreCase = true)
    val canSubmit = if (isEdit) {
        issuer.isNotBlank() || account.isNotBlank()
    } else if (looksLikeUri) {
        secretOrUri.trim().length > "otpauth://totp/".length
    } else {
        secretOrUri.isNotBlank() && (issuer.isNotBlank() || account.isNotBlank())
    }

    GlassDialog(
        onDismissRequest = onDismiss,
        title = if (isEdit) strings.totpEditTitle else strings.totpAddManual,
        showCloseButton = true,
        secure = true,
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
                onClick = {
                    if (isEdit) {
                        onSubmitEdit(issuer, account, note)
                    } else {
                        onSubmitAdd(issuer, account, secretOrUri, algorithm, digits, period, note)
                    }
                },
                enabled = canSubmit,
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
                Text(strings.totpSave, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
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
            if (!isEdit) {
                Column(modifier = Modifier.fillMaxWidth()) {
                    FieldLabel(strings.totpFieldSecret)
                    GlassTextField(
                        value = secretOrUri,
                        onValueChange = { secretOrUri = it },
                        placeholder = strings.totpFieldSecretHint,
                        textStyle = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
                        keyboardOptions = KeyboardOptions(
                            capitalization = KeyboardCapitalization.Characters,
                            autoCorrectEnabled = false,
                        ),
                    )
                }
            }

            Column(modifier = Modifier.fillMaxWidth()) {
                FieldLabel(strings.totpFieldIssuer)
                GlassTextField(
                    value = issuer,
                    onValueChange = { issuer = it },
                    placeholder = strings.totpFieldIssuerHint,
                )
            }

            Column(modifier = Modifier.fillMaxWidth()) {
                FieldLabel(strings.totpFieldAccount)
                GlassTextField(
                    value = account,
                    onValueChange = { account = it },
                    placeholder = strings.totpFieldAccountHint,
                )
            }

            Column(modifier = Modifier.fillMaxWidth()) {
                FieldLabel(strings.totpFieldNote)
                GlassTextField(
                    value = note,
                    onValueChange = { note = it },
                    placeholder = strings.totpFieldNoteHint,
                )
            }

            if (!isEdit && !looksLikeUri) {
                Column(modifier = Modifier.fillMaxWidth()) {
                    FieldLabel(strings.totpFieldAlgorithm)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(FfiTotpAlgorithm.SHA1 to "SHA-1", FfiTotpAlgorithm.SHA256 to "SHA-256", FfiTotpAlgorithm.SHA512 to "SHA-512")
                            .forEach { (value, label) ->
                                GlassFilterChip(
                                    label = label,
                                    selected = algorithm == value,
                                    onClick = { algorithm = value },
                                )
                            }
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        FieldLabel(strings.totpFieldDigits)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            listOf(6.toUByte(), 8.toUByte()).forEach { value ->
                                GlassFilterChip(
                                    label = value.toString(),
                                    selected = digits == value,
                                    onClick = { digits = value },
                                )
                            }
                        }
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        FieldLabel(strings.totpFieldPeriod)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            listOf(30u, 60u).forEach { value ->
                                GlassFilterChip(
                                    label = "${value}s",
                                    selected = period == value,
                                    onClick = { period = value },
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
internal fun TotpPreviewDialog(
    pending: PendingTotpPreview,
    nowSec: Long,
    onConfirm: (String, String, String, Boolean) -> Unit,
    onDismiss: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val preview = pending.preview

    // Key editable fields on pending.uri so 1s code rollovers never reset user edits.
    var issuer by remember(pending.uri) { mutableStateOf(preview.issuer) }
    var account by remember(pending.uri) { mutableStateOf(preview.account) }
    var note by remember(pending.uri) { mutableStateOf("") }

    val remaining = effectiveRemaining(
        baseRemaining = preview.remainingSecs,
        period = preview.period,
        fetchedAtSec = pending.fetchedAtSec,
        nowSec = nowSec,
    )
    val ringColor = when {
        remaining <= CRITICAL_SECS -> palette.error
        remaining <= NEXT_CODE_PREVIEW_SECS -> palette.warning
        else -> palette.primary
    }
    val hasDuplicate = preview.duplicateEntryId != null
    val canSave = issuer.isNotBlank() || account.isNotBlank()

    GlassDialog(
        onDismissRequest = onDismiss,
        title = strings.totpPreviewTitle,
        showCloseButton = true,
        secure = true,
        subtitle = {
            Text(
                text = strings.totpPreviewSubtitle,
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
                Text(strings.actionCancel, fontSize = 13.sp, fontWeight = FontWeight.Medium)
            }
            if (!hasDuplicate) {
                Button(
                    onClick = { onConfirm(issuer, account, note, false) },
                    enabled = canSave,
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
                    Text(strings.totpSave, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                }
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
            GlassDialogSection(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = formatTotpCode(preview.currentCode),
                            style = MaterialTheme.typography.headlineSmall.copy(
                                fontFamily = FontFamily.Monospace,
                                fontWeight = FontWeight.Bold,
                                letterSpacing = 1.5.sp,
                                fontFeatureSettings = "tnum",
                            ),
                            color = palette.onSurface,
                        )
                        Spacer(modifier = Modifier.height(2.dp))
                        Text(
                            text = "${algorithmLabel(preview.algorithm)} · ${preview.digits} · ${preview.period}s",
                            style = MaterialTheme.typography.labelSmall,
                            color = palette.onSurfaceVariant,
                        )
                    }
                    TotpCountdownRing(
                        remainingSecs = remaining,
                        periodSecs = preview.period.toLong().coerceAtLeast(1L),
                        color = ringColor,
                        size = 38.dp,
                    )
                }
            }

            if (hasDuplicate) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(14.dp))
                        .background(palette.warning.copy(alpha = 0.14f))
                        .border(0.5.dp, palette.warning.copy(alpha = 0.4f), RoundedCornerShape(14.dp))
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = BlinkIcons.CircleAlert,
                        contentDescription = null,
                        tint = palette.warning,
                        modifier = Modifier.size(18.dp),
                    )
                    Text(
                        text = strings.totpDuplicateWarn(preview.duplicateLabel.orEmpty()),
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.onSurface,
                        modifier = Modifier.weight(1f),
                    )
                }
            }

            Column(modifier = Modifier.fillMaxWidth()) {
                FieldLabel(strings.totpFieldIssuer)
                GlassTextField(
                    value = issuer,
                    onValueChange = { issuer = it },
                    placeholder = strings.totpFieldIssuerHint,
                )
            }
            Column(modifier = Modifier.fillMaxWidth()) {
                FieldLabel(strings.totpFieldAccount)
                GlassTextField(
                    value = account,
                    onValueChange = { account = it },
                    placeholder = strings.totpFieldAccountHint,
                )
            }
            Column(modifier = Modifier.fillMaxWidth()) {
                FieldLabel(strings.totpFieldNote)
                GlassTextField(
                    value = note,
                    onValueChange = { note = it },
                    placeholder = strings.totpFieldNoteHint,
                )
            }
        }
        if (hasDuplicate) {
            Spacer(modifier = Modifier.height(12.dp))
            Column(
                modifier = Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Button(
                    onClick = { onConfirm(issuer, account, note, true) },
                    enabled = canSave,
                    modifier = Modifier.fillMaxWidth(),
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.primary,
                        contentColor = palette.onPrimary,
                    ),
                    elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                ) {
                    Text(strings.totpDuplicateReplace)
                }
                OutlinedButton(
                    onClick = { onConfirm(issuer, account, note, false) },
                    enabled = canSave,
                    modifier = Modifier.fillMaxWidth(),
                    shape = CircleShape,
                    colors = ButtonDefaults.outlinedButtonColors(contentColor = palette.primary),
                    border = BorderStroke(0.5.dp, palette.subtleBorder()),
                ) {
                    Text(strings.totpDuplicateKeepBoth)
                }
            }
        }
    }
}

