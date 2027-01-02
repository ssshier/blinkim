package dev.blinkim.android.ui.screens

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.content.ReceiveContentListener
import androidx.compose.foundation.content.contentReceiver
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import kotlinx.coroutines.flow.distinctUntilChanged
import uniffi.blink_ffi.FfiMessageView

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun ChatComposerBar(
    state: BlinkUiState,
    inputText: String,
    onInputTextChange: (String) -> Unit,
    onDraftChange: (String) -> Unit,
    onTypingChange: (Boolean) -> Unit,
    onReply: (FfiMessageView?) -> Unit,
    onPickFile: () -> Unit,
    onPushClipboard: () -> Unit,
    onSendText: (String) -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    // Reply Banner (if active)
    state.replyTarget?.let { target ->
        val targetLabel = formatSenderInline(
            resolveSenderName(state, target.senderId, target.senderId.contentEquals(state.selfDeviceId)),
            target.senderFingerprint,
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 4.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(palette.glassBrush())
                .border(0.5.dp, palette.glassBorder, RoundedCornerShape(12.dp))
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Box(
                modifier = Modifier
                    .width(3.dp)
                    .height(24.dp)
                    .clip(CircleShape)
                    .background(palette.primary),
            )
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "${strings.replyPrefix}$targetLabel",
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = palette.primary,
                )
                Text(
                    text = target.plainText,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            IconButton(
                onClick = { onReply(null) },
                modifier = Modifier.size(32.dp),
            ) {
                Icon(
                    imageVector = BlinkIcons.X,
                    contentDescription = strings.actionClose,
                    tint = palette.onSurfaceVariant,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
    }

    // Floating Glass Pill Composer
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .padding(horizontal = 12.dp, vertical = 10.dp),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .shadow(
                    elevation = if (palette.isDark) 12.dp else 8.dp,
                    shape = CircleShape,
                    ambientColor = palette.glassShadow,
                    spotColor = palette.glassShadow,
                )
                .clip(CircleShape)
                .background(palette.glassBarBrush())
                .border(0.5.dp, palette.glassBorder, CircleShape)
                .padding(horizontal = 8.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            IconButton(
                onClick = { onPickFile() },
                modifier = Modifier.size(40.dp),
            ) {
                Icon(
                    imageVector = BlinkIcons.Paperclip,
                    contentDescription = strings.actionAttachFile,
                    tint = palette.onSurfaceVariant,
                    modifier = Modifier.size(22.dp),
                )
            }

            IconButton(
                onClick = onPushClipboard,
                modifier = Modifier.size(40.dp),
            ) {
                Icon(
                    imageVector = BlinkIcons.ClipboardPaste,
                    contentDescription = strings.actionPushClip,
                    tint = palette.onSurfaceVariant,
                    modifier = Modifier.size(22.dp),
                )
            }

            val context = LocalContext.current
            val textFieldState = rememberTextFieldState(initialText = inputText)
            val latestInputText by rememberUpdatedState(inputText)
            val latestOnInputChange by rememberUpdatedState(onInputTextChange)
            val latestOnDraftChange by rememberUpdatedState(onDraftChange)
            val latestOnTypingChange by rememberUpdatedState(onTypingChange)
            LaunchedEffect(inputText) {
                if (textFieldState.text.toString() != inputText) {
                    textFieldState.setTextAndPlaceCursorAtEnd(inputText)
                }
            }
            LaunchedEffect(textFieldState) {
                snapshotFlow { textFieldState.text.toString() }
                    .distinctUntilChanged()
                    .collect { current ->
                        if (current != latestInputText) {
                            latestOnInputChange(current)
                            latestOnDraftChange(current)
                            latestOnTypingChange(current.isNotBlank())
                        }
                    }
            }
            val richPasteListener = remember(context, textFieldState) {
                ReceiveContentListener { transferableContent ->
                    val md = resolveClipDataToMarkdown(transferableContent.clipEntry.clipData, context)
                    if (md != null) {
                        textFieldState.edit {
                            replace(selection.min, selection.max, md)
                        }
                        null
                    } else {
                        transferableContent
                    }
                }
            }

            Box(
                modifier = Modifier
                    .weight(1f)
                    .padding(horizontal = 4.dp),
            ) {
                if (textFieldState.text.isEmpty()) {
                    Text(
                        text = strings.composerPlaceholder,
                        style = MaterialTheme.typography.bodyMedium,
                        color = palette.onSurfaceVariant.copy(alpha = 0.72f),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                BasicTextField(
                    state = textFieldState,
                    textStyle = MaterialTheme.typography.bodyLarge.copy(color = palette.onSurface),
                    cursorBrush = SolidColor(palette.primary),
                    lineLimits = TextFieldLineLimits.MultiLine(maxHeightInLines = 4),
                    modifier = Modifier
                        .fillMaxWidth()
                        .contentReceiver(richPasteListener),
                )
            }

            val currentText = textFieldState.text.toString()
            val canSend = currentText.isNotBlank()
            Box(
                modifier = Modifier
                    .size(40.dp)
                    .clip(CircleShape)
                    .background(
                        if (canSend) palette.primary else palette.controlTrack
                    )
                    .clickable(enabled = canSend) {
                        val toSend = textFieldState.text.toString()
                        if (toSend.isNotBlank()) {
                            onSendText(toSend)
                            textFieldState.setTextAndPlaceCursorAtEnd("")
                            onInputTextChange("")
                            onDraftChange("")
                            onTypingChange(false)
                        }
                    },
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = BlinkIcons.ArrowUp,
                    contentDescription = strings.actionSend,
                    tint = if (canSend) palette.onPrimary else palette.onSurfaceVariant,
                    modifier = Modifier.size(21.dp),
                )
            }
        }
    }
}
