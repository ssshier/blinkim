package dev.blinkim.android.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.BlinkViewModel
import dev.blinkim.android.sortQuickDropOnlinePeers
import dev.blinkim.android.toHexPrefix
import dev.blinkim.android.ui.components.DeviceIconBadge
import dev.blinkim.android.ui.components.GlassDialog
import dev.blinkim.android.ui.components.GlassDialogSection
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.components.deviceOsIcon
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiTrustLevel

@Composable
internal fun PendingShareDialogHost(state: BlinkUiState, vm: BlinkViewModel) {
    val share = state.pendingShare ?: return
    if (!state.isReady) return
    val strings = LocalBlinkStrings.current
    var forceChatPicker by remember(share) { mutableStateOf(false) }
    val qdPeers = remember(state.devices, state.selfDeviceId, share) {
        if (share.uris.isNotEmpty()) sortQuickDropOnlinePeers(state.devices, state.selfDeviceId)
        else emptyList()
    }
    if (share.preferQuickDrop && !forceChatPicker) {
        QuickDropShareDialog(
            fileCount = share.uris.size,
            devices = qdPeers,
            onDismiss = { vm.dismissIncomingShare() },
            onSelectDevice = { devId -> vm.confirmIncomingShareViaQuickDrop(devId) },
            onRefresh = { vm.refreshAll() },
            onSwitchToChat = { forceChatPicker = true },
        )
    } else {
        ConversationPickerDialog(
            title = strings.dialogShareTitle,
            conversations = state.conversations,
            onDismiss = { vm.dismissIncomingShare() },
            onSelect = { targetId -> vm.confirmIncomingShare(targetId) },
            quickDropDevices = qdPeers,
            onSelectQuickDrop = if (qdPeers.isNotEmpty()) { devId -> vm.confirmIncomingShareViaQuickDrop(devId) } else null,
        )
    }
}

@Composable
internal fun QuickDropShareDialog(
    fileCount: Int,
    devices: List<FfiDeviceInfo>,
    onDismiss: () -> Unit,
    onSelectDevice: (ByteArray) -> Unit,
    onRefresh: () -> Unit,
    onSwitchToChat: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    GlassDialog(
        onDismissRequest = onDismiss,
        title = strings.qdShareDirectTitle,
        subtitle = {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                StatusBadgePill(
                    text = strings.qdFilesCount(fileCount),
                    containerColor = palette.primaryContainer,
                    contentColor = palette.onPrimaryContainer,
                )
                Text(
                    text = strings.qdSubtitle,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        },
        showCloseButton = true,
        footer = {
            OutlinedButton(
                onClick = onSwitchToChat,
                shape = CircleShape,
                modifier = Modifier.fillMaxWidth().height(42.dp),
                colors = ButtonDefaults.outlinedButtonColors(
                    containerColor = palette.controlTrack,
                    contentColor = palette.onSurface,
                ),
                border = BorderStroke(0.5.dp, palette.outlineVariant),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
            ) {
                Icon(BlinkIcons.MessageSquare, null, modifier = Modifier.size(15.dp))
                Spacer(Modifier.width(6.dp))
                Text(strings.qdShareSwitchToChat, fontSize = 13.sp, fontWeight = FontWeight.Medium)
            }
        },
    ) {
        if (devices.isEmpty()) {
            GlassDialogSection(contentPadding = PaddingValues(16.dp)) {
                Column(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = strings.qdShareNoPeers,
                        style = MaterialTheme.typography.titleSmall,
                        color = palette.onSurface,
                    )
                    Text(
                        text = strings.qdNoOnlineDesc,
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(4.dp))
                    OutlinedButton(
                        onClick = onRefresh,
                        shape = CircleShape,
                        colors = ButtonDefaults.outlinedButtonColors(
                            containerColor = palette.tintSoft,
                            contentColor = palette.primary,
                        ),
                        border = BorderStroke(0.5.dp, palette.primary.copy(alpha = 0.28f)),
                    ) {
                        Icon(BlinkIcons.RefreshCw, null, modifier = Modifier.size(14.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(strings.pairQrRefresh, fontSize = 12.5.sp, fontWeight = FontWeight.Medium)
                    }
                }
            }
        } else {
            GlassDialogSection(contentPadding = PaddingValues(0.dp)) {
                LazyColumn(
                    modifier = Modifier.fillMaxWidth().heightIn(max = 320.dp),
                ) {
                    itemsIndexed(
                        devices,
                        key = { _, d -> "qd-direct-${d.deviceId.toHexPrefix(d.deviceId.size)}" },
                    ) { index, dev ->
                        val (badgeText, badgeBg, badgeFg) = when (dev.trustLevel) {
                            FfiTrustLevel.SELF_CLUSTER -> Triple(
                                strings.qdSelfBadge,
                                palette.primaryContainer,
                                palette.onPrimaryContainer,
                            )
                            FfiTrustLevel.VERIFIED -> Triple(
                                strings.qdVerifiedBadge,
                                palette.tintSoft,
                                palette.primary,
                            )
                            FfiTrustLevel.UNVERIFIED -> Triple(
                                strings.qdUnverifiedBadge,
                                palette.controlTrack,
                                palette.onSurfaceVariant,
                            )
                        }
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onSelectDevice(dev.deviceId) }
                                .padding(horizontal = 12.dp, vertical = 11.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            DeviceIconBadge(
                                icon = deviceOsIcon(dev.osName),
                                size = 36.dp,
                                iconSize = 18.dp,
                                containerColor = palette.tintSoft,
                                contentColor = palette.primary,
                            )
                            Column(
                                modifier = Modifier.weight(1f),
                                verticalArrangement = Arrangement.spacedBy(3.dp),
                            ) {
                                Text(
                                    text = dev.nickname,
                                    style = MaterialTheme.typography.titleSmall,
                                    color = palette.onSurface,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                StatusBadgePill(
                                    text = badgeText,
                                    containerColor = badgeBg,
                                    contentColor = badgeFg,
                                )
                            }
                            Icon(
                                imageVector = BlinkIcons.Zap,
                                contentDescription = null,
                                tint = palette.primary,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                        if (index < devices.lastIndex) {
                            HorizontalDivider(
                                modifier = Modifier.padding(start = 58.dp, end = 12.dp),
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
