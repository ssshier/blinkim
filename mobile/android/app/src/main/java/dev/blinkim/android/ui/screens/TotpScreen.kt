package dev.blinkim.android.ui.screens

import android.app.Activity
import android.content.Context
import android.net.Uri
import android.view.WindowManager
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
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.getValue
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.toHexPrefix
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.GlassCircleIconButton
import dev.blinkim.android.ui.components.GlassSearchBar
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import kotlinx.coroutines.delay
import uniffi.blink_ffi.FfiTotpCodeView
import uniffi.blink_ffi.FfiTotpAlgorithm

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
            it.trustLevel == TOTP_TRUST_SELF_CLUSTER && !it.deviceId.contentEquals(state.selfDeviceId)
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

    TotpDialogsHost(
        state = state,
        selfPeers = selfPeers,
        nowSec = nowSec,
        showSyncDialog = showSyncDialog,
        onDismissSyncDialog = { showSyncDialog = false },
        showBackupDialog = showBackupDialog,
        onDismissBackupDialog = { showBackupDialog = false },
        showManualAddDialog = showManualAddDialog,
        onDismissManualAdd = onDismissManualAdd,
        actionTarget = actionTarget,
        onActionTargetChange = { actionTarget = it },
        editTarget = editTarget,
        onEditTargetChange = { editTarget = it },
        deleteTarget = deleteTarget,
        onDeleteTargetChange = { deleteTarget = it },
        onSyncNow = onSyncNow,
        onTogglePin = onTogglePin,
        onAddManual = onAddManual,
        onUpdateEntry = onUpdateEntry,
        onDeleteEntry = onDeleteEntry,
        onConfirmPreview = onConfirmPreview,
        onDismissPreview = onDismissPreview,
        onExportBackupToUri = onExportBackupToUri,
        onImportBackupFromUri = onImportBackupFromUri,
        onImportBatchText = onImportBatchText,
        onExportUrisToClipboard = onExportUrisToClipboard,
    )
}
