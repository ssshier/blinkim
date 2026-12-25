package dev.blinkim.android.ui.screens

import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.ClipboardFilter
import dev.blinkim.android.ToolboxTool
import dev.blinkim.android.ui.components.CountBadge
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.GlassCircleIconButton
import dev.blinkim.android.ui.components.GlassHeader
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.BlinkStrings
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.DshPalette
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import uniffi.blink_ffi.FfiQuickDropReceivePolicy
import uniffi.blink_ffi.FfiTotpAlgorithm
import uniffi.blink_ffi.FfiTrustLevel

private val TRUST_SELF_CLUSTER = FfiTrustLevel.SELF_CLUSTER

enum class ToolboxCategory {
    SECURITY_SYNC,
    ;

    fun label(strings: BlinkStrings): String = when (this) {
        SECURITY_SYNC -> strings.toolboxCategorySecuritySync
    }
}

/**
 * Declarative descriptor for tools hosted in [ToolboxScreen] and opened in [ToolboxDetailScreen].
 * Adding a new tool only requires registering a descriptor here and mounting its detail composable.
 */
data class ToolboxToolDescriptor(
    val id: ToolboxTool,
    val category: ToolboxCategory,
    val icon: ImageVector,
    val accentColor: (DshPalette) -> Color,
    val requiresSecureFlag: Boolean = false,
    val title: (BlinkStrings) -> String,
    val description: (BlinkStrings) -> String,
    val badgeCount: (BlinkUiState) -> Int = { 0 },
    val badgeText: (BlinkUiState, BlinkStrings) -> String? = { _, _ -> null },
    val isBadgeActive: (BlinkUiState) -> Boolean = { false },
    val summaryText: (BlinkUiState, BlinkStrings) -> String,
)

object ToolboxRegistry {
    val tools: List<ToolboxToolDescriptor> = listOf(
        ToolboxToolDescriptor(
            id = ToolboxTool.QUICK_DROP,
            category = ToolboxCategory.SECURITY_SYNC,
            icon = BlinkIcons.Zap,
            accentColor = { it.primary },
            requiresSecureFlag = false,
            title = { it.toolboxToolQuickDrop },
            description = { it.toolboxQuickDropDesc },
            badgeCount = { state -> state.onlinePeerCount },
            isBadgeActive = { state -> state.onlinePeerCount > 0 },
            summaryText = { state, strings -> strings.toolboxQuickDropSummary(state.onlinePeerCount) },
        ),
        ToolboxToolDescriptor(
            id = ToolboxTool.TOTP,
            category = ToolboxCategory.SECURITY_SYNC,
            icon = BlinkIcons.KeyRound,
            accentColor = { it.primary },
            requiresSecureFlag = true,
            title = { it.toolboxToolTotp },
            description = { it.toolboxTotpDesc },
            badgeCount = { state -> state.totpCodes.size },
            isBadgeActive = { state -> state.totpCodes.isNotEmpty() },
            summaryText = { state, strings -> strings.toolboxTotpSummary(state.totpCodes.size) },
        ),
        ToolboxToolDescriptor(
            id = ToolboxTool.CLIPBOARD,
            category = ToolboxCategory.SECURITY_SYNC,
            icon = BlinkIcons.Clipboard,
            accentColor = { it.primary },
            requiresSecureFlag = false,
            title = { it.toolboxToolClipboard },
            description = { it.toolboxClipboardDesc },
            badgeCount = { state -> if (state.autoClipboardSync) 0 else state.clipboardItems.size },
            badgeText = { state, strings -> if (state.autoClipboardSync) strings.toolboxAutoOn else null },
            isBadgeActive = { state -> state.autoClipboardSync },
            summaryText = { state, strings ->
                strings.toolboxClipboardSummary(state.clipboardItems.size, state.autoClipboardSync)
            },
        ),
    )

    fun find(tool: ToolboxTool): ToolboxToolDescriptor? = tools.firstOrNull { it.id == tool }
}

/**
 * Top-level Toolbox Hub displaying extensible feature cards. Tapping a card opens
 * [ToolboxDetailScreen] as a full-screen overlay above the floating nav bar.
 */
@Composable
fun ToolboxScreen(
    state: BlinkUiState,
    onOpenTool: (ToolboxTool) -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val selfPeerCount = remember(state.devices, state.selfDeviceId) {
        state.devices.count {
            it.trustLevel == TRUST_SELF_CLUSTER && !it.deviceId.contentEquals(state.selfDeviceId)
        }
    }
    val groupedTools = remember { ToolboxRegistry.tools.groupBy { it.category } }

    Column(modifier = Modifier.fillMaxSize()) {
        GlassHeader(
            title = strings.toolboxTitle,
            badgeText = strings.totpSyncBadge(selfPeerCount),
        )

        LazyVerticalGrid(
            columns = GridCells.Adaptive(minSize = 152.dp),
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 14.dp, bottom = 104.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            groupedTools.forEach { (category, tools) ->
                item(
                    key = "category_${category.name}",
                    span = { GridItemSpan(maxLineSpan) },
                ) {
                    Text(
                        text = category.label(strings),
                        style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                        color = palette.onSurfaceVariant,
                        modifier = Modifier.padding(start = 4.dp, top = 2.dp, bottom = 2.dp),
                    )
                }

                items(
                    items = tools,
                    key = { it.id.name },
                ) { descriptor ->
                    ToolboxFeatureCard(
                        descriptor = descriptor,
                        state = state,
                        onClick = { onOpenTool(descriptor.id) },
                    )
                }
            }
        }
    }
}

@Composable
private fun ToolboxFeatureCard(
    descriptor: ToolboxToolDescriptor,
    state: BlinkUiState,
    onClick: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val accent = descriptor.accentColor(palette)
    val badgeCount = descriptor.badgeCount(state)
    val badgeText = descriptor.badgeText(state, strings)
    val badgeActive = descriptor.isBadgeActive(state)
    val badgeContainer = if (badgeActive) {
        palette.success.copy(alpha = 0.14f)
    } else {
        palette.controlTrack
    }
    val badgeContent = if (badgeActive) palette.success else palette.onSurfaceVariant

    GlassCard(
        modifier = Modifier.fillMaxWidth(),
        cornerRadius = 18.dp,
        onClick = onClick,
        contentPadding = 16.dp,
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Box(
                modifier = Modifier
                    .size(42.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(accent.copy(alpha = 0.14f)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = descriptor.icon,
                    contentDescription = null,
                    tint = accent,
                    modifier = Modifier.size(21.dp),
                )
            }

            if (badgeCount > 0) {
                CountBadge(
                    count = badgeCount,
                    containerColor = badgeContainer,
                    contentColor = badgeContent,
                    size = 22.dp,
                    fontSize = 11.sp,
                )
            } else if (!badgeText.isNullOrBlank()) {
                StatusBadgePill(
                    text = badgeText,
                    containerColor = badgeContainer,
                    contentColor = badgeContent,
                )
            }
        }

        Spacer(modifier = Modifier.height(14.dp))

        Text(
            text = descriptor.title(strings),
            style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
            color = palette.onSurface,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )

        Spacer(modifier = Modifier.height(4.dp))

        Text(
            text = descriptor.description(strings),
            style = MaterialTheme.typography.bodySmall,
            color = palette.onSurfaceVariant,
            minLines = 2,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )

        Spacer(modifier = Modifier.height(12.dp))

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(
                text = descriptor.summaryText(state, strings),
                style = MaterialTheme.typography.labelSmall,
                color = palette.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Icon(
                imageVector = BlinkIcons.ArrowLeft,
                contentDescription = null,
                tint = palette.onSurfaceVariant.copy(alpha = 0.7f),
                modifier = Modifier
                    .size(14.dp)
                    .graphicsLayer { rotationZ = 180f },
            )
        }
    }
}

/**
 * Shared frosted-glass top bar for full-screen tool detail views.
 */
@Composable
fun ToolboxDetailHeader(
    title: String,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    badgeText: String? = null,
    actionsSpacing: Dp = 8.dp,
    actions: @Composable RowScope.() -> Unit = {},
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

    Column(
        modifier = modifier
            .fillMaxWidth()
            .statusBarsPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            GlassCircleIconButton(
                onClick = onBack,
                icon = BlinkIcons.ArrowLeft,
                contentDescription = strings.actionBack,
                size = 36.dp,
                iconSize = 18.dp,
                containerColor = palette.controlTrack,
                borderColor = Color.Transparent,
            )

            Row(
                modifier = Modifier.weight(1f),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = title,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                    letterSpacing = (-0.2).sp,
                    color = palette.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (!badgeText.isNullOrBlank()) {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(palette.controlTrack)
                            .padding(horizontal = 9.dp, vertical = 3.dp),
                    ) {
                        Text(
                            text = badgeText,
                            fontSize = 10.5.sp,
                            fontWeight = FontWeight.Medium,
                            style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"),
                            color = palette.onSurfaceVariant,
                            maxLines = 1,
                        )
                    }
                }
            }

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(actionsSpacing),
                content = actions,
            )
        }
    }
}

/**
 * Full-screen detail router for tools opened from [ToolboxScreen].
 */
@Composable
fun ToolboxDetailScreen(
    tool: ToolboxTool,
    state: BlinkUiState,
    isTotpVisible: Boolean,
    isTotpSecure: Boolean = true,
    onBack: () -> Unit,
    onOpenScanner: () -> Unit,
    onRequestManualAdd: () -> Unit,
    showManualAddDialog: Boolean,
    onDismissManualAdd: () -> Unit,
    onTotpSearchChange: (String) -> Unit,
    onToggleTotpMask: () -> Unit,
    onRefreshTotpCodes: () -> Unit,
    onCopyTotpCode: (ByteArray, String) -> Unit,
    onTogglePinTotp: (ByteArray, Boolean) -> Unit,
    onAddTotpManual: (String, String, String, FfiTotpAlgorithm, UByte, UInt, String) -> Unit,
    onConfirmTotpPreview: (String, String, String, Boolean) -> Unit,
    onRefreshTotpPreview: () -> Unit,
    onDismissTotpPreview: () -> Unit,
    onUpdateTotpEntry: (ByteArray, String, String, String, Boolean) -> Unit,
    onDeleteTotpEntry: (ByteArray) -> Unit,
    onSyncTotpNow: () -> Unit,
    onImportTotpBatchText: (String) -> Unit,
    onExportTotpUrisToClipboard: () -> Unit,
    onClipSearchChange: (String) -> Unit,
    onClipFilterChange: (ClipboardFilter) -> Unit,
    onToggleAutoClipSync: (Boolean) -> Unit,
    onPushClipboard: () -> Unit,
    onCopyClipItem: (ByteArray?, String) -> Unit,
    onForwardClipToChat: (String) -> Unit,
    onQdSelectTarget: (ByteArray) -> Unit,
    onQdSetPolicy: (FfiQuickDropReceivePolicy) -> Unit,
    onQdSendFiles: (ByteArray, List<Uri>) -> Unit,
    onQdSendFolder: (ByteArray, Uri) -> Unit,
    onQdRespondOffer: (ByteArray, Boolean) -> Unit,
    onQdCancelSession: (ByteArray) -> Unit,
    onQdClearHistory: () -> Unit,
) {
    when (tool) {
        ToolboxTool.QUICK_DROP -> QuickDropScreen(
            state = state,
            onBack = onBack,
            onSelectTarget = onQdSelectTarget,
            onSetPolicy = onQdSetPolicy,
            onSendFiles = onQdSendFiles,
            onSendFolder = onQdSendFolder,
            onRespondOffer = onQdRespondOffer,
            onCancelSession = onQdCancelSession,
            onClearHistory = onQdClearHistory,
        )
        ToolboxTool.TOTP -> TotpScreen(
            state = state,
            isVisible = isTotpVisible,
            isSecure = isTotpSecure,
            showManualAddDialog = showManualAddDialog,
            onBack = onBack,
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
            onImportBatchText = onImportTotpBatchText,
            onExportUrisToClipboard = onExportTotpUrisToClipboard,
        )
        ToolboxTool.CLIPBOARD -> ClipboardScreen(
            state = state,
            onBack = onBack,
            onSearchQueryChange = onClipSearchChange,
            onFilterChange = onClipFilterChange,
            onToggleAutoSync = onToggleAutoClipSync,
            onPushClipboard = onPushClipboard,
            onCopyItem = onCopyClipItem,
            onForwardToChat = onForwardClipToChat,
        )
    }
}
