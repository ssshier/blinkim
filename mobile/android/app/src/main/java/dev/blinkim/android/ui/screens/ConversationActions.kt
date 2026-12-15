package dev.blinkim.android.ui.screens

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import kotlin.math.roundToInt
import uniffi.blink_ffi.FfiConversationSummary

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
    val width = 84.dp
    val distance = with(LocalDensity.current) { width.toPx() }
    val fling = with(LocalDensity.current) { 450.dp.toPx() }
    var drag by remember { mutableStateOf<Float?>(null) }
    val offset by animateFloatAsState(
        targetValue = drag ?: if (revealed) -distance else 0f,
        animationSpec = if (drag != null) snap() else tween(160),
        label = "conversation reveal",
    )
    val swipe = rememberDraggableState { delta ->
        drag = ((drag ?: offset) + delta).coerceIn(-distance, 0f)
    }

    Box(
        Modifier.fillMaxWidth()
            .then(if (offset < 0f) Modifier.clipToBounds() else Modifier)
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
                    drag = offset
                    onReveal(false)
                },
                onDragStopped = { velocity ->
                    val open = when {
                        velocity < -fling -> true
                        velocity > fling -> false
                        else -> (drag ?: offset) <= -distance / 2
                    }
                    drag = null
                    onReveal(open)
                },
            ),
    ) {
        Box(Modifier.offset { IntOffset(offset.roundToInt(), 0) }) {
            content()
        }
        if (offset < 0f) {
            Box(Modifier.matchParentSize(), contentAlignment = Alignment.CenterEnd) {
                Column(
                    modifier = Modifier
                        .offset { IntOffset((distance + offset).roundToInt(), 0) }
                        .width(width - 8.dp)
                        .fillMaxHeight()
                        .clip(RoundedCornerShape(16.dp))
                        .background(palette.error)
                        .clickable(enabled = revealed, onClick = onDelete),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
                ) {
                    Icon(Icons.Rounded.DeleteOutline, null, tint = MaterialTheme.colorScheme.onError)
                    Text(strings.actionDelete, color = MaterialTheme.colorScheme.onError, style = MaterialTheme.typography.labelMedium)
                }
            }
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
