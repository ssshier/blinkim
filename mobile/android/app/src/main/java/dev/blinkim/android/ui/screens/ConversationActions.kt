package dev.blinkim.android.ui.screens

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.ConversationType
import dev.blinkim.android.groupInviteCandidates
import dev.blinkim.android.toHexPrefix
import dev.blinkim.android.ui.components.DeviceIconBadge
import dev.blinkim.android.ui.components.GlassDialog
import dev.blinkim.android.ui.components.GlassDialogSection
import dev.blinkim.android.ui.components.SelectionCheckIndicator
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.components.deviceOsIcon
import dev.blinkim.android.ui.components.subtleBorder
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import kotlin.math.abs
import kotlinx.coroutines.launch
import uniffi.blink_ffi.FfiConversationSummary
import uniffi.blink_ffi.FfiDeviceInfo

@Composable
internal fun GroupInviteDialog(
    group: FfiConversationSummary,
    devices: List<FfiDeviceInfo>,
    selfId: ByteArray,
    loadMembers: suspend (ByteArray) -> List<ByteArray>?,
    onCancel: () -> Unit,
    onConfirm: (Set<String>) -> Unit,
) {
    val strings = LocalBlinkStrings.current
    val palette = LocalBlinkPalette.current
    val groupKey = group.convId.toHexPrefix(group.convId.size)
    var members by remember(groupKey, group.currentEpoch) { mutableStateOf<List<ByteArray>?>(null) }
    var selected by remember(groupKey) { mutableStateOf(emptySet<String>()) }
    LaunchedEffect(groupKey, group.currentEpoch) {
        members = loadMembers(group.convId) ?: return@LaunchedEffect onCancel()
    }
    val candidates = remember(devices, members, selfId) {
        members?.let { groupInviteCandidates(devices, it, selfId) }.orEmpty()
    }
    val selection = selected.intersect(candidates.keys)
    LaunchedEffect(candidates.keys) {
        if (members != null) selected = selection
    }

    val candidateIds = remember(candidates) { candidates.keys.toList() }

    GlassDialog(
        onDismissRequest = onCancel,
        title = strings.inviteDevices,
        subtitle = {
            Text(
                text = group.title,
                style = MaterialTheme.typography.bodyMedium,
                color = palette.primary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        },
        showCloseButton = true,
        footer = {
            OutlinedButton(
                onClick = onCancel,
                shape = CircleShape,
                modifier = Modifier.weight(1f).height(42.dp),
                colors = ButtonDefaults.outlinedButtonColors(
                    containerColor = palette.controlTrack,
                    contentColor = palette.onSurface,
                ),
                border = BorderStroke(0.5.dp, palette.outlineVariant),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
            ) {
                Text(strings.actionCancel, fontSize = 13.5.sp, fontWeight = FontWeight.Medium)
            }
            Button(
                enabled = selection.isNotEmpty(),
                onClick = { onConfirm(selection) },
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
                Text(
                    if (selection.isEmpty()) strings.confirmInvite else "${strings.confirmInvite} (${selection.size})",
                    fontSize = 13.5.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
        },
    ) {
        when {
            members == null -> GlassDialogSection(contentPadding = PaddingValues(16.dp)) {
                LinearProgressIndicator(
                    modifier = Modifier.fillMaxWidth().clip(CircleShape),
                    color = palette.primary,
                    trackColor = palette.surfaceContainer,
                )
            }
            candidateIds.isEmpty() -> GlassDialogSection(contentPadding = PaddingValues(16.dp)) {
                Text(
                    text = strings.noInviteDevices,
                    style = MaterialTheme.typography.bodyMedium,
                    color = palette.onSurfaceVariant,
                )
            }
            else -> GlassDialogSection(contentPadding = PaddingValues(0.dp)) {
                LazyColumn(Modifier.fillMaxWidth().heightIn(max = 300.dp)) {
                    itemsIndexed(candidateIds, key = { _, id -> id }) { index, id ->
                        val device = candidates.getValue(id)
                        val checked = id in selection
                        val meta = listOf(
                            device.osName,
                            device.shortFingerprint.takeIf { device.nickname.isNotBlank() },
                        ).filterNotNull().filter { it.isNotBlank() }.joinToString(" · ")
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .background(
                                    if (checked) palette.primaryContainer.copy(alpha = if (palette.isDark) 0.28f else 0.45f)
                                    else Color.Transparent,
                                )
                                .toggleable(checked, role = Role.Checkbox) { pick ->
                                    selected = if (pick) selected + id else selected - id
                                }
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            DeviceIconBadge(
                                icon = deviceOsIcon(device.osName),
                                size = 34.dp,
                                iconSize = 17.dp,
                                containerColor = if (checked) palette.primaryContainer else palette.surfaceContainer,
                                contentColor = if (checked) palette.onPrimaryContainer else palette.onSurfaceVariant,
                            )
                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
                                Text(
                                    text = device.nickname.ifBlank { device.shortFingerprint },
                                    style = MaterialTheme.typography.titleSmall,
                                    color = palette.onSurface,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                if (meta.isNotBlank()) {
                                    Text(
                                        text = meta,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = palette.onSurfaceVariant,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                            SelectionCheckIndicator(checked = checked)
                        }
                        if (index < candidateIds.lastIndex) {
                            HorizontalDivider(
                                modifier = Modifier.padding(start = 56.dp, end = 12.dp),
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
internal fun SwipeConversationRow(
    canDelete: Boolean,
    revealed: Boolean,
    onReveal: (Boolean) -> Unit,
    onDelete: () -> Unit,
    content: @Composable () -> Unit,
) {
    if (!canDelete) {
        // Consume horizontal drags on the built-in chat so they cannot register as taps.
        Box(Modifier.draggable(
            state = rememberDraggableState {},
            orientation = Orientation.Horizontal,
            onDragStarted = { onReveal(false) },
        )) { content() }
        return
    }

    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val density = LocalDensity.current
    val width = 84.dp
    val distance = with(density) { width.toPx() }
    val fling = with(density) { 420.dp.toPx() }
    val settleSpec = remember {
        spring<Float>(
            dampingRatio = Spring.DampingRatioNoBouncy,
            stiffness = Spring.StiffnessMediumLow,
        )
    }
    val offset = remember { Animatable(if (revealed) -distance else 0f) }
    val scope = rememberCoroutineScope()
    var isDragging by remember { mutableStateOf(false) }
    var dragAccum by remember { mutableFloatStateOf(0f) }

    LaunchedEffect(distance) {
        offset.updateBounds(lowerBound = -distance, upperBound = 0f)
    }
    LaunchedEffect(revealed, distance) {
        if (isDragging) return@LaunchedEffect
        val target = if (revealed) -distance else 0f
        if (abs(offset.targetValue - target) > 0.5f || (!offset.isRunning && abs(offset.value - target) > 0.5f)) {
            offset.animateTo(targetValue = target, animationSpec = settleSpec)
        }
    }

    val swipe = rememberDraggableState { delta ->
        val next = (dragAccum + delta).coerceIn(-distance, 0f)
        dragAccum = next
        scope.launch { offset.snapTo(next) }
    }

    val currentOffset = offset.value
    val progress = (-currentOffset / distance).coerceIn(0f, 1f)

    Box(
        Modifier.fillMaxWidth()
            .semantics {
                customActions = listOf(CustomAccessibilityAction(strings.actionDeleteConversation) {
                    onDelete()
                    true
                })
            }
            .draggable(
                state = swipe,
                orientation = Orientation.Horizontal,
                onDragStarted = {
                    isDragging = true
                    dragAccum = offset.value
                    scope.launch { offset.stop() }
                    if (!revealed) onReveal(false)
                },
                onDragStopped = { velocity ->
                    val open = when {
                        velocity < -fling -> true
                        velocity > fling -> false
                        else -> dragAccum <= -distance * 0.45f
                    }
                    val target = if (open) -distance else 0f
                    isDragging = false
                    onReveal(open)
                    scope.launch {
                        offset.animateTo(
                            targetValue = target,
                            initialVelocity = velocity,
                            animationSpec = settleSpec,
                        )
                    }
                },
            ),
    ) {
        if (currentOffset < -0.5f || revealed) {
            val revealWidth = with(density) { (-currentOffset).coerceAtLeast(0f).toDp() }
            val actionAlpha = ((progress - 0.05f) / 0.95f).coerceIn(0f, 1f)
            val actionScaleX = 0.86f + 0.14f * progress
            val actionScaleY = 0.92f + 0.08f * progress
            Box(Modifier.matchParentSize(), contentAlignment = Alignment.CenterEnd) {
                Box(
                    modifier = Modifier
                        .width(revealWidth)
                        .fillMaxHeight()
                        .clipToBounds(),
                    contentAlignment = Alignment.CenterEnd,
                ) {
                    Column(
                        modifier = Modifier
                            .requiredWidth(width - 8.dp)
                            .fillMaxHeight()
                            .graphicsLayer {
                                alpha = actionAlpha
                                scaleX = actionScaleX
                                scaleY = actionScaleY
                                translationX = (1f - progress) * (distance * 0.25f)
                                transformOrigin = TransformOrigin(1f, 0.5f)
                            }
                            .clip(RoundedCornerShape(16.dp))
                            .background(palette.error)
                            .clickable(enabled = revealed && !isDragging, onClick = onDelete),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
                    ) {
                        Icon(BlinkIcons.Trash2, null, tint = palette.onError)
                        Text(strings.actionDelete, color = palette.onError, style = MaterialTheme.typography.labelMedium)
                    }
                }
            }
        }
        Box(Modifier.graphicsLayer { translationX = currentOffset }) {
            content()
        }
    }
}

@Composable
internal fun DeleteConversationDialog(
    conversation: FfiConversationSummary,
    onCancel: () -> Unit,
    onConfirm: () -> Unit,
) {
    val strings = LocalBlinkStrings.current
    val palette = LocalBlinkPalette.current
    val icon = when (conversation.convType) {
        ConversationType.SELF_CLUSTER -> BlinkIcons.Bookmark
        ConversationType.GROUP -> BlinkIcons.Users
        else -> BlinkIcons.User
    }
    GlassDialog(
        onDismissRequest = onCancel,
        title = strings.actionDeleteConversation,
        showCloseButton = true,
        footer = {
            OutlinedButton(
                onClick = onCancel,
                shape = CircleShape,
                modifier = Modifier.weight(1f).height(42.dp),
                colors = ButtonDefaults.outlinedButtonColors(
                    containerColor = palette.controlTrack,
                    contentColor = palette.onSurface,
                ),
                border = BorderStroke(0.5.dp, palette.outlineVariant),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
            ) {
                Text(strings.actionCancel, fontSize = 13.5.sp, fontWeight = FontWeight.Medium)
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
                Text(strings.actionDelete, fontSize = 13.5.sp, fontWeight = FontWeight.SemiBold)
            }
        },
    ) {
        GlassDialogSection(contentPadding = PaddingValues(horizontal = 12.dp, vertical = 10.dp)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                DeviceIconBadge(
                    icon = icon,
                    size = 34.dp,
                    iconSize = 17.dp,
                    containerColor = if (conversation.convType == ConversationType.GROUP) palette.controlTrack else palette.tintSoft,
                    contentColor = if (conversation.convType == ConversationType.GROUP) palette.onSurfaceVariant else palette.primary,
                )
                Text(
                    text = conversation.title,
                    style = MaterialTheme.typography.titleSmall,
                    color = palette.onSurface,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
            }
        }
        Spacer(Modifier.height(10.dp))
        Text(
            text = strings.deleteConversationInfo,
            style = MaterialTheme.typography.bodyMedium,
            color = palette.onSurfaceVariant,
        )
    }
}

@Composable
internal fun ConversationPickerDialog(
    title: String,
    conversations: List<FfiConversationSummary>,
    onDismiss: () -> Unit,
    onSelect: (ByteArray) -> Unit,
    quickDropDevices: List<uniffi.blink_ffi.FfiDeviceInfo> = emptyList(),
    onSelectQuickDrop: ((ByteArray) -> Unit)? = null,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    GlassDialog(
        onDismissRequest = onDismiss,
        title = title,
        showCloseButton = true,
    ) {
        if (quickDropDevices.isNotEmpty() && onSelectQuickDrop != null) {
            Text(
                text = strings.qdShareViaQuickDrop,
                style = MaterialTheme.typography.labelMedium,
                color = palette.primary,
                modifier = Modifier.padding(bottom = 6.dp),
            )
            GlassDialogSection(contentPadding = PaddingValues(0.dp)) {
                LazyColumn(
                    modifier = Modifier.fillMaxWidth().heightIn(max = 150.dp),
                ) {
                    itemsIndexed(quickDropDevices, key = { _, d -> "qd-${d.deviceId.toHexPrefix(d.deviceId.size)}" }) { index, dev ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onSelectQuickDrop(dev.deviceId) }
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            DeviceIconBadge(
                                icon = BlinkIcons.Forward,
                                size = 34.dp,
                                iconSize = 17.dp,
                                containerColor = palette.primaryContainer,
                                contentColor = palette.onPrimaryContainer,
                            )
                            Text(
                                text = dev.nickname,
                                modifier = Modifier.weight(1f),
                                style = MaterialTheme.typography.titleSmall,
                                color = palette.onSurface,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        if (index < quickDropDevices.lastIndex) {
                            HorizontalDivider(
                                modifier = Modifier.padding(start = 56.dp, end = 12.dp),
                                thickness = 0.5.dp,
                                color = palette.outlineVariant,
                            )
                        }
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
        }
        GlassDialogSection(contentPadding = PaddingValues(0.dp)) {
            LazyColumn(
                modifier = Modifier.fillMaxWidth().heightIn(max = 340.dp),
            ) {
                itemsIndexed(conversations, key = { _, it -> it.convId.toHexPrefix(it.convId.size) }) { index, conv ->
                    val isGroup = conv.convType == ConversationType.GROUP
                    val icon = when (conv.convType) {
                        ConversationType.SELF_CLUSTER -> BlinkIcons.Bookmark
                        ConversationType.GROUP -> BlinkIcons.Users
                        else -> BlinkIcons.User
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { onSelect(conv.convId) }
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        DeviceIconBadge(
                            icon = icon,
                            size = 34.dp,
                            iconSize = 17.dp,
                            containerColor = if (isGroup) palette.controlTrack else palette.tintSoft,
                            contentColor = if (isGroup) palette.onSurfaceVariant else palette.primary,
                        )
                        Text(
                            text = conv.title,
                            modifier = Modifier.weight(1f),
                            style = MaterialTheme.typography.titleSmall,
                            color = palette.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (conv.pinned) {
                            Icon(BlinkIcons.Pin, null, tint = palette.onSurfaceVariant, modifier = Modifier.size(14.dp))
                        }
                    }
                    if (index < conversations.lastIndex) {
                        HorizontalDivider(
                            modifier = Modifier.padding(start = 56.dp, end = 12.dp),
                            thickness = 0.5.dp,
                            color = palette.outlineVariant,
                        )
                    }
                }
            }
        }
    }
}

private fun formatMemberFingerprint(memberId: ByteArray): String =
    memberId.toHexPrefix(4).uppercase().chunked(4).joinToString("-")

@Composable
internal fun GroupMembersDialog(
    group: FfiConversationSummary,
    devices: List<FfiDeviceInfo>,
    selfId: ByteArray,
    selfName: String,
    selfFingerprint: String = "",
    loadMembers: suspend (ByteArray) -> List<ByteArray>?,
    onDismiss: () -> Unit,
    onInvite: () -> Unit,
    onRemoveMember: (ByteArray) -> Unit,
    onRotateKey: () -> Unit,
    onLeaveGroup: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val groupKey = group.convId.toHexPrefix(group.convId.size)
    var members by remember(groupKey, group.currentEpoch) { mutableStateOf<List<ByteArray>?>(null) }
    var confirmLeave by remember { mutableStateOf(false) }

    LaunchedEffect(groupKey, group.currentEpoch) {
        members = loadMembers(group.convId)
    }

    if (confirmLeave) {
        GlassDialog(
            onDismissRequest = { confirmLeave = false },
            title = strings.actionLeaveGroup,
            showCloseButton = true,
            footer = {
                OutlinedButton(
                    onClick = { confirmLeave = false },
                    shape = CircleShape,
                    modifier = Modifier.weight(1f).height(42.dp),
                    colors = ButtonDefaults.outlinedButtonColors(
                        containerColor = palette.controlTrack,
                        contentColor = palette.onSurface,
                    ),
                    border = BorderStroke(0.5.dp, palette.outlineVariant),
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
                ) {
                    Text(strings.actionCancel, fontSize = 13.5.sp, fontWeight = FontWeight.Medium)
                }
                Button(
                    onClick = {
                        confirmLeave = false
                        onDismiss()
                        onLeaveGroup()
                    },
                    shape = CircleShape,
                    modifier = Modifier.weight(1f).height(42.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.error,
                        contentColor = palette.onError,
                    ),
                    elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
                ) {
                    Text(strings.actionLeaveGroup, fontSize = 13.5.sp, fontWeight = FontWeight.SemiBold)
                }
            },
        ) {
            Text(
                text = strings.confirmLeaveGroupInfo,
                style = MaterialTheme.typography.bodyMedium,
                color = palette.onSurfaceVariant,
            )
        }
        return
    }

    val destructiveTint = palette.error.copy(alpha = if (palette.isDark) 0.16f else 0.09f)

    GlassDialog(
        onDismissRequest = onDismiss,
        title = strings.dialogGroupMembersTitle,
        subtitle = {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    text = group.title,
                    style = MaterialTheme.typography.bodyMedium,
                    color = palette.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                StatusBadgePill(
                    text = "Epoch ${group.currentEpoch}",
                    containerColor = palette.primaryContainer,
                    contentColor = palette.onPrimaryContainer,
                )
            }
        },
        showCloseButton = true,
    ) {
        val list = members
        if (list == null) {
            GlassDialogSection(contentPadding = PaddingValues(16.dp)) {
                LinearProgressIndicator(
                    modifier = Modifier.fillMaxWidth().clip(CircleShape),
                    color = palette.primary,
                    trackColor = palette.surfaceContainer,
                )
            }
        } else {
            GlassDialogSection(contentPadding = PaddingValues(0.dp)) {
                LazyColumn(Modifier.fillMaxWidth().heightIn(max = 260.dp)) {
                    itemsIndexed(list, key = { _, it -> it.toHexPrefix(it.size) }) { index, memberId ->
                        val isSelf = memberId.contentEquals(selfId)
                        val device = devices.firstOrNull { it.deviceId.contentEquals(memberId) }
                        val label = if (isSelf) {
                            selfName.ifBlank { strings.badgeSelf }
                        } else {
                            device?.nickname?.ifBlank { device.shortFingerprint } ?: formatMemberFingerprint(memberId)
                        }
                        val fingerprint = if (isSelf) {
                            selfFingerprint.takeIf { it.isNotBlank() && it != "----" } ?: formatMemberFingerprint(memberId)
                        } else {
                            device?.shortFingerprint ?: formatMemberFingerprint(memberId)
                        }
                        val icon = if (isSelf) {
                            BlinkIcons.Smartphone
                        } else {
                            device?.let { deviceOsIcon(it.osName) } ?: BlinkIcons.MonitorSmartphone
                        }
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            DeviceIconBadge(
                                icon = icon,
                                size = 36.dp,
                                iconSize = 18.dp,
                                containerColor = if (isSelf) palette.primaryContainer else palette.surfaceContainer,
                                contentColor = if (isSelf) palette.onPrimaryContainer else palette.onSurfaceVariant,
                            )
                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                Text(
                                    text = label,
                                    style = MaterialTheme.typography.titleSmall,
                                    color = palette.onSurface,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = fingerprint,
                                    fontSize = 11.5.sp,
                                    fontFamily = FontFamily.Monospace,
                                    color = palette.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            if (isSelf) {
                                StatusBadgePill(
                                    text = strings.badgeSelf,
                                    containerColor = palette.primaryContainer,
                                    contentColor = palette.onPrimaryContainer,
                                )
                            } else {
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(destructiveTint)
                                        .clickable(role = Role.Button) {
                                            members = list.filterNot { it.contentEquals(memberId) }
                                            onRemoveMember(memberId)
                                        }
                                        .padding(horizontal = 10.dp, vertical = 6.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        text = strings.actionRemoveMember,
                                        style = MaterialTheme.typography.labelMedium,
                                        color = palette.error,
                                        maxLines = 1,
                                    )
                                }
                            }
                        }
                        if (index < list.lastIndex) {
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
        Spacer(Modifier.height(14.dp))
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(
                onClick = {
                    onDismiss()
                    onInvite()
                },
                modifier = Modifier.fillMaxWidth().height(44.dp),
                shape = CircleShape,
                colors = ButtonDefaults.buttonColors(
                    containerColor = palette.primary,
                    contentColor = palette.onPrimary,
                ),
                elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
            ) {
                Icon(BlinkIcons.UserPlus, null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(8.dp))
                Text(
                    text = strings.inviteDevices,
                    style = MaterialTheme.typography.titleSmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Button(
                onClick = onRotateKey,
                modifier = Modifier.fillMaxWidth().height(44.dp),
                shape = CircleShape,
                colors = ButtonDefaults.buttonColors(
                    containerColor = palette.surfaceContainer,
                    contentColor = palette.onSurface,
                ),
                border = BorderStroke(0.75.dp, palette.subtleBorder()),
                elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
            ) {
                Icon(BlinkIcons.RefreshCw, null, tint = palette.primary, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(8.dp))
                Text(
                    text = strings.actionRotateKey,
                    style = MaterialTheme.typography.titleSmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Button(
                onClick = { confirmLeave = true },
                modifier = Modifier.fillMaxWidth().height(44.dp),
                shape = CircleShape,
                colors = ButtonDefaults.buttonColors(
                    containerColor = destructiveTint,
                    contentColor = palette.error,
                ),
                elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
            ) {
                Icon(BlinkIcons.ArrowLeft, null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(8.dp))
                Text(
                    text = strings.actionLeaveGroup,
                    style = MaterialTheme.typography.titleSmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}
