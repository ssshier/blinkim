package dev.blinkim.android.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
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
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.sortQuickDropOnlinePeers
import dev.blinkim.android.summarizeQuickDropFiles
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.GlassCircleIconButton
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiQuickDropSessionView

private const val QD_DIR_SENDING: UByte = 0u
private const val QD_DIR_RECEIVING: UByte = 1u

private const val QD_STATUS_PENDING: UByte = 0u
private const val QD_STATUS_TRANSFERRING: UByte = 1u
private const val QD_STATUS_COMPLETED: UByte = 2u
private const val QD_STATUS_DECLINED: UByte = 3u
private const val QD_STATUS_CANCELLED: UByte = 4u
private const val QD_STATUS_FAILED: UByte = 5u

@Composable
fun QuickDropScreen(
    state: BlinkUiState,
    onBack: () -> Unit,
    onSelectTarget: (ByteArray) -> Unit,
    onSetPolicy: (UByte) -> Unit,
    onSendFiles: (ByteArray, List<Uri>) -> Unit,
    onSendFolder: (ByteArray, Uri) -> Unit,
    onRespondOffer: (ByteArray, Boolean) -> Unit,
    onCancelSession: (ByteArray) -> Unit,
    onClearHistory: () -> Unit,
) {
    val pal = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

    val onlinePeers = remember(state.devices, state.selfDeviceId) {
        sortQuickDropOnlinePeers(state.devices, state.selfDeviceId)
    }
    val selectedPeer = remember(onlinePeers, state.quickDropTargetDeviceId) {
        val targetId = state.quickDropTargetDeviceId
        onlinePeers.firstOrNull { targetId != null && it.deviceId.contentEquals(targetId) }
            ?: onlinePeers.firstOrNull()
    }

    val filePicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenMultipleDocuments(),
    ) { uris ->
        val target = selectedPeer?.deviceId ?: return@rememberLauncherForActivityResult
        if (uris.isNotEmpty()) onSendFiles(target, uris)
    }

    val photoPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.PickMultipleVisualMedia(),
    ) { uris ->
        val target = selectedPeer?.deviceId ?: return@rememberLauncherForActivityResult
        if (uris.isNotEmpty()) onSendFiles(target, uris)
    }

    val folderPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocumentTree(),
    ) { treeUri ->
        val target = selectedPeer?.deviceId ?: return@rememberLauncherForActivityResult
        if (treeUri != null) onSendFolder(target, treeUri)
    }

    val incomingOffers = remember(state.quickDropSessions) {
        state.quickDropSessions.filter {
            it.direction == QD_DIR_RECEIVING && it.status == QD_STATUS_PENDING
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        // Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            GlassCircleIconButton(
                icon = BlinkIcons.ArrowLeft,
                contentDescription = strings.qdTitle,
                onClick = onBack,
            )
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
                Text(
                    text = strings.qdTitle,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = pal.onSurface,
                    maxLines = 1,
                )
                Text(
                    text = strings.qdSubtitle,
                    style = MaterialTheme.typography.bodySmall,
                    color = pal.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (state.quickDropSessions.isNotEmpty()) {
                Row(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(pal.surfaceContainer.copy(alpha = if (pal.isDark) 0.7f else 0.9f))
                        .border(0.5.dp, pal.outlineVariant, CircleShape)
                        .clickable(onClick = onClearHistory)
                        .padding(horizontal = 11.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Icon(
                        imageVector = BlinkIcons.Trash2,
                        contentDescription = null,
                        tint = pal.onSurfaceVariant,
                        modifier = Modifier.size(13.dp),
                    )
                    Text(
                        text = strings.qdClearHistory,
                        color = pal.onSurfaceVariant,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                    )
                }
            }
        }

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 6.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            // Incoming offer cards
            items(incomingOffers, key = { "offer-${it.sessionId.joinToString("")}" }) { offer ->
                IncomingQuickDropCard(
                    session = offer,
                    onAccept = { onRespondOffer(offer.sessionId, true) },
                    onDecline = { onRespondOffer(offer.sessionId, false) },
                )
            }

            // Hero device selector + send action card
            item(key = "online_devices") {
                GlassCard(modifier = Modifier.fillMaxWidth()) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(
                                text = "${strings.qdOnlineDevices} (${onlinePeers.size})",
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.SemiBold,
                                color = pal.onSurface,
                            )
                            if (onlinePeers.isNotEmpty()) {
                                Row(
                                    modifier = Modifier
                                        .clip(CircleShape)
                                        .background(pal.success.copy(alpha = 0.11f))
                                        .padding(horizontal = 8.dp, vertical = 3.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(6.dp)
                                            .clip(CircleShape)
                                            .background(pal.success),
                                    )
                                    Text(
                                        text = "LAN",
                                        fontSize = 10.5.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        color = pal.success,
                                    )
                                }
                            }
                        }

                        if (onlinePeers.isEmpty()) {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(14.dp))
                                    .background(pal.surfaceLow)
                                    .padding(horizontal = 16.dp, vertical = 20.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(40.dp)
                                        .clip(CircleShape)
                                        .background(pal.primary.copy(alpha = 0.10f)),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        imageVector = BlinkIcons.Wifi,
                                        contentDescription = null,
                                        tint = pal.primary,
                                        modifier = Modifier.size(19.dp),
                                    )
                                }
                                Text(
                                    text = strings.qdNoOnlineDevices,
                                    style = MaterialTheme.typography.bodyMedium,
                                    fontWeight = FontWeight.SemiBold,
                                    color = pal.onSurface,
                                )
                                Text(
                                    text = strings.qdNoOnlineDesc,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = pal.onSurfaceVariant,
                                    textAlign = TextAlign.Center,
                                )
                            }
                        } else {
                            LazyRow(
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                items(
                                    onlinePeers,
                                    key = { it.deviceId.joinToString("") },
                                ) { dev ->
                                    val active = selectedPeer?.deviceId?.contentEquals(dev.deviceId) == true
                                    QuickDropPeerTile(
                                        device = dev,
                                        selected = active,
                                        onClick = { onSelectTarget(dev.deviceId) },
                                    )
                                }
                            }
                        }

                        HorizontalDivider(thickness = 0.5.dp, color = pal.outlineVariant)

                        // Send action pills — soft tonal secondary buttons with zero dark borders
                        val canSend = selectedPeer != null && !state.isSendingQuickDrop
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Button(
                                onClick = { filePicker.launch(arrayOf("*/*")) },
                                enabled = canSend,
                                modifier = Modifier
                                    .weight(1f)
                                    .height(42.dp),
                                shape = CircleShape,
                                elevation = ButtonDefaults.buttonElevation(
                                    defaultElevation = 0.dp,
                                    pressedElevation = 0.dp,
                                    disabledElevation = 0.dp,
                                ),
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = pal.primary,
                                    contentColor = pal.onPrimary,
                                    disabledContainerColor = pal.surfaceContainer,
                                    disabledContentColor = pal.onSurfaceVariant.copy(alpha = 0.5f),
                                ),
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 0.dp),
                            ) {
                                if (state.isSendingQuickDrop) {
                                    CircularProgressIndicator(
                                        modifier = Modifier.size(14.dp),
                                        strokeWidth = 2.dp,
                                        color = pal.primary,
                                    )
                                } else {
                                    Icon(
                                        imageVector = BlinkIcons.File,
                                        contentDescription = null,
                                        modifier = Modifier.size(15.dp),
                                    )
                                }
                                Spacer(Modifier.width(5.dp))
                                Text(
                                    text = strings.qdPickFiles,
                                    maxLines = 1,
                                    softWrap = false,
                                    fontSize = 12.5.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                            }
                            QuickDropSecondaryActionPill(
                                label = strings.qdPickPhotos,
                                icon = BlinkIcons.Image,
                                enabled = canSend,
                                modifier = Modifier.weight(1f),
                                onClick = {
                                    photoPicker.launch(
                                        PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageAndVideo),
                                    )
                                },
                            )
                            QuickDropSecondaryActionPill(
                                label = strings.qdPickFolder,
                                icon = BlinkIcons.FolderOpen,
                                enabled = canSend,
                                modifier = Modifier.weight(1.22f),
                                onClick = { folderPicker.launch(null) },
                            )
                        }
                    }
                }
            }

            // Receive Policy — clean segmented pill control directly on backdrop
            item(key = "policy_card") {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = strings.qdPolicyLabel,
                        style = MaterialTheme.typography.labelLarge,
                        fontWeight = FontWeight.SemiBold,
                        color = pal.onSurfaceVariant,
                        modifier = Modifier.padding(horizontal = 4.dp),
                    )
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .background(
                                if (pal.isDark) pal.surfaceContainer.copy(alpha = 0.72f)
                                else Color(0xFF1E232E).copy(alpha = 0.055f),
                            )
                            .border(0.5.dp, pal.outlineVariant, RoundedCornerShape(14.dp))
                            .padding(3.dp),
                        horizontalArrangement = Arrangement.spacedBy(3.dp),
                    ) {
                        val options = listOf(
                            0u.toUByte() to strings.qdPolicyAutoSelf,
                            1u.toUByte() to strings.qdPolicyAutoAll,
                            2u.toUByte() to strings.qdPolicyAlwaysAsk,
                        )
                        options.forEach { (code, label) ->
                            val active = state.quickDropPolicy == code
                            val activeBg = if (pal.isDark) pal.surfaceHigh else Color.White
                            Box(
                                modifier = Modifier
                                    .weight(1f)
                                    .clip(RoundedCornerShape(11.dp))
                                    .then(
                                        if (active) {
                                            Modifier
                                                .background(activeBg)
                                                .border(0.5.dp, pal.outlineVariant, RoundedCornerShape(11.dp))
                                        } else {
                                            Modifier
                                        },
                                    )
                                    .clickable { onSetPolicy(code) }
                                    .padding(horizontal = 6.dp, vertical = 9.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text = label,
                                    color = if (active) pal.primary else pal.onSurfaceVariant,
                                    fontSize = 12.sp,
                                    fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                                    maxLines = 1,
                                    softWrap = false,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }
            }

            // Sessions header
            item(key = "sessions_header") {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 4.dp, vertical = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = "${strings.qdSessionsTitle} (${state.quickDropSessions.size})",
                        style = MaterialTheme.typography.labelLarge,
                        fontWeight = FontWeight.SemiBold,
                        color = pal.onSurfaceVariant,
                    )
                }
            }

            if (state.quickDropSessions.isEmpty()) {
                item(key = "sessions_empty") {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 36.dp, horizontal = 24.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(50.dp)
                                .clip(CircleShape)
                                .background(pal.primary.copy(alpha = 0.08f)),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = BlinkIcons.Forward,
                                contentDescription = null,
                                tint = pal.primary.copy(alpha = 0.72f),
                                modifier = Modifier.size(22.dp),
                            )
                        }
                        Text(
                            text = strings.qdSessionsEmpty,
                            style = MaterialTheme.typography.bodySmall,
                            color = pal.onSurfaceVariant,
                            textAlign = TextAlign.Center,
                        )
                    }
                }
            } else {
                items(
                    state.quickDropSessions,
                    key = { "sess-${it.sessionId.joinToString("")}" },
                ) { sess ->
                    QuickDropSessionCard(
                        session = sess,
                        onCancel = { onCancelSession(sess.sessionId) },
                    )
                }
            }
        }
    }
}

@Composable
private fun QuickDropSecondaryActionPill(
    label: String,
    icon: ImageVector,
    enabled: Boolean,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val pal = LocalBlinkPalette.current
    val bg = if (enabled) {
        pal.surfaceContainer.copy(alpha = if (pal.isDark) 0.85f else 0.92f)
    } else {
        pal.surfaceLow.copy(alpha = 0.65f)
    }
    val fg = if (enabled) pal.onSurface else pal.onSurfaceVariant.copy(alpha = 0.45f)
    val iconTint = if (enabled) pal.primary else pal.onSurfaceVariant.copy(alpha = 0.4f)

    Row(
        modifier = modifier
            .height(42.dp)
            .clip(CircleShape)
            .background(bg)
            .border(0.5.dp, pal.outlineVariant, CircleShape)
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = iconTint,
            modifier = Modifier.size(15.dp),
        )
        Spacer(Modifier.width(4.dp))
        Text(
            text = label,
            color = fg,
            maxLines = 1,
            softWrap = false,
            fontSize = 12.5.sp,
            fontWeight = FontWeight.Medium,
        )
    }
}

@Composable
private fun QuickDropPeerTile(
    device: FfiDeviceInfo,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val pal = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val badge = when (device.trustLevel.toInt()) {
        2 -> strings.qdSelfBadge
        1 -> strings.qdVerifiedBadge
        else -> strings.qdUnverifiedBadge
    }
    val icon = when (device.osName.lowercase()) {
        "android", "ios" -> BlinkIcons.Smartphone
        else -> BlinkIcons.Laptop
    }
    val bg = if (selected) pal.primary.copy(alpha = if (pal.isDark) 0.22f else 0.09f) else pal.surfaceLow
    val borderColor = if (selected) pal.primary.copy(alpha = if (pal.isDark) 0.55f else 0.42f) else pal.outlineVariant
    val iconBg = if (selected) pal.primary.copy(alpha = if (pal.isDark) 0.30f else 0.14f) else pal.surfaceContainer
    val iconTint = if (selected) pal.primary else pal.onSurfaceVariant

    Row(
        modifier = Modifier
            .widthIn(min = 148.dp, max = 216.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(bg)
            .border(1.dp, borderColor, RoundedCornerShape(16.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(
            modifier = Modifier
                .size(36.dp)
                .clip(CircleShape)
                .background(iconBg),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = iconTint,
                modifier = Modifier.size(18.dp),
            )
        }
        Column(modifier = Modifier.weight(1f, fill = false), verticalArrangement = Arrangement.spacedBy(1.dp)) {
            Text(
                text = device.nickname,
                color = if (selected) pal.primary else pal.onSurface,
                fontSize = 13.5.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = badge,
                color = pal.onSurfaceVariant,
                fontSize = 11.sp,
                maxLines = 1,
            )
        }
        if (selected) {
            Box(
                modifier = Modifier
                    .size(18.dp)
                    .clip(CircleShape)
                    .background(pal.primary),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = BlinkIcons.Check,
                    contentDescription = null,
                    tint = pal.onPrimary,
                    modifier = Modifier.size(11.dp),
                )
            }
        }
    }
}

@Composable
private fun IncomingQuickDropCard(
    session: FfiQuickDropSessionView,
    onAccept: () -> Unit,
    onDecline: () -> Unit,
) {
    val pal = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val summary = summarizeQuickDropFiles(session, strings.qdFilesCount(session.files.size))
    GlassCard(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(pal.primary.copy(alpha = 0.06f))
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(38.dp)
                        .clip(CircleShape)
                        .background(pal.primary.copy(alpha = 0.14f)),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = BlinkIcons.Download,
                        contentDescription = null,
                        tint = pal.primary,
                        modifier = Modifier.size(18.dp),
                    )
                }
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(
                        text = "${strings.qdIncomingTitle} · ${strings.qdIncomingFrom(session.peerName)}",
                        fontWeight = FontWeight.SemiBold,
                        fontSize = 13.5.sp,
                        color = pal.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = "$summary · ${formatQuickDropBytes(session.totalBytes)}",
                        fontSize = 12.sp,
                        color = pal.onSurfaceVariant,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                OutlinedButton(
                    onClick = onDecline,
                    modifier = Modifier
                        .weight(1f)
                        .height(40.dp),
                    shape = CircleShape,
                    border = BorderStroke(0.75.dp, pal.outlineVariant),
                    colors = ButtonDefaults.outlinedButtonColors(
                        containerColor = pal.surfaceLow,
                        contentColor = pal.onSurfaceVariant,
                    ),
                ) {
                    Text(strings.qdDecline, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                }
                Button(
                    onClick = onAccept,
                    modifier = Modifier
                        .weight(1f)
                        .height(40.dp),
                    shape = CircleShape,
                    elevation = ButtonDefaults.buttonElevation(
                        defaultElevation = 0.dp,
                        pressedElevation = 0.dp,
                    ),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = pal.primary,
                        contentColor = pal.onPrimary,
                    ),
                ) {
                    Text(strings.qdAccept, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }
}

@Composable
private fun QuickDropSessionCard(
    session: FfiQuickDropSessionView,
    onCancel: () -> Unit,
) {
    val pal = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val dirLabel = when {
        session.direction == QD_DIR_SENDING && session.status == QD_STATUS_COMPLETED -> strings.qdDirSent
        session.direction == QD_DIR_RECEIVING && session.status == QD_STATUS_COMPLETED -> strings.qdDirReceived
        session.direction == QD_DIR_SENDING -> strings.qdDirSending
        else -> strings.qdDirReceiving
    }
    val dirIcon = if (session.direction == QD_DIR_SENDING) BlinkIcons.ArrowUp else BlinkIcons.ArrowDown
    val (statusLabel, statusColor) = when (session.status) {
        QD_STATUS_PENDING -> strings.qdStatusPending to pal.primary
        QD_STATUS_TRANSFERRING -> strings.qdStatusTransferring to pal.primary
        QD_STATUS_COMPLETED -> strings.qdStatusCompleted to pal.success
        QD_STATUS_DECLINED -> strings.qdStatusDeclined to pal.onSurfaceVariant
        QD_STATUS_CANCELLED -> strings.qdStatusCancelled to pal.onSurfaceVariant
        else -> strings.qdStatusFailed to pal.error
    }
    val summary = summarizeQuickDropFiles(session, strings.qdFilesCount(session.files.size))
    val sizeLabel = if (session.status == QD_STATUS_COMPLETED) {
        formatQuickDropBytes(session.totalBytes)
    } else {
        "${formatQuickDropBytes(session.transferredBytes)} / ${formatQuickDropBytes(session.totalBytes)}"
    }

    GlassCard(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 13.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(38.dp)
                        .clip(CircleShape)
                        .background(statusColor.copy(alpha = 0.12f)),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = dirIcon,
                        contentDescription = null,
                        tint = statusColor,
                        modifier = Modifier.size(18.dp),
                    )
                }
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(
                        text = summary,
                        fontSize = 13.5.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = pal.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = "$dirLabel ${session.peerName} · $sizeLabel",
                        fontSize = 11.5.sp,
                        color = pal.onSurfaceVariant,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                StatusBadgePill(
                    text = statusLabel,
                    containerColor = statusColor.copy(alpha = 0.12f),
                    contentColor = statusColor,
                )
            }

            if (session.status == QD_STATUS_TRANSFERRING) {
                val pct = if (session.totalBytes > 0uL) {
                    (session.transferredBytes.toFloat() / session.totalBytes.toFloat()).coerceIn(0f, 1f)
                } else 0f
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    LinearProgressIndicator(
                        progress = { pct },
                        modifier = Modifier
                            .weight(1f)
                            .height(4.dp)
                            .clip(CircleShape),
                        color = pal.primary,
                        trackColor = pal.surfaceContainer,
                    )
                    Text(
                        text = "${(pct * 100).toInt()}%",
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Medium,
                        color = pal.primary,
                    )
                }
            }

            if (session.status == QD_STATUS_PENDING || session.status == QD_STATUS_TRANSFERRING) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    TextButton(
                        onClick = onCancel,
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 2.dp),
                    ) {
                        Text(strings.qdCancel, color = pal.error, fontSize = 12.sp)
                    }
                }
            } else if (session.status == QD_STATUS_COMPLETED && session.direction == QD_DIR_RECEIVING) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    Icon(
                        imageVector = BlinkIcons.FolderOpen,
                        contentDescription = null,
                        tint = pal.success,
                        modifier = Modifier.size(13.dp),
                    )
                    Text(
                        text = strings.qdSavedToDownloads,
                        fontSize = 11.sp,
                        color = pal.success,
                        fontWeight = FontWeight.Medium,
                    )
                }
            }

            session.error?.let { err ->
                Text(text = err, fontSize = 11.sp, color = pal.error)
            }
        }
    }
}

private fun formatQuickDropBytes(bytes: ULong): String {
    val b = bytes.toDouble()
    return when {
        b >= 1024.0 * 1024.0 * 1024.0 -> String.format("%.2f GB", b / (1024.0 * 1024.0 * 1024.0))
        b >= 1024.0 * 1024.0 -> String.format("%.1f MB", b / (1024.0 * 1024.0))
        b >= 1024.0 -> String.format("%.1f KB", b / 1024.0)
        else -> "${bytes} B"
    }
}
