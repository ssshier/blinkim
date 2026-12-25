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
import dev.blinkim.android.ui.components.BlinkSegmentedControl
import dev.blinkim.android.ui.components.BlinkSegmentedOption
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.GlassCircleIconButton
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiQuickDropSessionView
import uniffi.blink_ffi.FfiQuickDropDirection
import uniffi.blink_ffi.FfiQuickDropReceivePolicy
import uniffi.blink_ffi.FfiQuickDropStatus
import uniffi.blink_ffi.FfiTrustLevel


internal const val QD_STATUS_FAILED: UByte = 5u

@Composable
fun QuickDropScreen(
    state: BlinkUiState,
    onBack: () -> Unit,
    onSelectTarget: (ByteArray) -> Unit,
    onSetPolicy: (FfiQuickDropReceivePolicy) -> Unit,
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
            it.direction == FfiQuickDropDirection.RECEIVING && it.status == FfiQuickDropStatus.PENDING_OFFER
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
                contentDescription = strings.actionBack,
                onClick = onBack,
                containerColor = pal.controlTrack,
                borderColor = Color.Transparent,
            )
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
                Text(
                    text = strings.qdTitle,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                    letterSpacing = (-0.2).sp,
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
                        .background(pal.controlTrack)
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
                GlassCard(modifier = Modifier.fillMaxWidth(), contentPadding = 14.dp) {
                    Column(
                        verticalArrangement = Arrangement.spacedBy(12.dp),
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
                        } else if (onlinePeers.size <= 2) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                onlinePeers.forEach { dev ->
                                    val active = selectedPeer?.deviceId?.contentEquals(dev.deviceId) == true
                                    QuickDropPeerTile(
                                        device = dev,
                                        selected = active,
                                        onClick = { onSelectTarget(dev.deviceId) },
                                        modifier = Modifier.weight(1f),
                                    )
                                }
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
                                        modifier = Modifier.widthIn(min = 152.dp, max = 216.dp),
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
                                    overflow = TextOverflow.Ellipsis,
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
                    BlinkSegmentedControl(
                        options = listOf(
                            BlinkSegmentedOption(FfiQuickDropReceivePolicy.AUTO_ACCEPT_SELF, strings.qdPolicyAutoSelf),
                            BlinkSegmentedOption(FfiQuickDropReceivePolicy.AUTO_ACCEPT_ALL, strings.qdPolicyAutoAll),
                            BlinkSegmentedOption(FfiQuickDropReceivePolicy.ALWAYS_ASK, strings.qdPolicyAlwaysAsk),
                        ),
                        selected = state.quickDropPolicy,
                        onSelect = onSetPolicy,
                    )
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

