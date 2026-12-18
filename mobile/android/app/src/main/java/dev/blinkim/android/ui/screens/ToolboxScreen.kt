package dev.blinkim.android.ui.screens

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.Crossfade
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.ClipboardFilter
import dev.blinkim.android.ToolboxTool
import dev.blinkim.android.ui.components.GlassCircleIconButton
import dev.blinkim.android.ui.components.subtleBorder
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette

/**
 * Extensible registry descriptor for tools hosted inside [ToolboxScreen].
 */
data class ToolboxToolSpec(
    val id: ToolboxTool,
    val label: String,
    val icon: ImageVector,
    val actionIcon: ImageVector,
    val actionContentDescription: String,
)

@Composable
fun ToolboxScreen(
    state: BlinkUiState,
    isTotpVisible: Boolean,
    onSelectTool: (ToolboxTool) -> Unit,
    onOpenScanner: () -> Unit,
    onRequestManualAdd: () -> Unit,
    showManualAddDialog: Boolean,
    onDismissManualAdd: () -> Unit,
    onTotpSearchChange: (String) -> Unit,
    onToggleTotpMask: () -> Unit,
    onRefreshTotpCodes: () -> Unit,
    onCopyTotpCode: (ByteArray, String) -> Unit,
    onTogglePinTotp: (ByteArray, Boolean) -> Unit,
    onAddTotpManual: (String, String, String, UByte, UByte, UInt, String) -> Unit,
    onConfirmTotpPreview: (String, String, String, Boolean) -> Unit,
    onRefreshTotpPreview: () -> Unit,
    onDismissTotpPreview: () -> Unit,
    onUpdateTotpEntry: (ByteArray, String, String, String, Boolean) -> Unit,
    onDeleteTotpEntry: (ByteArray) -> Unit,
    onSyncTotpNow: () -> Unit,
    onClipSearchChange: (String) -> Unit,
    onClipFilterChange: (ClipboardFilter) -> Unit,
    onToggleAutoClipSync: (Boolean) -> Unit,
    onPushClipboard: () -> Unit,
    onCopyClipText: (String) -> Unit,
    onForwardClipToChat: (String) -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

    val tools = remember(strings) {
        listOf(
            ToolboxToolSpec(
                id = ToolboxTool.TOTP,
                label = strings.toolboxToolTotp,
                icon = BlinkIcons.KeyRound,
                actionIcon = BlinkIcons.ScanQrCode,
                actionContentDescription = strings.totpScanAdd,
            ),
            ToolboxToolSpec(
                id = ToolboxTool.CLIPBOARD,
                label = strings.toolboxToolClipboard,
                icon = BlinkIcons.Clipboard,
                actionIcon = BlinkIcons.ClipboardPaste,
                actionContentDescription = strings.actionPushClip,
            ),
        )
    }
    val activeSpec = tools.firstOrNull { it.id == state.activeToolboxTool } ?: tools.first()
    val saveableStateHolder = rememberSaveableStateHolder()

    Column(modifier = Modifier.fillMaxSize()) {
        // Unified header: compact icon-only sliding pill switcher + context-aware action button
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(palette.glassBarBrush())
                .statusBarsPadding(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                ToolboxIconSwitcher(
                    tools = tools,
                    selectedTool = state.activeToolboxTool,
                    onSelectTool = onSelectTool,
                )

                Crossfade(
                    targetState = activeSpec,
                    animationSpec = tween(durationMillis = 120),
                    label = "toolbox_action_btn",
                ) { spec ->
                    GlassCircleIconButton(
                        onClick = {
                            when (spec.id) {
                                ToolboxTool.TOTP -> onOpenScanner()
                                ToolboxTool.CLIPBOARD -> onPushClipboard()
                            }
                        },
                        icon = spec.actionIcon,
                        contentDescription = spec.actionContentDescription,
                        size = 36.dp,
                        iconSize = 19.dp,
                        containerColor = palette.primaryContainer.copy(alpha = 0.85f),
                        contentColor = palette.primary,
                    )
                }
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(0.5.dp)
                    .background(palette.outlineVariant),
            )
        }

        AnimatedContent(
            targetState = state.activeToolboxTool,
            transitionSpec = {
                fadeIn(animationSpec = tween(durationMillis = 130, delayMillis = 45)) togetherWith
                    fadeOut(animationSpec = tween(durationMillis = 70))
            },
            modifier = Modifier.fillMaxSize(),
            label = "toolbox_content",
        ) { tool ->
            saveableStateHolder.SaveableStateProvider(tool.name) {
                when (tool) {
                    ToolboxTool.TOTP -> TotpScreen(
                        state = state,
                        isVisible = isTotpVisible && state.activeToolboxTool == ToolboxTool.TOTP,
                        showManualAddDialog = showManualAddDialog,
                        onOpenScanner = onOpenScanner,
                        onRequestManualAdd = onRequestManualAdd,
                        onDismissManualAdd = onDismissManualAdd,
                        onSearchQueryChange = onTotpSearchChange,
                        onToggleMask = onToggleTotpMask,
                        onRefreshCodes = onRefreshTotpCodes,
                        onCopyCode = onCopyTotpCode,
                        onTogglePin = onTogglePinTotp,
                        onAddManual = onAddTotpManual,
                        onConfirmPreview = onConfirmTotpPreview,
                        onRefreshPreview = onRefreshTotpPreview,
                        onDismissPreview = onDismissTotpPreview,
                        onUpdateEntry = onUpdateTotpEntry,
                        onDeleteEntry = onDeleteTotpEntry,
                        onSyncNow = onSyncTotpNow,
                    )
                    ToolboxTool.CLIPBOARD -> ClipboardScreen(
                        state = state,
                        onSearchQueryChange = onClipSearchChange,
                        onFilterChange = onClipFilterChange,
                        onToggleAutoSync = onToggleAutoClipSync,
                        onPushClipboard = onPushClipboard,
                        onCopyText = onCopyClipText,
                        onForwardToChat = onForwardClipToChat,
                        embedded = true,
                    )
                }
            }
        }
    }
}

@Composable
private fun ToolboxIconSwitcher(
    tools: List<ToolboxToolSpec>,
    selectedTool: ToolboxTool,
    onSelectTool: (ToolboxTool) -> Unit,
) {
    if (tools.isEmpty()) return
    val palette = LocalBlinkPalette.current
    val pillColor = remember(palette) { palette.primaryContainer.copy(alpha = 0.96f) }
    val slotWidth = 42.dp
    val innerHeight = 30.dp
    val selectedIndex = tools.indexOfFirst { it.id == selectedTool }.coerceAtLeast(0)
    val animatedIndex by animateFloatAsState(
        targetValue = selectedIndex.toFloat(),
        animationSpec = spring(
            dampingRatio = Spring.DampingRatioNoBouncy,
            stiffness = Spring.StiffnessMediumLow,
        ),
        label = "toolbox_pill_index",
    )

    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(palette.floatingNavBarBrush())
            .border(1.dp, palette.subtleBorder(), CircleShape)
            .padding(3.dp)
            .width(slotWidth * tools.size)
            .height(innerHeight),
    ) {
        Box(
            modifier = Modifier
                .width(slotWidth)
                .fillMaxHeight()
                .graphicsLayer {
                    translationX = animatedIndex * size.width
                }
                .background(pillColor, CircleShape),
        )
        Row(
            modifier = Modifier.fillMaxSize(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            tools.forEach { spec ->
                key(spec.id) {
                    val selected = spec.id == selectedTool
                    val interactionSource = remember { MutableInteractionSource() }
                    val tint by animateColorAsState(
                        targetValue = if (selected) palette.primary else palette.onSurfaceVariant,
                        animationSpec = tween(durationMillis = 160),
                        label = "toolbox_icon_tint",
                    )
                    Box(
                        modifier = Modifier
                            .width(slotWidth)
                            .fillMaxHeight()
                            .clip(CircleShape)
                            .clickable(
                                interactionSource = interactionSource,
                                indication = null,
                                role = Role.Tab,
                                onClick = { if (!selected) onSelectTool(spec.id) },
                            ),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = spec.icon,
                            contentDescription = spec.label,
                            tint = tint,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }
        }
    }
}
