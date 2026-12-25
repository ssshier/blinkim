package dev.blinkim.android.ui.screens

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.ConversationType
import dev.blinkim.android.ChatFilter
import dev.blinkim.android.formatHlcTime
import dev.blinkim.android.toHexPrefix
import dev.blinkim.android.ui.components.CountBadge
import dev.blinkim.android.ui.components.DeviceIconBadge
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.GlassDialog
import dev.blinkim.android.ui.components.GlassDialogSection
import dev.blinkim.android.ui.components.GlassFilterChip
import dev.blinkim.android.ui.components.GlassHeader
import dev.blinkim.android.ui.components.GlassSearchBar
import dev.blinkim.android.ui.components.GlassTextField
import dev.blinkim.android.ui.components.PresenceDot
import dev.blinkim.android.ui.components.SelectionCheckIndicator
import dev.blinkim.android.ui.components.deviceOsIcon
import dev.blinkim.android.ui.components.subtleBorder
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import uniffi.blink_ffi.FfiConversationSummary

internal val AvatarSize = 44.dp
internal val AvatarGap = 12.dp

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun ConversationRow(
    conv: FfiConversationSummary,
    hasOnlinePeer: Boolean,
    draft: String? = null,
    onClick: () -> Unit,
    onLongClick: (() -> Unit)? = null,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val isSelfCluster = conv.convType == ConversationType.SELF_CLUSTER
    val isGroup = conv.convType == ConversationType.GROUP
    val displayTitle = if (isSelfCluster && (conv.title.isBlank() || conv.title == "我的设备")) {
        strings.filterSelfDevices
    } else {
        conv.title
    }
    val timeLabel = formatHlcTime(conv.lastMsgHlc)

    Row(
        modifier = Modifier.fillMaxWidth()
            .combinedClickable(onClick = onClick, onLongClick = onLongClick)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(AvatarGap),
    ) {
        Box(modifier = Modifier.size(AvatarSize)) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .clip(CircleShape)
                    .background(
                        when {
                            isSelfCluster -> palette.tintSoft
                            isGroup -> palette.controlTrack
                            else -> palette.tintSoft
                        }
                    ),
                contentAlignment = Alignment.Center,
            ) {
                when {
                    isSelfCluster -> Icon(
                        imageVector = BlinkIcons.Bookmark,
                        contentDescription = null,
                        tint = palette.primary,
                        modifier = Modifier.size(20.dp),
                    )
                    isGroup -> Icon(
                        imageVector = BlinkIcons.Users,
                        contentDescription = null,
                        tint = palette.onSurfaceVariant,
                        modifier = Modifier.size(21.dp),
                    )
                    else -> Text(
                        text = conv.title.take(1).uppercase().ifBlank { "B" },
                        color = palette.primary,
                        fontWeight = FontWeight.SemiBold,
                        fontSize = 16.sp,
                    )
                }
            }
            if (hasOnlinePeer || isSelfCluster) {
                PresenceDot(9.dp)
            }
        }

        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Text(
                        text = displayTitle,
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    if (isSelfCluster || isGroup) {
                        Icon(
                            imageVector = BlinkIcons.ShieldCheck,
                            contentDescription = null,
                            tint = palette.success,
                            modifier = Modifier.size(14.dp),
                        )
                    }
                }
                if (timeLabel.isNotEmpty()) {
                    Spacer(Modifier.width(8.dp))
                    Text(
                        text = timeLabel,
                        fontSize = 11.sp,
                        fontFamily = FontFamily.Monospace,
                        color = palette.onSurfaceVariant,
                    )
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                val draftSnippet = draft?.takeIf { it.isNotBlank() }?.replace('\n', ' ')?.trim()
                if (draftSnippet != null) {
                    Text(
                        text = buildAnnotatedString {
                            withStyle(SpanStyle(color = palette.error, fontWeight = FontWeight.Medium)) {
                                append(strings.draftPrefix)
                            }
                            append(draftSnippet)
                        },
                        style = MaterialTheme.typography.bodyMedium,
                        color = palette.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                } else {
                    Text(
                        text = conv.lastPreview?.takeIf { it.isNotBlank() } ?: strings.e2eeSession,
                        style = MaterialTheme.typography.bodyMedium,
                        color = palette.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                }
                Spacer(Modifier.width(8.dp))
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    if (conv.pinned) {
                        Icon(
                            imageVector = BlinkIcons.Pin,
                            contentDescription = null,
                            tint = palette.onSurfaceVariant.copy(alpha = 0.7f),
                            modifier = Modifier.size(14.dp),
                        )
                    }
                    if (conv.unreadCount > 0u) {
                        CountBadge(
                            count = conv.unreadCount.toInt(),
                            containerColor = palette.primary,
                            contentColor = palette.onPrimary,
                            size = 20.dp,
                            fontSize = 11.sp,
                        )
                    }
                }
            }
        }
    }
}

@Composable
internal fun NewChatOrConnectDialog(
    state: BlinkUiState,
    onDismiss: () -> Unit,
    onCreateGroup: (String, List<ByteArray>) -> Unit,
    onConnectManual: (String) -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    var groupTitle by remember { mutableStateOf("") }
    var manualAddr by remember { mutableStateOf("") }
    val selectedPeers = remember { mutableStateListOf<ByteArray>() }

    val fieldBg = if (palette.isDark) palette.surface else palette.surfaceHigh
    val disabledBg = palette.surfaceHighest.copy(alpha = 0.65f)
    val disabledFg = palette.onSurfaceVariant.copy(alpha = 0.55f)
    val visibleDevices = state.devices

    GlassDialog(
        onDismissRequest = onDismiss,
        title = strings.dialogNewTitle,
        showCloseButton = true,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f, fill = false)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Column(
                modifier = Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = strings.dialogGroupLabel,
                    style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                    color = palette.primary,
                )
                GlassTextField(
                    value = groupTitle,
                    onValueChange = { groupTitle = it },
                    placeholder = strings.dialogGroupPlaceholder,
                    leadingIcon = BlinkIcons.Users,
                    containerColor = fieldBg,
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                )
                if (visibleDevices.isNotEmpty()) {
                    val listShape = RoundedCornerShape(12.dp)
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 260.dp)
                            .clip(listShape)
                            .background(fieldBg)
                            .border(0.5.dp, palette.subtleBorder(), listShape)
                            .verticalScroll(rememberScrollState()),
                    ) {
                        visibleDevices.forEachIndexed { index, dev ->
                            val checked = selectedPeers.any { it.contentEquals(dev.deviceId) }
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .background(
                                        if (checked) palette.tintSoft
                                        else Color.Transparent,
                                    )
                                    .toggleable(checked, role = Role.Checkbox) { isChecked ->
                                        if (isChecked) {
                                            if (selectedPeers.none { it.contentEquals(dev.deviceId) }) {
                                                selectedPeers.add(dev.deviceId)
                                            }
                                        } else {
                                            selectedPeers.removeAll { it.contentEquals(dev.deviceId) }
                                        }
                                    }
                                    .padding(horizontal = 10.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                DeviceIconBadge(
                                    icon = deviceOsIcon(dev.osName),
                                    size = 32.dp,
                                    iconSize = 16.dp,
                                    containerColor = if (checked) palette.tintSoft else palette.controlTrack,
                                    contentColor = if (checked) palette.primary else palette.onSurfaceVariant,
                                )
                                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
                                    Text(
                                        text = dev.nickname.ifBlank { dev.shortFingerprint },
                                        style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                                        color = palette.onSurface,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = dev.shortFingerprint,
                                        fontSize = 11.sp,
                                        fontFamily = FontFamily.Monospace,
                                        color = palette.onSurfaceVariant,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                SelectionCheckIndicator(checked = checked)
                            }
                            if (index < visibleDevices.lastIndex) {
                                HorizontalDivider(
                                    modifier = Modifier.padding(start = 52.dp, end = 10.dp),
                                    thickness = 0.5.dp,
                                    color = palette.outlineVariant,
                                )
                            }
                        }
                    }
                }
                Button(
                    onClick = { onCreateGroup(groupTitle, selectedPeers.toList()) },
                    enabled = groupTitle.isNotBlank(),
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.primary,
                        contentColor = palette.onPrimary,
                        disabledContainerColor = disabledBg,
                        disabledContentColor = disabledFg,
                    ),
                    elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                    modifier = Modifier.fillMaxWidth().height(42.dp),
                ) {
                    Text(
                        text = strings.actionCreateGroup,
                        style = MaterialTheme.typography.titleSmall,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }

            HorizontalDivider(color = palette.outlineVariant)

            Column(
                modifier = Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = strings.dialogManualLabel,
                    style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                    color = palette.primary,
                )
                GlassTextField(
                    value = manualAddr,
                    onValueChange = { manualAddr = it },
                    placeholder = "192.168.1.20:45800",
                    leadingIcon = BlinkIcons.Globe,
                    containerColor = fieldBg,
                    textStyle = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
                    keyboardOptions = KeyboardOptions(
                        keyboardType = KeyboardType.Uri,
                        imeAction = ImeAction.Done,
                    ),
                    keyboardActions = KeyboardActions(
                        onDone = {
                            if (manualAddr.isNotBlank()) onConnectManual(manualAddr)
                        },
                    ),
                )
                Button(
                    onClick = { onConnectManual(manualAddr) },
                    enabled = manualAddr.isNotBlank(),
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.tintSoft,
                        contentColor = palette.primary,
                        disabledContainerColor = disabledBg,
                        disabledContentColor = disabledFg,
                    ),
                    elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                    modifier = Modifier.fillMaxWidth().height(42.dp),
                ) {
                    Text(
                        text = strings.actionConnect,
                        style = MaterialTheme.typography.titleSmall,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}
