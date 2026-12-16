package dev.blinkim.android.ui.screens

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.blinkim.android.ConversationType
import dev.blinkim.android.groupInviteCandidates
import dev.blinkim.android.toHexPrefix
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

    AlertDialog(
        onDismissRequest = onCancel,
        containerColor = palette.surfaceHigh,
        title = { Text(strings.inviteDevices, style = MaterialTheme.typography.titleMedium) },
        text = {
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(group.title, color = palette.primary, maxLines = 1, overflow = TextOverflow.Ellipsis)
                when {
                    members == null -> LinearProgressIndicator(Modifier.fillMaxWidth())
                    candidates.isEmpty() -> Text(strings.noInviteDevices, color = palette.onSurfaceVariant)
                    else -> LazyColumn(Modifier.fillMaxWidth().heightIn(max = 340.dp)) {
                        items(candidates.keys.toList(), key = { it }) { id ->
                            val device = candidates.getValue(id)
                            val checked = id in selection
                            Row(
                                modifier = Modifier.fillMaxWidth()
                                    .toggleable(checked, role = Role.Checkbox) { pick ->
                                        selected = if (pick) selected + id else selected - id
                                    }
                                    .padding(vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Column(Modifier.weight(1f)) {
                                    Text(
                                        device.nickname.ifBlank { device.shortFingerprint },
                                        color = palette.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        listOf(device.osName, device.shortFingerprint.takeIf { device.nickname.isNotBlank() })
                                            .filterNotNull().filter { it.isNotBlank() }.joinToString(" · "),
                                        style = MaterialTheme.typography.bodySmall, color = palette.onSurfaceVariant,
                                    )
                                }
                                Checkbox(checked = checked, onCheckedChange = null)
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {
            Button(enabled = selection.isNotEmpty(), onClick = { onConfirm(selection) }) {
                Text(if (selection.isEmpty()) strings.confirmInvite else "${strings.confirmInvite} (${selection.size})")
            }
        },
        dismissButton = { TextButton(onClick = onCancel) { Text(strings.actionCancel) } },
    )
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
                        Icon(BlinkIcons.Trash2, null, tint = MaterialTheme.colorScheme.onError)
                        Text(strings.actionDelete, color = MaterialTheme.colorScheme.onError, style = MaterialTheme.typography.labelMedium)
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
    AlertDialog(
        onDismissRequest = onCancel,
        containerColor = palette.surfaceHigh,
        title = { Text(strings.actionDeleteConversation, color = palette.onSurface) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(
                    conversation.title, color = palette.onSurface, fontWeight = FontWeight.SemiBold,
                    maxLines = 2, overflow = TextOverflow.Ellipsis,
                )
                Text(strings.deleteConversationInfo, color = palette.onSurfaceVariant)
            }
        },
        confirmButton = {
            Button(
                onClick = onConfirm,
                colors = ButtonDefaults.buttonColors(containerColor = palette.error, contentColor = MaterialTheme.colorScheme.onError),
            ) { Text(strings.actionDelete) }
        },
        dismissButton = {
            TextButton(onClick = onCancel) { Text(strings.actionCancel, color = palette.onSurfaceVariant) }
        },
    )
}

@Composable
internal fun ConversationPickerDialog(
    title: String,
    conversations: List<FfiConversationSummary>,
    onDismiss: () -> Unit,
    onSelect: (ByteArray) -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = palette.surfaceHigh,
        title = { Text(title, style = MaterialTheme.typography.titleMedium, color = palette.onSurface) },
        text = {
            LazyColumn(
                modifier = Modifier.fillMaxWidth().heightIn(max = 360.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                items(conversations, key = { it.convId.toHexPrefix(it.convId.size) }) { conv ->
                    val icon = when (conv.convType) {
                        ConversationType.SELF_CLUSTER -> BlinkIcons.Bookmark
                        ConversationType.GROUP -> BlinkIcons.Users
                        else -> BlinkIcons.User
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(12.dp))
                            .clickable { onSelect(conv.convId) }
                            .padding(horizontal = 10.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Icon(icon, null, tint = palette.primary, modifier = Modifier.size(20.dp))
                        Text(
                            text = conv.title,
                            modifier = Modifier.weight(1f),
                            color = palette.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (conv.pinned) {
                            Icon(BlinkIcons.Pin, null, tint = palette.onSurfaceVariant, modifier = Modifier.size(14.dp))
                        }
                    }
                }
            }
        },
        confirmButton = {},
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(strings.actionCancel, color = palette.onSurfaceVariant) }
        },
    )
}

@Composable
internal fun GroupMembersDialog(
    group: FfiConversationSummary,
    devices: List<FfiDeviceInfo>,
    selfId: ByteArray,
    selfName: String,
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
        AlertDialog(
            onDismissRequest = { confirmLeave = false },
            containerColor = palette.surfaceHigh,
            title = { Text(strings.actionLeaveGroup, color = palette.onSurface) },
            text = { Text(strings.confirmLeaveGroupInfo, color = palette.onSurfaceVariant) },
            confirmButton = {
                Button(
                    onClick = {
                        confirmLeave = false
                        onDismiss()
                        onLeaveGroup()
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.error,
                        contentColor = MaterialTheme.colorScheme.onError,
                    ),
                ) { Text(strings.actionLeaveGroup) }
            },
            dismissButton = {
                TextButton(onClick = { confirmLeave = false }) {
                    Text(strings.actionCancel, color = palette.onSurfaceVariant)
                }
            },
        )
        return
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = palette.surfaceHigh,
        title = { Text(strings.dialogGroupMembersTitle, style = MaterialTheme.typography.titleMedium, color = palette.onSurface) },
        text = {
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    text = "${group.title} · Epoch ${group.currentEpoch}",
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.primary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                val list = members
                if (list == null) {
                    LinearProgressIndicator(Modifier.fillMaxWidth())
                } else {
                    LazyColumn(Modifier.fillMaxWidth().heightIn(max = 220.dp)) {
                        items(list, key = { it.toHexPrefix(it.size) }) { memberId ->
                            val isSelf = memberId.contentEquals(selfId)
                            val device = devices.firstOrNull { it.deviceId.contentEquals(memberId) }
                            val label = if (isSelf) {
                                selfName.ifBlank { strings.badgeSelf }
                            } else {
                                device?.nickname?.ifBlank { device.shortFingerprint } ?: memberId.toHexPrefix(6).uppercase()
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Icon(BlinkIcons.User, null, tint = palette.onSurfaceVariant, modifier = Modifier.size(18.dp))
                                Column(Modifier.weight(1f)) {
                                    Text(label, color = palette.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    Text(
                                        device?.shortFingerprint ?: memberId.toHexPrefix(6).uppercase(),
                                        style = MaterialTheme.typography.bodySmall,
                                        color = palette.onSurfaceVariant,
                                    )
                                }
                                if (isSelf) {
                                    Text(strings.badgeSelf, style = MaterialTheme.typography.labelSmall, color = palette.primary)
                                } else {
                                    TextButton(onClick = {
                                        members = list.filterNot { it.contentEquals(memberId) }
                                        onRemoveMember(memberId)
                                    }) {
                                        Text(strings.actionRemoveMember, color = palette.error)
                                    }
                                }
                            }
                        }
                    }
                }
                HorizontalDivider(color = palette.outlineVariant)
                OutlinedButton(
                    onClick = {
                        onDismiss()
                        onInvite()
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Icon(BlinkIcons.UserPlus, null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(strings.inviteDevices)
                }
                OutlinedButton(
                    onClick = onRotateKey,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Icon(BlinkIcons.RefreshCw, null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(strings.actionRotateKey)
                }
                OutlinedButton(
                    onClick = { confirmLeave = true },
                    modifier = Modifier.fillMaxWidth(),
                    colors = ButtonDefaults.outlinedButtonColors(contentColor = palette.error),
                ) {
                    Icon(BlinkIcons.ArrowLeft, null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(strings.actionLeaveGroup)
                }
            }
        },
        confirmButton = {},
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(strings.actionCancel, color = palette.onSurfaceVariant) }
        },
    )
}
