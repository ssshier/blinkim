package dev.blinkim.android.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.IncomingPairingPrompt
import dev.blinkim.android.OutgoingPairingState
import dev.blinkim.android.SelfUpgradePrompt
import dev.blinkim.android.toHexPrefix
import dev.blinkim.android.ui.components.DeviceIconBadge
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.GlassCircleIconButton
import dev.blinkim.android.ui.components.GlassDialog
import dev.blinkim.android.ui.components.GlassDialogSection
import dev.blinkim.android.ui.components.GlassHeader
import dev.blinkim.android.ui.components.GlassSearchBar
import dev.blinkim.android.ui.components.GlassTextField
import dev.blinkim.android.ui.components.PresenceDot
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.components.deviceOsIcon
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiTrustLevel

@Composable
fun DevicesScreen(
    state: BlinkUiState,
    onRefresh: () -> Unit,
    onSearchQueryChange: (String) -> Unit,
    onConnectManual: (String) -> Unit,
    onOpenDirectChat: (ByteArray) -> Unit,
    onStartPairing: (FfiDeviceInfo) -> Unit,
    onRemoveDevice: (ByteArray) -> Unit,
    onConfirmPairing: (ByteArray, String, Boolean) -> Unit,
    onDismissPairing: () -> Unit,
    onRequestSelfUpgrade: (FfiDeviceInfo) -> Unit,
    onRespondSelfUpgrade: (ByteArray, Boolean) -> Unit,
    onCancelSelfUpgrade: (ByteArray) -> Unit,
    onOpenPairingQr: (Boolean) -> Unit,
    onDismissPairingQr: () -> Unit,
    onOpenPairingScanner: () -> Unit,
    onCopyPairingUri: (String) -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    var removalTarget by remember { mutableStateOf<FfiDeviceInfo?>(null) }
    var showManualDialog by remember { mutableStateOf(false) }

    val filteredDevices = remember(state.devices, state.deviceSearchQuery) {
        val q = state.deviceSearchQuery.trim().lowercase()
        if (q.isEmpty()) state.devices
        else state.devices.filter { dev ->
            dev.nickname.lowercase().contains(q) ||
                dev.shortFingerprint.lowercase().contains(q) ||
                (dev.lastIp?.lowercase()?.contains(q) == true) ||
                dev.osName.lowercase().contains(q)
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        GlassHeader(
            title = strings.devicesTitle,
            badgeText = "${state.onlinePeerCount} ${strings.lanOnlineSuffix}",
            actionIcon = BlinkIcons.Link,
            actionContentDescription = strings.manualConnectTitle,
            onActionClick = { showManualDialog = true },
        )

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 104.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            item(key = "device_search") {
                GlassSearchBar(
                    query = state.deviceSearchQuery,
                    onQueryChange = onSearchQueryChange,
                    placeholder = strings.devicesSearchPlaceholder,
                )
            }

            item(key = "qr_pairing_actions") {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Button(
                        onClick = onOpenPairingScanner,
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = palette.primary,
                            contentColor = palette.onPrimary,
                        ),
                        elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 9.dp),
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(
                            imageVector = BlinkIcons.ScanQrCode,
                            contentDescription = null,
                            modifier = Modifier.size(16.dp),
                        )
                        Spacer(Modifier.size(6.dp))
                        Text(strings.pairQrScan, fontSize = 12.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    OutlinedButton(
                        onClick = { onOpenPairingQr(state.pairingQrAllowSelf) },
                        shape = CircleShape,
                        border = BorderStroke(0.5.dp, palette.outlineVariant),
                        colors = ButtonDefaults.outlinedButtonColors(
                            containerColor = palette.controlTrack,
                            contentColor = palette.primary,
                        ),
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 9.dp),
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(
                            imageVector = BlinkIcons.Link,
                            contentDescription = null,
                            tint = palette.primary,
                            modifier = Modifier.size(16.dp),
                        )
                        Spacer(Modifier.size(6.dp))
                        Text(strings.pairQrShow, fontSize = 12.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }

            // Inline Active SPAKE2 Outgoing Pairing Glass Card (matching reference _3)
            state.outgoingPairing?.let { outgoing ->
                item(key = "outgoing_spake2") {
                    OutgoingPairingGlassCard(
                        outgoing = outgoing,
                        onJoinSelf = { onConfirmPairing(outgoing.deviceId, outgoing.pin, true) },
                        onDismiss = onDismissPairing,
                    )
                }
            }

            // Inline Active SPAKE2 Incoming Pairing Glass Card (matching reference _3)
            state.incomingPairing?.let { incoming ->
                item(key = "incoming_spake2") {
                    IncomingPairingGlassCard(
                        incoming = incoming,
                        onConfirm = { pin, markAsSelf ->
                            onConfirmPairing(incoming.deviceId, pin, markAsSelf)
                        },
                        onDismiss = onDismissPairing,
                    )
                }
            }

            state.outgoingSelfUpgrade?.let { outgoing ->
                item(key = "outgoing_self_upgrade") {
                    OutgoingSelfUpgradeGlassCard(
                        prompt = outgoing,
                        onCancel = { onCancelSelfUpgrade(outgoing.deviceId) },
                    )
                }
            }

            state.incomingSelfUpgrade?.let { incoming ->
                item(key = "incoming_self_upgrade") {
                    IncomingSelfUpgradeGlassCard(
                        prompt = incoming,
                        onAccept = { onRespondSelfUpgrade(incoming.deviceId, true) },
                        onDecline = { onRespondSelfUpgrade(incoming.deviceId, false) },
                    )
                }
            }

            // mDNS Section Header
            item(key = "mdns_header") {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = 4.dp, bottom = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(8.dp)
                                .clip(CircleShape)
                                .background(palette.success),
                        )
                        Text(
                            text = "${strings.lanDiscovered} (${filteredDevices.size})",
                            style = MaterialTheme.typography.titleSmall,
                            color = palette.onSurfaceVariant,
                        )
                    }
                    IconButton(
                        onClick = onRefresh,
                        modifier = Modifier.size(30.dp),
                    ) {
                        Icon(
                            imageVector = BlinkIcons.RefreshCw,
                            contentDescription = strings.pairQrRefresh,
                            tint = palette.primary,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }

            if (filteredDevices.isEmpty()) {
                item(key = "empty_devices") {
                    GlassCard(
                        modifier = Modifier.fillMaxWidth(),
                        contentPadding = 22.dp,
                    ) {
                        Text(
                            text = strings.devicesEmptyTitle,
                            style = MaterialTheme.typography.titleMedium,
                            color = palette.onSurface,
                        )
                        Spacer(Modifier.height(6.dp))
                        Text(
                            text = strings.devicesEmptyDesc,
                            style = MaterialTheme.typography.bodyMedium,
                            color = palette.onSurfaceVariant,
                        )
                    }
                }
            } else {
                items(filteredDevices, key = { it.deviceId.toHexPrefix(it.deviceId.size) }) { dev ->
                    DeviceGlassCard(
                        device = dev,
                        isUpgradeOutgoing = state.outgoingSelfUpgrade?.deviceId?.contentEquals(dev.deviceId) == true,
                        isUpgradeIncoming = state.incomingSelfUpgrade?.deviceId?.contentEquals(dev.deviceId) == true,
                        onOpenDirectChat = { onOpenDirectChat(dev.deviceId) },
                        onStartPairing = { onStartPairing(dev) },
                        onRequestSelfUpgrade = { onRequestSelfUpgrade(dev) },
                        onRemove = { removalTarget = dev },
                    )
                }
            }
        }
    }

    removalTarget?.let { target ->
        GlassDialog(
            onDismissRequest = { removalTarget = null },
            title = strings.actionRemoveDevice,
            showCloseButton = true,
            footer = {
                OutlinedButton(
                    onClick = { removalTarget = null },
                    shape = CircleShape,
                    modifier = Modifier.weight(1f).height(42.dp),
                    colors = ButtonDefaults.outlinedButtonColors(
                        containerColor = palette.controlTrack,
                        contentColor = palette.onSurface,
                    ),
                    border = androidx.compose.foundation.BorderStroke(0.5.dp, palette.outlineVariant),
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
                ) {
                    Text(strings.actionCancel, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                }
                Button(
                    onClick = {
                        removalTarget = null
                        onRemoveDevice(target.deviceId)
                    },
                    shape = CircleShape,
                    modifier = Modifier.weight(1f).height(42.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.error,
                        contentColor = palette.onError,
                    ),
                    elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
                ) { Text(strings.actionRemoveDevice, fontSize = 13.sp, fontWeight = FontWeight.SemiBold) }
            },
        ) {
            GlassDialogSection(contentPadding = PaddingValues(horizontal = 12.dp, vertical = 10.dp)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    DeviceIconBadge(
                        icon = deviceOsIcon(target.osName),
                        size = 36.dp,
                        iconSize = 18.dp,
                    )
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(
                            text = target.nickname.ifBlank { target.shortFingerprint },
                            style = MaterialTheme.typography.titleSmall,
                            color = palette.onSurface,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = target.shortFingerprint,
                            fontSize = 11.5.sp,
                            fontFamily = FontFamily.Monospace,
                            color = palette.primary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
            Text(
                text = strings.removeDeviceInfo,
                style = MaterialTheme.typography.bodyMedium,
                color = palette.onSurfaceVariant,
            )
        }
    }

    if (showManualDialog) {
        var manualIp by remember { mutableStateOf("") }
        val submitManual = {
            if (manualIp.isNotBlank()) {
                onConnectManual(manualIp)
                showManualDialog = false
            }
        }
        GlassDialog(
            onDismissRequest = { showManualDialog = false },
            title = strings.manualConnectTitle,
            showCloseButton = true,
            footer = {
                OutlinedButton(
                    onClick = { showManualDialog = false },
                    shape = CircleShape,
                    modifier = Modifier.weight(1f).height(42.dp),
                    colors = ButtonDefaults.outlinedButtonColors(
                        containerColor = palette.controlTrack,
                        contentColor = palette.onSurface,
                    ),
                    border = androidx.compose.foundation.BorderStroke(0.5.dp, palette.outlineVariant),
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
                ) {
                    Text(strings.actionCancel, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                }
                Button(
                    onClick = submitManual,
                    enabled = manualIp.isNotBlank(),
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
                    Text(strings.actionQuicConnect, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                }
            },
        ) {
            GlassTextField(
                value = manualIp,
                onValueChange = { manualIp = it },
                placeholder = strings.pairQrManualHint,
                leadingIcon = BlinkIcons.Globe,
                textStyle = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
                keyboardOptions = KeyboardOptions(
                    keyboardType = KeyboardType.Uri,
                    imeAction = ImeAction.Done,
                ),
                keyboardActions = KeyboardActions(onDone = { submitManual() }),
            )
        }
    }

    state.pairingQrUri?.let { qrUri ->
        PairingQrDialog(
            uri = qrUri,
            allowSelf = state.pairingQrAllowSelf,
            onToggleAllowSelf = { checked -> onOpenPairingQr(checked) },
            onRefresh = { onOpenPairingQr(state.pairingQrAllowSelf) },
            onCopyUri = { onCopyPairingUri(qrUri) },
            onDismiss = onDismissPairingQr,
        )
    }
}

