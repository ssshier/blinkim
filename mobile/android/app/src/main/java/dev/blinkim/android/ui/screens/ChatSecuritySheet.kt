package dev.blinkim.android.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.toHexPrefix
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import uniffi.blink_ffi.FfiMessageView

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ChatSecuritySheet(
    state: BlinkUiState,
    subtitleMeta: String,
    showSecuritySheet: Boolean,
    onDismissSecuritySheet: () -> Unit,
    onSelectFileMessage: (FfiMessageView) -> Unit,
) {
    if (!showSecuritySheet) return
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    // Keep the originating message so identical names and files shared in
    // multiple chats always use the correct sender and attachment key.
    val files = remember(state.messages) {
        state.messages.asReversed().filter { !it.isRecalled && it.file != null }
    }
    ModalBottomSheet(
        onDismissRequest = onDismissSecuritySheet,
        shape = RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp),
        containerColor = palette.background,
        tonalElevation = 0.dp,
        dragHandle = {
            Box(
                modifier = Modifier
                    .padding(top = 10.dp, bottom = 6.dp)
                    .size(width = 36.dp, height = 4.dp)
                    .clip(CircleShape)
                    .background(palette.outline),
            )
        },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    imageVector = BlinkIcons.ShieldCheck,
                    contentDescription = null,
                    tint = palette.success,
                    modifier = Modifier.size(20.dp),
                )
                Text(
                    text = strings.securitySheetTitle,
                    style = MaterialTheme.typography.titleMedium,
                    color = palette.onSurface,
                )
            }

            GlassCard(cornerRadius = 14.dp, contentPadding = 12.dp) {
                StatusBadgePill(
                    text = subtitleMeta,
                    containerColor = palette.success.copy(alpha = 0.14f),
                    contentColor = palette.success,
                    icon = BlinkIcons.Lock,
                )
                Spacer(Modifier.height(8.dp))
                Text(
                    text = strings.e2eeChannelDesc,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.onSurfaceVariant,
                )
            }

            Text(
                text = "${strings.recentFiles} (${files.size})",
                style = MaterialTheme.typography.titleSmall,
                color = palette.onSurface,
            )

            if (files.isEmpty()) {
                Text(
                    text = strings.emptyFiles,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.onSurfaceVariant,
                    modifier = Modifier.padding(bottom = 16.dp),
                )
            } else {
                Column(
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.padding(bottom = 16.dp),
                ) {
                    files.take(6).forEach { message ->
                        val blob = message.file ?: return@forEach
                        val key = blob.blake3Hash.toHexPrefix(32)
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .background(palette.surfaceContainer)
                                .clickable {
                                    onDismissSecuritySheet()
                                    onSelectFileMessage(message)
                                }
                                .padding(10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(34.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(palette.tintSoft),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = BlinkIcons.FileText,
                                    contentDescription = null,
                                    tint = palette.primary,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = blob.fileName,
                                    style = MaterialTheme.typography.titleSmall,
                                    color = palette.onSurface,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = fileStatus(blob.sizeBytes, key in state.downloading, state.transferProgress[key]),
                                    fontSize = 11.sp,
                                    fontFamily = FontFamily.Monospace,
                                    color = palette.onSurfaceVariant,
                                )
                            }
                            Icon(BlinkIcons.Ellipsis, contentDescription = null, tint = palette.onSurfaceVariant)
                        }
                    }
                }
            }
        }
    }
}
