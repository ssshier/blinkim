package dev.blinkim.android.ui.screens

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import kotlin.math.abs
import kotlin.math.max
import kotlinx.coroutines.launch

@Composable
internal fun SwipeableConversationRow(
    canMarkRead: Boolean,
    canDelete: Boolean,
    revealed: Boolean,
    onReveal: (Boolean) -> Unit,
    onMarkRead: () -> Unit,
    onDelete: () -> Unit,
    content: @Composable () -> Unit,
) {
    if (!canMarkRead && !canDelete) {
        Box(
            Modifier.draggable(
                state = rememberDraggableState {},
                orientation = Orientation.Horizontal,
                onDragStarted = { onReveal(false) },
            ),
        ) { content() }
        return
    }

    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val density = LocalDensity.current
    val haptic = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()

    val restWidthDp = 76.dp
    val restPx = with(density) { restWidthDp.toPx() }
    val flingVelocity = with(density) { 420.dp.toPx() }
    val settleSpec = remember {
        spring<Float>(
            dampingRatio = 0.84f,
            stiffness = 400f,
        )
    }

    var rowWidthPx by remember { mutableFloatStateOf(0f) }
    val fullEnterPx = max(restPx * 2.1f, rowWidthPx * 0.46f)
    val fullExitPx = max(restPx * 1.75f, rowWidthPx * 0.40f)
    val maxExtentPx = max(restPx * 2.7f, rowWidthPx * 0.78f)
    val lowerBound = if (canDelete) -maxExtentPx else 0f
    val upperBound = if (canMarkRead) maxExtentPx else 0f

    val offset = remember { Animatable(0f) }
    var isDragging by remember { mutableStateOf(false) }
    var dragAccum by remember { mutableFloatStateOf(0f) }
    var fullSwipeState by remember { mutableIntStateOf(0) } // 1 = mark read, -1 = delete, 0 = none

    LaunchedEffect(lowerBound, upperBound) {
        offset.updateBounds(lowerBound = lowerBound, upperBound = upperBound)
    }
    LaunchedEffect(revealed) {
        if (isDragging) return@LaunchedEffect
        if (!revealed && abs(offset.value) > 0.5f) {
            fullSwipeState = 0
            offset.animateTo(0f, animationSpec = settleSpec)
        }
    }
    LaunchedEffect(canMarkRead, canDelete) {
        if (!canMarkRead && offset.value > 0.5f) {
            fullSwipeState = 0
            onReveal(false)
            offset.animateTo(0f, animationSpec = settleSpec)
        } else if (!canDelete && offset.value < -0.5f) {
            fullSwipeState = 0
            onReveal(false)
            offset.animateTo(0f, animationSpec = settleSpec)
        }
    }

    val swipeState = rememberDraggableState { delta ->
        val rawNext = dragAccum + delta
        val dampedNext = when {
            rawNext > fullEnterPx && delta > 0f -> dragAccum + delta * 0.35f
            rawNext < -fullEnterPx && delta < 0f -> dragAccum + delta * 0.35f
            else -> rawNext
        }.coerceIn(lowerBound, upperBound)
        dragAccum = dampedNext

        val nextFull = when (fullSwipeState) {
            1 -> if (canMarkRead && dampedNext >= fullExitPx) 1 else 0
            -1 -> if (canDelete && dampedNext <= -fullExitPx) -1 else 0
            else -> when {
                canMarkRead && dampedNext >= fullEnterPx -> 1
                canDelete && dampedNext <= -fullEnterPx -> -1
                else -> 0
            }
        }
        if (nextFull != fullSwipeState) {
            fullSwipeState = nextFull
            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
        }
        scope.launch { offset.snapTo(dampedNext) }
    }

    val currentOffset = offset.value
    val absOffset = abs(currentOffset)
    val cardProgress = (absOffset / (restPx * 0.45f)).coerceIn(0f, 1f)
    val fullSwipePop by animateFloatAsState(
        targetValue = if (fullSwipeState != 0) 1f else 0f,
        animationSpec = spring(dampingRatio = 0.72f, stiffness = 520f),
        label = "full_swipe_pop",
    )

    val accessibilityActions = remember(canMarkRead, canDelete, strings) {
        buildList {
            if (canMarkRead) {
                add(CustomAccessibilityAction(strings.keepAlive.actionMarkRead) {
                    onMarkRead()
                    true
                })
            }
            if (canDelete) {
                add(CustomAccessibilityAction(strings.actionDeleteConversation) {
                    onDelete()
                    true
                })
            }
        }
    }

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .onSizeChanged { rowWidthPx = it.width.toFloat() }
            .semantics { customActions = accessibilityActions }
            .draggable(
                state = swipeState,
                orientation = Orientation.Horizontal,
                onDragStarted = {
                    isDragging = true
                    dragAccum = offset.value
                    scope.launch { offset.stop() }
                    if (!revealed) onReveal(false)
                },
                onDragStopped = { velocity ->
                    val committedFull = fullSwipeState
                    isDragging = false
                    fullSwipeState = 0

                    if (committedFull == 1 && canMarkRead) {
                        onReveal(false)
                        onMarkRead()
                        scope.launch {
                            offset.animateTo(0f, initialVelocity = velocity, animationSpec = settleSpec)
                        }
                        return@draggable
                    }
                    if (committedFull == -1 && canDelete) {
                        onReveal(false)
                        scope.launch {
                            offset.animateTo(0f, initialVelocity = velocity, animationSpec = settleSpec)
                        }
                        onDelete()
                        return@draggable
                    }

                    val target = when {
                        canMarkRead && dragAccum > 0f && (velocity > flingVelocity || dragAccum >= restPx * 0.45f) -> restPx
                        canDelete && dragAccum < 0f && (velocity < -flingVelocity || dragAccum <= -restPx * 0.45f) -> -restPx
                        else -> 0f
                    }
                    onReveal(target != 0f)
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
        if (currentOffset > 0.5f && canMarkRead) {
            SwipeCircleActionBackdrop(
                isLeading = true,
                revealPx = currentOffset,
                restPx = restPx,
                fullSwipePop = fullSwipePop,
                containerColor = palette.primary,
                contentColor = palette.onPrimary,
                icon = BlinkIcons.CheckCheck,
                actionDescription = strings.keepAlive.actionMarkRead,
                clickableEnabled = revealed && !isDragging,
                onClick = {
                    onReveal(false)
                    onMarkRead()
                },
                modifier = Modifier.matchParentSize(),
            )
        } else if (currentOffset < -0.5f && canDelete) {
            SwipeCircleActionBackdrop(
                isLeading = false,
                revealPx = -currentOffset,
                restPx = restPx,
                fullSwipePop = fullSwipePop,
                containerColor = palette.error,
                contentColor = palette.onError,
                icon = BlinkIcons.Trash2,
                actionDescription = strings.actionDelete,
                clickableEnabled = revealed && !isDragging,
                onClick = {
                    onReveal(false)
                    onDelete()
                },
                modifier = Modifier.matchParentSize(),
            )
        }

        // Foreground row morphs smoothly into a floating rounded Mist Glass card while swiping.
        val cornerRadius = (22f * cardProgress).dp
        val cardShape = RoundedCornerShape(cornerRadius)
        val cardSurface = if (palette.isDark) palette.surfaceContainer else palette.surfaceHigh
        val elevation = if (palette.isDark) 0.dp else (4f * cardProgress).dp
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .graphicsLayer { translationX = currentOffset }
                .then(
                    if (cardProgress > 0.01f) {
                        Modifier
                            .shadow(
                                elevation = elevation,
                                shape = cardShape,
                                ambientColor = palette.glassShadow,
                                spotColor = palette.glassShadow,
                            )
                            .clip(cardShape)
                            .background(cardSurface.copy(alpha = cardProgress * 0.96f))
                            .border(
                                width = 0.5.dp,
                                color = palette.outlineVariant.copy(
                                    alpha = palette.outlineVariant.alpha * cardProgress,
                                ),
                                shape = cardShape,
                            )
                    } else {
                        Modifier
                    },
                ),
        ) {
            content()
        }
    }
}

@Composable
private fun SwipeCircleActionBackdrop(
    isLeading: Boolean,
    revealPx: Float,
    restPx: Float,
    fullSwipePop: Float,
    containerColor: Color,
    contentColor: Color,
    icon: ImageVector,
    actionDescription: String,
    clickableEnabled: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val density = LocalDensity.current
    val progress = (revealPx / restPx).coerceIn(0f, 1f)
    val revealWidthDp = with(density) { revealPx.coerceAtLeast(0f).toDp() }
    val circleDiameter = 48.dp
    // Smoothly stretch from 48dp circle into a horizontal capsule during full-swipe.
    val stretchedWidth = (revealWidthDp - 24.dp).coerceAtLeast(circleDiameter)
    val buttonWidth = circleDiameter + (stretchedWidth - circleDiameter) * fullSwipePop
    val buttonScale = 0.56f + 0.44f * progress
    val buttonAlpha = ((progress - 0.12f) / 0.88f).coerceIn(0f, 1f)
    val iconScale = 1f + 0.14f * fullSwipePop

    Box(
        modifier = modifier,
        contentAlignment = if (isLeading) Alignment.CenterStart else Alignment.CenterEnd,
    ) {
        Box(
            modifier = Modifier
                .width(revealWidthDp)
                .fillMaxHeight()
                .clipToBounds()
                .padding(horizontal = 12.dp),
            contentAlignment = if (fullSwipePop > 0.25f) {
                if (isLeading) Alignment.CenterEnd else Alignment.CenterStart
            } else {
                Alignment.Center
            },
        ) {
            Box(
                modifier = Modifier
                    .width(buttonWidth)
                    .height(circleDiameter)
                    .graphicsLayer {
                        alpha = buttonAlpha
                        scaleX = buttonScale
                        scaleY = buttonScale
                    }
                    .clip(RoundedCornerShape(50))
                    .background(containerColor)
                    .semantics { contentDescription = actionDescription }
                    .clickable(enabled = clickableEnabled, onClick = onClick),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = contentColor,
                    modifier = Modifier
                        .size(22.dp)
                        .graphicsLayer {
                            scaleX = iconScale
                            scaleY = iconScale
                        },
                )
            }
        }
    }
}
