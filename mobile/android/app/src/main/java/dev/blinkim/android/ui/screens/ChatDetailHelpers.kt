package dev.blinkim.android.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.blinkim.android.BlinkUiState
import dev.blinkim.android.ConversationType
import dev.blinkim.android.formatBytes
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.DshPalette
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiMsgType

@Composable
internal fun fileStatus(size: ULong, downloading: Boolean, progress: Pair<Int, Int>?): String {
    val label = formatBytes(size)
    return when {
        progress != null && progress.second > 0 -> "$label · ${progress.first * 100L / progress.second}%"
        downloading -> "$label · ${LocalBlinkStrings.current.downloading}"
        else -> label
    }
}

@Composable
internal fun BottomSheetActionRow(
    icon: ImageVector,
    label: String,
    tint: Color,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(20.dp),
        )
        Text(
            text = label,
            style = MaterialTheme.typography.bodyLarge,
            fontWeight = FontWeight.Medium,
            color = tint,
        )
    }
}

internal const val MESSAGE_GROUP_WINDOW_MS = 5L * 60L * 1000L
internal val MSG_TYPE_SYSTEM = FfiMsgType.SYSTEM

internal fun hlcMillis(hlcTs: ULong): Long {
    if (hlcTs == 0uL) return 0L
    return (hlcTs shr 16).toLong().coerceAtLeast(0L)
}

internal fun localDayKey(millis: Long): Int? {
    if (millis <= 0L) return null
    val cal = Calendar.getInstance().apply { timeInMillis = millis }
    return cal.get(Calendar.YEAR) * 1000 + cal.get(Calendar.DAY_OF_YEAR)
}

internal fun BlinkLocale.toJavaLocale(): Locale = when (this) {
    BlinkLocale.ZH_CN -> Locale.SIMPLIFIED_CHINESE
    BlinkLocale.EN_US -> Locale.US
    BlinkLocale.JA_JP -> Locale.JAPAN
    BlinkLocale.KO_KR -> Locale.KOREA
}

internal fun formatHlcDateLabel(millis: Long, blinkLocale: BlinkLocale = BlinkLocale.ZH_CN): String {
    if (millis <= 0L) return ""
    val now = Calendar.getInstance()
    val target = Calendar.getInstance().apply { timeInMillis = millis }
    val locale = blinkLocale.toJavaLocale()
    val sameYear = now.get(Calendar.YEAR) == target.get(Calendar.YEAR)
    val pattern = when (blinkLocale) {
        BlinkLocale.ZH_CN, BlinkLocale.JA_JP -> if (sameYear) "M月d日" else "yyyy年M月d日"
        BlinkLocale.KO_KR -> if (sameYear) "M월 d일" else "yyyy년 M월 d일"
        BlinkLocale.EN_US -> if (sameYear) "MMM d" else "MMM d, yyyy"
    }
    return SimpleDateFormat(pattern, locale).format(Date(millis))
}

internal fun shouldGroupMessages(prev: FfiMessageView, curr: FfiMessageView): Boolean {
    if (prev.msgType == MSG_TYPE_SYSTEM || curr.msgType == MSG_TYPE_SYSTEM) return false
    if (!prev.senderId.contentEquals(curr.senderId)) return false
    val prevMs = hlcMillis(prev.hlcTs)
    val currMs = hlcMillis(curr.hlcTs)
    if (localDayKey(prevMs) != localDayKey(currMs)) return false
    return kotlin.math.abs(currMs - prevMs) <= MESSAGE_GROUP_WINDOW_MS
}

internal fun resolveSenderName(state: BlinkUiState, senderId: ByteArray, isSelf: Boolean): String {
    if (isSelf) return state.deviceName.trim()
    val fromDevice = state.devices
        .firstOrNull { it.deviceId.contentEquals(senderId) }
        ?.nickname
        ?.trim()
        .orEmpty()
    if (fromDevice.isNotEmpty()) return fromDevice
    val conv = state.activeConversation
    if (conv?.convType == ConversationType.CHAT) return conv.title.trim()
    return ""
}

internal fun splitSenderLabel(name: String, fingerprint: String): Pair<String, String?> {
    val cleanName = name.trim()
    val fp = fingerprint.trim()
    return when {
        cleanName.isEmpty() || cleanName.equals(fp, ignoreCase = true) -> fp to null
        fp.isEmpty() -> cleanName to null
        else -> cleanName to fp
    }
}

internal fun formatSenderInline(name: String, fingerprint: String): String {
    val (primary, code) = splitSenderLabel(name, fingerprint)
    return if (code != null) "$primary | $code" else primary
}

internal fun senderNameColor(
    senderId: ByteArray?,
    palette: DshPalette,
    isGroup: Boolean,
    isSelfSender: Boolean = false,
): Color {
    if (!isGroup || isSelfSender || senderId == null) return palette.primary
    return when ((senderId.firstOrNull()?.toInt()?.and(0xFF) ?: 0) % 6) {
        0 -> palette.primary
        1 -> palette.purple
        2 -> palette.success
        3 -> palette.warning
        4 -> lerp(palette.primary, palette.success, 0.50f)
        else -> lerp(palette.error, palette.purple, 0.35f)
    }
}

internal fun avatarColors(
    senderId: ByteArray,
    palette: DshPalette,
    isGroup: Boolean,
): Pair<Color, Color> {
    if (!isGroup) return palette.tintSoft to palette.primary
    val accent = senderNameColor(senderId, palette, isGroup = true)
    return accent.copy(alpha = if (palette.isDark) 0.24f else 0.15f) to accent
}

internal fun groupedBubbleShape(isSelf: Boolean, isGroupStart: Boolean, isGroupEnd: Boolean): RoundedCornerShape {
    val r = 12.dp
    val s = 4.dp
    return RoundedCornerShape(
        topStart = if (!isSelf && !isGroupStart) s else r,
        topEnd = if (isSelf && !isGroupStart) s else r,
        bottomEnd = if (isSelf && !isGroupEnd) s else r,
        bottomStart = if (!isSelf && !isGroupEnd) s else r,
    )
}

internal fun fileExtensionBadge(fileName: String): String {
    val ext = fileName.substringAfterLast('.', "").trim()
    return if (ext.length in 1..4 && ext.all { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' }) {
        ext.uppercase(Locale.US)
    } else "?"
}

@Composable
internal fun InnerSenderHeader(
    primaryLabel: String,
    senderColor: Color,
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Text(
            text = primaryLabel,
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold,
            color = senderColor,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false),
        )
    }
}

internal fun messageWithMentions(text: String, names: List<String>, color: Color): AnnotatedString {
    val choices = (names + listOf("所有人", "全体成员", "everyone", "all"))
        .filter { it.isNotBlank() }.distinct().sortedByDescending { it.length }
        .joinToString("|") { Regex.escape(it) }
    val pattern = Regex("(?<![\\p{L}\\p{N}_])@(?:$choices|[\\p{L}\\p{N}_-]+)(?![\\p{L}\\p{N}_-])")
    return buildAnnotatedString {
        var cursor = 0
        pattern.findAll(text).forEach { match ->
            append(text.substring(cursor, match.range.first))
            withStyle(SpanStyle(color = color, fontWeight = FontWeight.SemiBold)) { append(match.value) }
            cursor = match.range.last + 1
        }
        append(text.substring(cursor))
    }
}


internal fun clipTextStats(text: String): Pair<Int, Int> {
    val chars = text.length
    val lines = if (text.isEmpty()) 0 else text.count { it == '\n' } + 1
    return lines to chars
}

internal fun formatClipMeta(text: String, linesUnit: String, charsUnit: String): String {
    val (lines, chars) = clipTextStats(text)
    return if (lines > 1) "$lines $linesUnit · $chars $charsUnit" else "$chars $charsUnit"
}

internal fun formatEta(remainingSecs: Long): String = when {
    remainingSecs >= 3600 -> "${remainingSecs / 3600}h ${(remainingSecs % 3600) / 60}m"
    remainingSecs >= 60 -> "${remainingSecs / 60}m ${(remainingSecs % 60).toString().padStart(2, '0')}s"
    else -> "${remainingSecs.coerceAtLeast(1)}s"
}

internal fun fileTypeIcon(fileName: String): ImageVector {
    val ext = fileName.substringAfterLast('.', "").lowercase()
    return when (ext) {
        "zip", "tar", "gz", "tgz", "bz2", "xz", "7z", "rar", "dmg", "iso", "apk" -> BlinkIcons.FileArchive
        "rs", "js", "mjs", "ts", "tsx", "jsx", "py", "go", "java", "kt", "swift",
        "c", "cc", "cpp", "h", "hpp", "json", "toml", "yaml", "yml", "xml",
        "html", "css", "sql", "sh", "zsh" -> BlinkIcons.FileCode
        "txt", "md", "pdf", "doc", "docx", "csv", "log", "rtf", "ftl" -> BlinkIcons.FileText
        else -> BlinkIcons.File
    }
}

@Composable
internal fun SystemMessagePillRow(
    msg: FfiMessageView,
    index: Int,
    dateDivider: String?,
    onSyncKeys: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val isDecryptFailed = msg.plainText == "[Message could not be decrypted]"
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = if (index == 0 || dateDivider != null) 4.dp else 10.dp, bottom = 2.dp),
        contentAlignment = Alignment.Center,
    ) {
        if (isDecryptFailed) {
            Row(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(palette.badgeBg(palette.warning))
                    .border(0.5.dp, palette.warning.copy(alpha = 0.28f), CircleShape)
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    imageVector = BlinkIcons.Shield,
                    contentDescription = null,
                    tint = palette.warning,
                    modifier = Modifier.size(13.dp),
                )
                Text(
                    text = strings.msgDecryptFailed,
                    fontSize = 11.sp,
                    color = palette.warning,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                Row(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(palette.surfaceHigh.copy(alpha = if (palette.isDark) 0.85f else 0.92f))
                        .clickable(onClick = onSyncKeys)
                        .padding(horizontal = 8.dp, vertical = 3.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Icon(
                        imageVector = BlinkIcons.RefreshCw,
                        contentDescription = null,
                        tint = palette.primary,
                        modifier = Modifier.size(11.dp),
                    )
                    Text(
                        text = strings.actionSyncKeys,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Medium,
                        color = palette.primary,
                        maxLines = 1,
                        softWrap = false,
                    )
                }
            }
        } else {
            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(palette.surfaceContainer.copy(alpha = 0.72f))
                    .padding(horizontal = 10.dp, vertical = 3.dp),
            ) {
                Text(
                    text = msg.plainText,
                    fontSize = 11.sp,
                    color = palette.onSurfaceVariant,
                )
            }
        }
    }
}

