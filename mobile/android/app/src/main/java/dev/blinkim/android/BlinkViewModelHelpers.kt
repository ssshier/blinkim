package dev.blinkim.android

import android.app.Application
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.OpenableColumns
import androidx.core.content.pm.PackageInfoCompat
import dev.blinkim.android.ui.i18n.BlinkStrings
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiMsgType
import uniffi.blink_ffi.FfiQuickDropSessionView
import uniffi.blink_ffi.FfiTrustLevel
import java.text.SimpleDateFormat
import java.util.Date
import java.util.LinkedHashMap
import java.util.Locale

internal fun cacheKey(convId: ByteArray): String = convId.toHexPrefix(convId.size)

internal fun resolveDisplayName(app: Application, uri: Uri): String {
    app.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
        ?.use { cursor ->
            if (cursor.moveToFirst()) {
                val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (idx >= 0) {
                    val name = cursor.getString(idx)
                    if (!name.isNullOrBlank()) return name
                }
            }
        }
    return "blink_${System.currentTimeMillis()}.bin"
}

internal fun groupInviteCandidates(
    devices: List<FfiDeviceInfo>,
    members: List<ByteArray>,
    selfId: ByteArray,
): Map<String, FfiDeviceInfo> {
    // UniFFI returns new byte arrays on each refresh. Key by the full ID, not the displayed fingerprint.
    val excluded = members.mapTo(mutableSetOf()) { it.toHexPrefix(it.size) }
    excluded.add(selfId.toHexPrefix(selfId.size))
    return devices.asSequence()
        .filter { it.online }
        .associateBy { it.deviceId.toHexPrefix(it.deviceId.size) }
        .filterKeys { it !in excluded }
}

fun ByteArray.toHexPrefix(bytes: Int = 6): String =
    take(bytes).joinToString("") { "%02x".format(it) }

/**
 * Formats an HLC timestamp (upper 48 bits = physical ms, lower 16 bits = logical counter) into HH:mm.
 */
fun formatHlcTime(hlcTs: ULong): String {
    if (hlcTs == 0uL) return ""
    val millis = (hlcTs shr 16).toLong()
    if (millis <= 0L) return ""
    return SimpleDateFormat("HH:mm", Locale.getDefault()).format(Date(millis))
}

/**
 * Formats a Unix timestamp (seconds or milliseconds) into HH:mm.
 */
fun formatTimestamp(rawTs: ULong): String {
    if (rawTs == 0uL) return ""
    val millis = if (rawTs < 10_000_000_000uL) rawTs.toLong() * 1000L else rawTs.toLong()
    return SimpleDateFormat("HH:mm", Locale.getDefault()).format(Date(millis))
}

fun formatTotpCode(code: String): String {
    val clean = code.trim()
    return when (clean.length) {
        6 -> "${clean.substring(0, 3)} ${clean.substring(3)}"
        8 -> "${clean.substring(0, 4)} ${clean.substring(4)}"
        else -> clean.chunked(3).joinToString(" ")
    }
}

internal const val TRANSFER_CHUNK_BYTES = 1024L * 1024L
internal const val MESSAGE_PAGE_SIZE = 100
internal const val MAX_LOADED_MESSAGES = 2000

internal data class MessagePage<T>(
    val items: List<T>,
    val hasMore: Boolean,
)

internal fun <T> sliceNewestPage(fetched: List<T>, limit: Int): MessagePage<T> =
    if (fetched.size > limit) {
        MessagePage(fetched.drop(fetched.size - limit), hasMore = true)
    } else {
        MessagePage(fetched, hasMore = false)
    }

internal fun computeRefreshMessageLimit(currentCount: Int): Int =
    currentCount.coerceAtLeast(MESSAGE_PAGE_SIZE).coerceAtMost(MAX_LOADED_MESSAGES)

internal fun <T, K> prependOlderMessages(older: List<T>, existing: List<T>, keyOf: (T) -> K): List<T> {
    if (older.isEmpty()) return existing
    if (existing.isEmpty()) return older
    val seen = existing.mapTo(HashSet(existing.size)) { keyOf(it) }
    val uniqueOlder = older.filter { seen.add(keyOf(it)) }
    if (uniqueOlder.isEmpty()) return existing
    return ArrayList<T>(uniqueOlder.size + existing.size).apply {
        addAll(uniqueOlder)
        addAll(existing)
    }
}

internal const val MAX_CACHED_CONVERSATIONS = 16
internal val MSG_TYPE_SYSTEM = FfiMsgType.SYSTEM
internal const val PREFS_DRAFTS = "chat_drafts"
internal const val KEY_THEME_MODE = "theme_mode"
internal const val KEY_ACCENT = "accent"
internal const val KEY_LOCALE = "locale"
internal const val KEY_KEEP_ALIVE = "keep_alive_enabled"
internal const val KEY_AUTO_CLIPBOARD_SYNC = "auto_clipboard_sync"
internal const val KEY_AUTO_CHECK_UPDATES = "auto_check_updates"
internal const val KEY_DISMISSED_UPDATE_VERSION = "dismissed_update_version"

internal fun resolveAppVersionInfo(app: Application): AppVersionInfo = runCatching {
    val pkgInfo = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        app.packageManager.getPackageInfo(app.packageName, PackageManager.PackageInfoFlags.of(0))
    } else {
        @Suppress("DEPRECATION")
        app.packageManager.getPackageInfo(app.packageName, 0)
    }
    val versionName = pkgInfo.versionName?.trim().orEmpty().ifBlank { "0.0.0" }
    val versionCode = PackageInfoCompat.getLongVersionCode(pkgInfo).coerceAtLeast(0L).toUInt()
    AppVersionInfo(versionName = versionName, versionCode = versionCode)
}.getOrDefault(AppVersionInfo(versionName = "0.0.0", versionCode = 0u))
internal const val REFRESH_COALESCE_WINDOW_MS = 80L
internal const val MAX_EVENT_BATCH_SIZE = 128
internal const val SEARCH_DEBOUNCE_MS = 220L
internal const val TYPING_THROTTLE_MS = 2_000L
internal const val TYPING_EXPIRY_MS = 4_000L

internal fun <T : Enum<T>> parseStoredEnum(raw: String?, values: Array<T>, default: T): T =
    if (raw.isNullOrBlank()) default else values.firstOrNull { it.name == raw } ?: default

internal fun normalizeDraftText(text: String): String? =
    if (text.isBlank()) null else text

internal fun normalizeShareText(text: String?, subject: String? = null): String? {
    val body = text?.trim().orEmpty()
    val subj = subject?.trim().orEmpty()
    return when {
        body.isEmpty() && subj.isEmpty() -> null
        body.isEmpty() -> subj
        subj.isEmpty() || body.startsWith(subj) -> body
        else -> "$subj\n$body"
    }
}

internal fun findMatchingMessageIndices(texts: List<String>, query: String): List<Int> {
    val needle = query.trim().lowercase()
    if (needle.isEmpty()) return emptyList()
    return texts.indices.filter { texts[it].lowercase().contains(needle) }
}

internal const val QUICK_DROP_SHARE_ACTIVITY_SUFFIX = ".QuickDropShareActivity"

internal fun isQuickDropShareComponent(className: String?): Boolean =
    className?.endsWith(QUICK_DROP_SHARE_ACTIVITY_SUFFIX) == true

internal fun extractSharePayload(intent: Intent?): PendingShare? {
    if (intent == null) return null
    val action = intent.action ?: return null
    if (action != Intent.ACTION_SEND && action != Intent.ACTION_SEND_MULTIPLE) return null
    val text = normalizeShareText(
        intent.getStringExtra(Intent.EXTRA_TEXT),
        intent.getStringExtra(Intent.EXTRA_SUBJECT),
    )
    val uris = buildList {
        if (action == Intent.ACTION_SEND) {
            val single = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
            } else {
                @Suppress("DEPRECATION")
                intent.getParcelableExtra(Intent.EXTRA_STREAM)
            }
            if (single != null) add(single)
        } else {
            val multi = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java)
            } else {
                @Suppress("DEPRECATION")
                intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM)
            }
            if (multi != null) addAll(multi)
        }
    }
    val preferQuickDrop = isQuickDropShareComponent(intent.component?.className) && uris.isNotEmpty()
    return PendingShare(text = text, uris = uris, preferQuickDrop = preferQuickDrop)
        .takeUnless { it.isEmpty }
}

internal fun computeCoalesceDelayMs(
    nowMs: Long,
    lastFlushMs: Long,
    windowMs: Long = REFRESH_COALESCE_WINDOW_MS,
): Long {
    if (lastFlushMs == Long.MIN_VALUE) return 0L
    val elapsed = nowMs - lastFlushMs
    return if (elapsed in 0 until windowMs) windowMs - elapsed else 0L
}

internal data class PendingMessageAlert<T>(
    val convKey: String,
    val action: MessageAlertAction,
    val message: T,
)

internal class EventRefreshBatch<T> {
    private val touched = LinkedHashMap<String, ByteArray>()
    private val incoming = LinkedHashMap<String, T>()
    var refreshConversations: Boolean = false
        private set
    var refreshClipboard: Boolean = false
        private set
    var refreshActiveMessages: Boolean = false
        private set

    val isEmpty: Boolean
        get() = touched.isEmpty() && !refreshConversations && !refreshClipboard && !refreshActiveMessages && incoming.isEmpty()

    val hasIncomingMessages: Boolean
        get() = incoming.isNotEmpty()

    val touchedConversations: Map<String, ByteArray>
        get() = touched

    fun markConversationTouched(convKey: String, convId: ByteArray) {
        touched.putIfAbsent(convKey, convId)
    }

    fun markConversationsDirty() {
        refreshConversations = true
    }

    fun markClipboardDirty() {
        refreshClipboard = true
    }

    fun markActiveMessagesDirty() {
        refreshActiveMessages = true
    }

    fun recordIncomingMessage(convKey: String, message: T) {
        // Re-insert so the most recently messaged conversation stays last.
        incoming.remove(convKey)
        incoming[convKey] = message
    }

    /**
     * Evaluates alert routing once per affected conversation using its latest message.
     * Keeps every SYSTEM_NOTIFICATION and collapses IN_APP_BANNER to the newest conversation.
     */
    fun resolveAlertsToDispatch(decide: (String) -> MessageAlertAction): List<PendingMessageAlert<T>> {
        if (incoming.isEmpty()) return emptyList()
        val result = mutableListOf<PendingMessageAlert<T>>()
        var latestBanner: PendingMessageAlert<T>? = null
        for ((convKey, message) in incoming) {
            when (val action = decide(convKey)) {
                MessageAlertAction.SYSTEM_NOTIFICATION -> result.add(PendingMessageAlert(convKey, action, message))
                MessageAlertAction.IN_APP_BANNER -> latestBanner = PendingMessageAlert(convKey, action, message)
                else -> Unit
            }
        }
        if (latestBanner != null) {
            result.add(latestBanner)
        }
        return result
    }
}

fun formatBytes(bytes: ULong): String {
    val b = bytes.toDouble()
    return when {
        b >= 1024.0 * 1024.0 * 1024.0 -> String.format(Locale.US, "%.1f GB", b / (1024.0 * 1024.0 * 1024.0))
        b >= 1024.0 * 1024.0 -> String.format(Locale.US, "%.1f MB", b / (1024.0 * 1024.0))
        b >= 1024.0 -> String.format(Locale.US, "%.1f KB", b / 1024.0)
        else -> "${bytes} B"
    }
}

internal fun formatStorageBytes(bytes: ULong): String = formatBytes(bytes)

fun formatSpeed(bytesPerSec: Long): String {
    val b = bytesPerSec.coerceAtLeast(0L).toDouble()
    return when {
        b >= 1024.0 * 1024.0 -> String.format(Locale.US, "%.2f MB/s", b / (1024.0 * 1024.0))
        b >= 1024.0 -> String.format(Locale.US, "%.1f KB/s", b / 1024.0)
        else -> "${b.toLong()} B/s"
    }
}

internal fun isPairingQrUri(raw: String): Boolean =
    raw.trim().startsWith("blinkim://pair", ignoreCase = true)

internal data class TotpBatchInput(
    val otpauthUris: List<String>,
    val migrationUris: List<String>,
    val invalidCount: Int,
) {
    val isEmpty: Boolean get() = otpauthUris.isEmpty() && migrationUris.isEmpty() && invalidCount == 0
}

internal fun parseTotpBatchInput(raw: String): TotpBatchInput {
    val otpauth = mutableListOf<String>()
    val migrations = mutableListOf<String>()
    var invalid = 0
    for (line in raw.lineSequence()) {
        val trimmed = line.trim()
        if (trimmed.isEmpty() || trimmed.startsWith("#")) continue
        when {
            trimmed.startsWith("otpauth://", ignoreCase = true) -> otpauth.add(trimmed)
            trimmed.startsWith("otpauth-migration://", ignoreCase = true) -> migrations.add(trimmed)
            else -> invalid += 1
        }
    }
    return TotpBatchInput(otpauth, migrations, invalid)
}

enum class BackupPassphraseError {
    TOO_SHORT,
    MISMATCH,
}

internal const val MIN_BACKUP_PASSPHRASE_LENGTH = 8

internal fun validateBackupPassphrase(passphrase: String, confirm: String): BackupPassphraseError? = when {
    passphrase.length < MIN_BACKUP_PASSPHRASE_LENGTH -> BackupPassphraseError.TOO_SHORT
    passphrase != confirm -> BackupPassphraseError.MISMATCH
    else -> null
}

internal fun sortQuickDropOnlinePeers(
    devices: List<FfiDeviceInfo>,
    selfDeviceId: ByteArray,
): List<FfiDeviceInfo> {
    return devices
        .filter { it.online && !it.deviceId.contentEquals(selfDeviceId) }
        .sortedWith(
            compareBy<FfiDeviceInfo> {
                when (it.trustLevel) {
                    FfiTrustLevel.SELF_CLUSTER -> 0
                    FfiTrustLevel.VERIFIED -> 1
                    FfiTrustLevel.UNVERIFIED -> 2
                }
            }.thenBy { it.nickname.lowercase() },
        )
}

internal fun summarizeQuickDropFiles(
    session: FfiQuickDropSessionView,
    filesCountText: String,
): String {
    if (session.files.isEmpty()) return ""
    if (session.files.size == 1) return session.files[0].relativePath
    return "${session.files[0].relativePath} · $filesCountText"
}

/**
 * Strips UniFFI exception field wrappers (e.g. `reason=clipboard error: ...`) and maps
 * common clipboard failures to localized user-facing copy.
 */
internal fun formatFriendlyClipboardError(
    rawMessage: String?,
    strings: BlinkStrings,
    fallback: String,
): String {
    val cleaned = rawMessage
        ?.trim()
        ?.removePrefix("reason=")
        ?.trim()
        ?.removePrefix("clipboard error:")
        ?.trim()
        .orEmpty()
    if (cleaned.isEmpty()) return fallback
    if (cleaned.contains("clipboard is empty", ignoreCase = true)) {
        return strings.toastClipEmpty
    }
    return cleaned
}
