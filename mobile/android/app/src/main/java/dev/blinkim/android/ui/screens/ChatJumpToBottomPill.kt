package dev.blinkim.android.ui.screens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.ui.components.subtleBorder
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette

@Composable
internal fun ChatJumpToBottomPill(
    visible: Boolean,
    unreadCount: Int,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val hasNew = unreadCount > 0
    AnimatedVisibility(
        visible = visible,
        modifier = modifier,
        enter = fadeIn() + slideInVertically(initialOffsetY = { it / 2 }),
        exit = fadeOut() + slideOutVertically(targetOffsetY = { it / 2 }),
    ) {
        val bg = palette.surfaceHigh.copy(alpha = if (palette.isDark) 0.94f else 0.96f)
        val borderColor = if (hasNew) palette.primary.copy(alpha = 0.36f) else palette.subtleBorder()
        Row(
            modifier = Modifier
                .shadow(elevation = 8.dp, shape = CircleShape, clip = false)
                .clip(CircleShape)
                .background(bg)
                .border(1.dp, borderColor, CircleShape)
                .clickable(role = Role.Button, onClick = onClick)
                .defaultMinSize(minWidth = 38.dp, minHeight = 38.dp)
                .padding(horizontal = if (hasNew) 12.dp else 9.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            Icon(
                imageVector = BlinkIcons.ArrowDown,
                contentDescription = strings.chatJumpToBottom,
                tint = palette.primary,
                modifier = Modifier.size(16.dp),
            )
            if (hasNew) {
                Text(
                    text = strings.chatNewMessagesBelow(unreadCount),
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = palette.primary,
                )
            }
        }
    }
}
