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


@Composable
internal fun QuickDropSecondaryActionPill(
    label: String,
    icon: ImageVector,
    enabled: Boolean,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val pal = LocalBlinkPalette.current
    val bg = if (enabled) pal.controlTrack else pal.surfaceLow.copy(alpha = 0.65f)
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
            overflow = TextOverflow.Ellipsis,
            fontSize = 12.5.sp,
            fontWeight = FontWeight.Medium,
        )
    }
}

@Composable
internal fun QuickDropPeerTile(
    device: FfiDeviceInfo,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val pal = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val badge = when (device.trustLevel) {
        FfiTrustLevel.SELF_CLUSTER -> strings.qdSelfBadge
        FfiTrustLevel.VERIFIED -> strings.qdVerifiedBadge
        FfiTrustLevel.UNVERIFIED -> strings.qdUnverifiedBadge
    }
    val icon = when (device.osName.lowercase()) {
        "android", "ios" -> BlinkIcons.Smartphone
        else -> BlinkIcons.Laptop
    }
    val bg = if (selected) pal.tintSoft else pal.surfaceLow
    val borderColor = if (selected) pal.tintBorder else pal.outlineVariant
    val iconBg = if (selected) pal.badgeBg(pal.primary) else pal.controlTrack
    val iconTint = if (selected) pal.primary else pal.onSurfaceVariant

    Row(
        modifier = modifier
            .clip(RoundedCornerShape(16.dp))
            .background(bg)
            .border(0.5.dp, borderColor, RoundedCornerShape(16.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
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
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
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
internal fun IncomingQuickDropCard(
    session: FfiQuickDropSessionView,
    onAccept: () -> Unit,
    onDecline: () -> Unit,
) {
    val pal = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val summary = summarizeQuickDropFiles(session, strings.qdFilesCount(session.files.size))
    GlassCard(modifier = Modifier.fillMaxWidth(), contentPadding = 0.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(pal.primary.copy(alpha = 0.06f))
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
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
internal fun QuickDropSessionCard(
    session: FfiQuickDropSessionView,
    onCancel: () -> Unit,
) {
    val pal = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val dirLabel = when {
        session.direction == FfiQuickDropDirection.SENDING && session.status == FfiQuickDropStatus.COMPLETED -> strings.qdDirSent
        session.direction == FfiQuickDropDirection.RECEIVING && session.status == FfiQuickDropStatus.COMPLETED -> strings.qdDirReceived
        session.direction == FfiQuickDropDirection.SENDING -> strings.qdDirSending
        else -> strings.qdDirReceiving
    }
    val dirIcon = if (session.direction == FfiQuickDropDirection.SENDING) BlinkIcons.ArrowUp else BlinkIcons.ArrowDown
    val (statusLabel, statusColor) = when (session.status) {
        FfiQuickDropStatus.PENDING_OFFER -> strings.qdStatusPending to pal.primary
        FfiQuickDropStatus.TRANSFERRING -> strings.qdStatusTransferring to pal.primary
        FfiQuickDropStatus.COMPLETED -> strings.qdStatusCompleted to pal.success
        FfiQuickDropStatus.DECLINED -> strings.qdStatusDeclined to pal.onSurfaceVariant
        FfiQuickDropStatus.CANCELLED -> strings.qdStatusCancelled to pal.onSurfaceVariant
        else -> strings.qdStatusFailed to pal.error
    }
    val summary = summarizeQuickDropFiles(session, strings.qdFilesCount(session.files.size))
    val sizeLabel = if (session.status == FfiQuickDropStatus.COMPLETED) {
        formatQuickDropBytes(session.totalBytes)
    } else {
        "${formatQuickDropBytes(session.transferredBytes)} / ${formatQuickDropBytes(session.totalBytes)}"
    }

    GlassCard(modifier = Modifier.fillMaxWidth(), contentPadding = 0.dp) {
        Column(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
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
                    containerColor = pal.badgeBg(statusColor),
                    contentColor = statusColor,
                )
            }

            if (session.status == FfiQuickDropStatus.TRANSFERRING) {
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

            if (session.status == FfiQuickDropStatus.PENDING_OFFER || session.status == FfiQuickDropStatus.TRANSFERRING) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .clickable(onClick = onCancel)
                            .padding(horizontal = 10.dp, vertical = 4.dp),
                    ) {
                        Text(
                            text = strings.qdCancel,
                            color = pal.error,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                }
            } else if (session.status == FfiQuickDropStatus.COMPLETED && session.direction == FfiQuickDropDirection.RECEIVING) {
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

internal fun formatQuickDropBytes(bytes: ULong): String {
    val b = bytes.toDouble()
    return when {
        b >= 1024.0 * 1024.0 * 1024.0 -> String.format("%.2f GB", b / (1024.0 * 1024.0 * 1024.0))
        b >= 1024.0 * 1024.0 -> String.format("%.1f MB", b / (1024.0 * 1024.0))
        b >= 1024.0 -> String.format("%.1f KB", b / 1024.0)
        else -> "${bytes} B"
    }
}
