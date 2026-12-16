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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.DeleteOutline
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
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import kotlin.math.abs
import kotlinx.coroutines.launch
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
                        Icon(Icons.Rounded.DeleteOutline, null, tint = MaterialTheme.colorScheme.onError)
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
