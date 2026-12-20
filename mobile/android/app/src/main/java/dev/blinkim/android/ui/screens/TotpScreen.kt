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

private val TRUST_SELF_CLUSTER = FfiTrustLevel.SELF_CLUSTER
private const val NEXT_CODE_PREVIEW_SECS = 5L
private const val CRITICAL_SECS = 3L

private tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}

private fun maskTotpCode(digits: Int): String =
    if (digits == 8) "•••• ••••" else "••• •••"

private fun algorithmLabel(algorithm: FfiTotpAlgorithm): String = when (algorithm) {
    FfiTotpAlgorithm.SHA256 -> "SHA-256"
    FfiTotpAlgorithm.SHA512 -> "SHA-512"
    FfiTotpAlgorithm.SHA1 -> "SHA-1"
}

private fun entryDisplayTitle(entry: FfiTotpCodeView): String =
    entry.issuer.ifBlank { entry.account.ifBlank { "TOTP" } }

private fun monogramFor(label: String): String {
    val parts = label.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
    return when {
        parts.isEmpty() -> "?"
        parts.size == 1 -> parts[0].take(2).uppercase()
        else -> "${parts[0].first()}${parts[1].first()}".uppercase()
    }
}

private fun effectiveRemaining(baseRemaining: UInt, period: UInt, fetchedAtSec: Long, nowSec: Long): Long {
    val safePeriod = period.toLong().coerceAtLeast(1L)
    if (fetchedAtSec <= 0L) return baseRemaining.toLong().coerceIn(1L, safePeriod)
    val elapsed = nowSec - fetchedAtSec
    if (elapsed < 0L) return baseRemaining.toLong().coerceIn(1L, safePeriod)
    return (baseRemaining.toLong() - elapsed).coerceIn(1L, safePeriod)
}

@Composable
fun TotpScreen(
    state: BlinkUiState,
    isVisible: Boolean,
    showManualAddDialog: Boolean,
    onBack: () -> Unit,
    onOpenScanner: () -> Unit,
    onRequestManualAdd: () -> Unit,
    onDismissManualAdd: () -> Unit,
    onSearchQueryChange: (String) -> Unit,
    onToggleMask: () -> Unit,
    onRefreshCodes: () -> Unit,
    onCopyCode: (ByteArray, String) -> Unit,
    onTogglePin: (ByteArray, Boolean) -> Unit,
    onAddManual: (String, String, String, FfiTotpAlgorithm, UByte, UInt, String) -> Unit,
    onConfirmPreview: (String, String, String, Boolean) -> Unit,
    onRefreshPreview: () -> Unit,
    onDismissPreview: () -> Unit,
    onUpdateEntry: (ByteArray, String, String, String, Boolean) -> Unit,
    onDeleteEntry: (ByteArray) -> Unit,
    onSyncNow: () -> Unit,
    onExportBackupToUri: (Uri, String, Boolean) -> Unit,
    onImportBackupFromUri: (Uri, String) -> Unit,
    onImportBatchText: (String) -> Unit,
    onExportUrisToClipboard: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val context = LocalContext.current
    val haptic = LocalHapticFeedback.current

    // Enforce FLAG_SECURE strictly while the TOTP screen is actively visible.
    DisposableEffect(context, isVisible) {
        val window = context.findActivity()?.window
        if (window != null) {
            val isSecure = (window.attributes.flags and WindowManager.LayoutParams.FLAG_SECURE) != 0
            if (isVisible && !isSecure) {
                window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
            } else if (!isVisible && isSecure) {
                window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
            }
        }
        onDispose {
            val win = context.findActivity()?.window
            if (win != null && (win.attributes.flags and WindowManager.LayoutParams.FLAG_SECURE) != 0) {
                win.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
            }
        }
    }

    var nowSec by remember { mutableLongStateOf(System.currentTimeMillis() / 1000L) }
    val latestCodes by rememberUpdatedState(state.totpCodes)
    val latestFetchedAt by rememberUpdatedState(state.totpFetchedAtSec)
    val latestPreview by rememberUpdatedState(state.totpPendingPreview)
    val latestRefreshCodes by rememberUpdatedState(onRefreshCodes)
    val latestRefreshPreview by rememberUpdatedState(onRefreshPreview)

    val hasEntries = state.totpCodes.isNotEmpty()
    val hasPreview = state.totpPendingPreview != null

    // Wall-clock aligned 1s tick; only re-queries Rust on window rollover or backwards clock jump.
    LaunchedEffect(isVisible, hasEntries, hasPreview) {
        if (!isVisible || (!hasEntries && !hasPreview)) return@LaunchedEffect
        var lastCodesTriggerSec = -1L
        var lastPreviewTriggerSec = -1L
        while (true) {
            val sec = System.currentTimeMillis() / 1000L
            nowSec = sec
            val codes = latestCodes
            val fetchedAt = latestFetchedAt
            if (codes.isNotEmpty()) {
                val needsRefresh = fetchedAt <= 0L ||
                    sec < fetchedAt ||
                    codes.any { it.remainingSecs.toLong() - (sec - fetchedAt) <= 0L }
                if (needsRefresh && lastCodesTriggerSec != sec) {
                    lastCodesTriggerSec = sec
                    latestRefreshCodes()
                }
            }
            val preview = latestPreview
            if (preview != null) {
                val previewNeedsRefresh = preview.fetchedAtSec <= 0L ||
                    sec < preview.fetchedAtSec ||
                    preview.preview.remainingSecs.toLong() - (sec - preview.fetchedAtSec) <= 0L
                if (previewNeedsRefresh && lastPreviewTriggerSec != sec) {
                    lastPreviewTriggerSec = sec
                    latestRefreshPreview()
                }
            }
            val waitMs = 1_000L - (System.currentTimeMillis() % 1_000L)
            delay(waitMs.coerceIn(50L, 1_000L))
        }
    }

    var copiedKey by remember { mutableStateOf<String?>(null) }
    var copiedSeq by remember { mutableIntStateOf(0) }
    LaunchedEffect(copiedSeq) {
        if (copiedSeq > 0) {
            delay(1_600L)
            copiedKey = null
        }
    }

    var showSyncDialog by remember { mutableStateOf(false) }
    var showBackupDialog by remember { mutableStateOf(false) }
    var actionTarget by remember { mutableStateOf<FfiTotpCodeView?>(null) }
    var editTarget by remember { mutableStateOf<FfiTotpCodeView?>(null) }
    var deleteTarget by remember { mutableStateOf<FfiTotpCodeView?>(null) }

    val selfPeers = remember(state.devices, state.selfDeviceId) {
        state.devices.filter {
            it.trustLevel == TRUST_SELF_CLUSTER && !it.deviceId.contentEquals(state.selfDeviceId)
        }
    }
    val onlineSelfCount = remember(selfPeers) { selfPeers.count { it.online } }

    val showSearch = state.totpCodes.size > 4 || state.totpSearchQuery.isNotEmpty()
    val filteredCodes = remember(state.totpCodes, state.totpSearchQuery) {
        val needle = state.totpSearchQuery.trim().lowercase()
        if (needle.isEmpty()) {
            state.totpCodes
        } else {
            state.totpCodes.filter {
                it.issuer.lowercase().contains(needle) ||
                    it.account.lowercase().contains(needle) ||
                    it.note.lowercase().contains(needle)
            }
        }
    }

    val navBottomPadding = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()

    Column(modifier = Modifier.fillMaxSize()) {
        ToolboxDetailHeader(
            title = strings.totpTitle,
            onBack = onBack,
            actions = {
                GlassCircleIconButton(
                    onClick = { showBackupDialog = true },
                    icon = BlinkIcons.Download,
                    contentDescription = strings.totpBackupBtn,
                    size = 34.dp,
                    iconSize = 16.dp,
                    containerColor = palette.controlTrack,
                    contentColor = palette.onSurfaceVariant,
                    borderColor = Color.Transparent,
                )
                GlassCircleIconButton(
                    onClick = onToggleMask,
                    icon = if (state.totpMasked) BlinkIcons.Eye else BlinkIcons.EyeOff,
                    contentDescription = if (state.totpMasked) strings.totpMaskShow else strings.totpMaskHide,
                    size = 34.dp,
                    iconSize = 16.dp,
                    containerColor = palette.controlTrack,
                    contentColor = palette.onSurfaceVariant,
                    borderColor = Color.Transparent,
                )
                GlassCircleIconButton(
                    onClick = onRequestManualAdd,
                    icon = BlinkIcons.Plus,
                    contentDescription = strings.totpAddManual,
                    size = 34.dp,
                    iconSize = 16.dp,
                    containerColor = palette.controlTrack,
                    contentColor = palette.onSurfaceVariant,
                    borderColor = Color.Transparent,
                )
                GlassCircleIconButton(
                    onClick = onOpenScanner,
                    icon = BlinkIcons.ScanQrCode,
                    contentDescription = strings.totpScanAdd,
                    size = 36.dp,
                    iconSize = 18.dp,
                    containerColor = palette.tintSoft,
                    contentColor = palette.primary,
                    borderColor = Color.Transparent,
                )
            },
        )

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 16.dp,
                end = 16.dp,
                top = 12.dp,
                bottom = navBottomPadding + 24.dp,
            ),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            item(key = "totp_toolbar") {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.Start,
                ) {
                    Row(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(palette.controlTrack)
                            .clickable { showSyncDialog = true }
                            .padding(horizontal = 12.dp, vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Icon(
                            imageVector = BlinkIcons.ShieldCheck,
                            contentDescription = null,
                            tint = if (onlineSelfCount > 0) palette.success else palette.onSurfaceVariant,
                            modifier = Modifier.size(15.dp),
                        )
                        Text(
                            text = strings.totpSyncBadge(selfPeers.size),
                            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Medium),
                            color = palette.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }

        if (showSearch) {
            item(key = "totp_search") {
                GlassSearchBar(
                    query = state.totpSearchQuery,
                    onQueryChange = onSearchQueryChange,
                    placeholder = strings.totpSearchPlaceholder,
                )
            }
        }

        if (state.totpCodes.isEmpty()) {
            item(key = "totp_empty") {
                GlassCard(
                    modifier = Modifier.fillMaxWidth(),
                    cornerRadius = 18.dp,
                    contentPadding = 22.dp,
                ) {
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(54.dp)
                                .clip(CircleShape)
                                .background(palette.tintSoft),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = BlinkIcons.KeyRound,
                                contentDescription = null,
                                tint = palette.primary,
                                modifier = Modifier.size(26.dp),
                            )
                        }
                        Spacer(modifier = Modifier.height(14.dp))
                        Text(
                            text = strings.totpEmptyTitle,
                            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                            color = palette.onSurface,
                            textAlign = TextAlign.Center,
                        )
                        Spacer(modifier = Modifier.height(6.dp))
                        Text(
                            text = strings.totpEmptyDesc,
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.onSurfaceVariant,
                            textAlign = TextAlign.Center,
                        )
                        Spacer(modifier = Modifier.height(18.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Button(
                                onClick = onOpenScanner,
                                modifier = Modifier.weight(1f),
                                shape = CircleShape,
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = palette.primary,
                                    contentColor = palette.onPrimary,
                                ),
                                elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 10.dp),
                            ) {
                                Icon(
                                    imageVector = BlinkIcons.ScanQrCode,
                                    contentDescription = null,
                                    modifier = Modifier.size(16.dp),
                                )
                                Spacer(modifier = Modifier.width(6.dp))
                                Text(
                                    text = strings.totpScanAdd,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            OutlinedButton(
                                onClick = onRequestManualAdd,
                                modifier = Modifier.weight(1f),
                                shape = CircleShape,
                                colors = ButtonDefaults.outlinedButtonColors(
                                    containerColor = palette.controlTrack,
                                    contentColor = palette.primary,
                                ),
                                border = BorderStroke(0.5.dp, palette.outlineVariant),
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 10.dp),
                            ) {
                                Icon(
                                    imageVector = BlinkIcons.Plus,
                                    contentDescription = null,
                                    modifier = Modifier.size(16.dp),
                                )
                                Spacer(modifier = Modifier.width(6.dp))
                                Text(
                                    text = strings.totpAddManual,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }
            }
        } else if (filteredCodes.isEmpty()) {
            item(key = "totp_no_match") {
                GlassCard(
                    modifier = Modifier.fillMaxWidth(),
                    cornerRadius = 16.dp,
                    contentPadding = 22.dp,
                ) {
                    Text(
                        text = strings.totpNoMatch,
                        style = MaterialTheme.typography.bodyMedium,
                        color = palette.onSurfaceVariant,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        } else {
            items(
                items = filteredCodes,
                key = { it.id.toHexPrefix(16) },
            ) { entry ->
                val idHex = entry.id.toHexPrefix(16)
                val remaining = effectiveRemaining(
                    baseRemaining = entry.remainingSecs,
                    period = entry.period,
                    fetchedAtSec = state.totpFetchedAtSec,
                    nowSec = nowSec,
                )
                TotpEntryCard(
                    entry = entry,
                    remainingSecs = remaining,
                    masked = state.totpMasked,
                    primaryCopied = copiedKey == "$idHex:main",
                    nextCopied = copiedKey == "$idHex:next",
                    onCopyPrimary = {
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        copiedKey = "$idHex:main"
                        copiedSeq += 1
                        onCopyCode(entry.id, entry.code)
                    },
                    onCopyNext = {
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        copiedKey = "$idHex:next"
                        copiedSeq += 1
                        onCopyCode(entry.id, entry.nextCode)
                    },
                    onOpenMenu = { actionTarget = entry },
                )
            }
        }
    }
    }

    if (showSyncDialog) {
        TotpSyncDevicesDialog(
            peers = selfPeers,
            onSyncNow = {
                onSyncNow()
                showSyncDialog = false
            },
            onDismiss = { showSyncDialog = false },
        )
    }

    if (showBackupDialog) {
        TotpBackupDialog(
            isBusy = state.isProcessingBackup,
            onExportBackupToUri = { uri, passphrase, includeIdentity ->
                onExportBackupToUri(uri, passphrase, includeIdentity)
                showBackupDialog = false
            },
            onImportBackupFromUri = { uri, passphrase ->
                onImportBackupFromUri(uri, passphrase)
                showBackupDialog = false
            },
            onImportBatchText = { rawText ->
                onImportBatchText(rawText)
                showBackupDialog = false
            },
            onExportUrisToClipboard = onExportUrisToClipboard,
            onDismiss = { showBackupDialog = false },
        )
    }

    actionTarget?.let { target ->
        TotpEntryActionsDialog(
            entry = target,
            onTogglePin = {
                onTogglePin(target.id, !target.pinned)
                actionTarget = null
            },
            onEdit = {
                actionTarget = null
                editTarget = target
            },
            onDelete = {
                actionTarget = null
                deleteTarget = target
            },
            onDismiss = { actionTarget = null },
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
            onDismiss = { editTarget = null },
            onSubmitAdd = { _, _, _, _, _, _, _ -> },
            onSubmitEdit = { issuer, account, note ->
                onUpdateEntry(target.id, issuer, account, note, target.pinned)
                editTarget = null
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
                deleteTarget = null
            },
            onDismiss = { deleteTarget = null },
        )
    }
}

@Composable
private fun TotpEntryCard(
    entry: FfiTotpCodeView,
    remainingSecs: Long,
    masked: Boolean,
    primaryCopied: Boolean,
    nextCopied: Boolean,
    onCopyPrimary: () -> Unit,
    onCopyNext: () -> Unit,
    onOpenMenu: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val title = entryDisplayTitle(entry)
    val subtitle = buildString {
        if (entry.issuer.isNotBlank() && entry.account.isNotBlank()) {
            append(entry.account)
        }
        if (entry.note.isNotBlank()) {
            if (isNotEmpty()) append(" · ")
            append(entry.note)
        }
    }

    val accentColor = remember(title, palette) {
        val accents = listOf(palette.primary, palette.purple, palette.success, palette.warning)
        accents[abs(title.hashCode()) % accents.size]
    }
    val urgencyColor = when {
        remainingSecs <= CRITICAL_SECS -> palette.error
        remainingSecs <= NEXT_CODE_PREVIEW_SECS -> palette.warning
        else -> palette.primary
    }
    val codeColor = when {
        remainingSecs <= CRITICAL_SECS -> palette.error
        remainingSecs <= NEXT_CODE_PREVIEW_SECS -> palette.warning
        else -> palette.onSurface
    }
    val digits = entry.digits.toInt().coerceAtLeast(6)
    val displayCode = if (masked) maskTotpCode(digits) else formatTotpCode(entry.code)
    val displayNext = if (masked) maskTotpCode(digits) else formatTotpCode(entry.nextCode)
    val showNextPill = remainingSecs <= NEXT_CODE_PREVIEW_SECS && entry.nextCode.isNotBlank()

    GlassCard(
        modifier = Modifier.fillMaxWidth(),
        cornerRadius = 16.dp,
        onClick = onCopyPrimary,
        onLongClick = onOpenMenu,
        contentPadding = 16.dp,
    ) {
        Column(modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(38.dp)
                        .clip(CircleShape)
                        .background(accentColor.copy(alpha = 0.14f)),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = monogramFor(title),
                        style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                        color = accentColor,
                        maxLines = 1,
                    )
                }

                Column(modifier = Modifier.weight(1f)) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Text(
                            text = title,
                            style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                            color = palette.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false),
                        )
                        if (entry.pinned) {
                            Icon(
                                imageVector = BlinkIcons.Pin,
                                contentDescription = null,
                                tint = palette.primary,
                                modifier = Modifier.size(13.dp),
                            )
                        }
                    }
                    if (subtitle.isNotEmpty()) {
                        Text(
                            text = subtitle,
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }

                GlassCircleIconButton(
                    onClick = onOpenMenu,
                    icon = BlinkIcons.Ellipsis,
                    contentDescription = strings.totpEdit,
                    size = 32.dp,
                    iconSize = 17.dp,
                    containerColor = Color.Transparent,
                    contentColor = palette.onSurfaceVariant,
                    borderColor = Color.Transparent,
                )
            }

            Spacer(modifier = Modifier.height(12.dp))

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = displayCode,
                        style = MaterialTheme.typography.headlineMedium.copy(
                            fontFamily = FontFamily.Monospace,
                            fontSize = if (digits >= 8) 24.sp else 28.sp,
                            fontWeight = FontWeight.Bold,
                            letterSpacing = 1.5.sp,
                            fontFeatureSettings = "tnum",
                        ),
                        color = codeColor,
                        maxLines = 1,
                    )

                    if (primaryCopied || showNextPill) {
                        Spacer(modifier = Modifier.height(6.dp))
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            AnimatedVisibility(
                                visible = primaryCopied,
                                enter = fadeIn(tween(120)),
                                exit = fadeOut(tween(160)),
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                                ) {
                                    Icon(
                                        imageVector = BlinkIcons.Check,
                                        contentDescription = null,
                                        tint = palette.success,
                                        modifier = Modifier.size(13.dp),
                                    )
                                    Text(
                                        text = strings.totpCopied,
                                        style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Medium),
                                        color = palette.success,
                                    )
                                }
                            }

                            if (showNextPill) {
                                Row(
                                    modifier = Modifier
                                        .clip(CircleShape)
                                        .background(palette.surfaceHigh.copy(alpha = 0.9f))
                                        .border(0.5.dp, palette.subtleBorder(), CircleShape)
                                        .clickable(onClick = onCopyNext)
                                        .padding(horizontal = 9.dp, vertical = 3.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                                ) {
                                    if (nextCopied) {
                                        Icon(
                                            imageVector = BlinkIcons.Check,
                                            contentDescription = null,
                                            tint = palette.success,
                                            modifier = Modifier.size(12.dp),
                                        )
                                        Text(
                                            text = strings.totpCopied,
                                            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Medium),
                                            color = palette.success,
                                        )
                                    } else {
                                        Text(
                                            text = "${strings.totpNextPrefix} $displayNext",
                                            style = MaterialTheme.typography.labelSmall.copy(
                                                fontFamily = FontFamily.Monospace,
                                                fontFeatureSettings = "tnum",
                                                fontWeight = FontWeight.Medium,
                                            ),
                                            color = palette.onSurfaceVariant,
                                            maxLines = 1,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }

                TotpCountdownRing(
                    remainingSecs = remainingSecs,
                    periodSecs = entry.period.toLong().coerceAtLeast(1L),
                    color = urgencyColor,
                    size = 40.dp,
                )
            }
        }
    }
}

@Composable
private fun TotpCountdownRing(
    remainingSecs: Long,
    periodSecs: Long,
    color: Color,
    size: Dp = 36.dp,
) {
    val palette = LocalBlinkPalette.current
    val targetProgress = (remainingSecs.toFloat() / periodSecs.toFloat()).coerceIn(0f, 1f)
    val animatedProgress by animateFloatAsState(
        targetValue = targetProgress,
        animationSpec = tween(durationMillis = 260),
        label = "totp_ring_progress",
    )
    val trackColor = palette.outlineVariant.copy(alpha = 0.3f)

    Box(
        modifier = Modifier.size(size),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val strokeWidth = 3.dp.toPx()
            val inset = strokeWidth / 2f
            val arcSize = Size(this.size.width - strokeWidth, this.size.height - strokeWidth)
            drawArc(
                color = trackColor,
                startAngle = -90f,
                sweepAngle = 360f,
                useCenter = false,
                topLeft = Offset(inset, inset),
                size = arcSize,
                style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
            )
            drawArc(
                color = color,
                startAngle = -90f,
                sweepAngle = 360f * animatedProgress,
                useCenter = false,
                topLeft = Offset(inset, inset),
                size = arcSize,
                style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
            )
        }
        Text(
            text = remainingSecs.toString(),
            style = MaterialTheme.typography.labelMedium.copy(
                fontWeight = FontWeight.SemiBold,
                fontFeatureSettings = "tnum",
            ),
            color = color,
            maxLines = 1,
        )
    }
}

@Composable
private fun TotpSyncDevicesDialog(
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
private fun TotpEntryActionsDialog(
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
private fun DialogActionRow(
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
private fun FieldLabel(text: String) {
    val palette = LocalBlinkPalette.current
    Text(
        text = text,
        style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Medium),
        color = palette.onSurfaceVariant,
        modifier = Modifier.padding(bottom = 5.dp),
    )
}

@Composable
private fun TotpFormDialog(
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
private fun TotpPreviewDialog(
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

@Composable
private fun TotpDeleteDialog(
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

private enum class TotpBackupTab { EXPORT, IMPORT, MIGRATE }

@Composable
private fun TotpBackupDialog(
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
