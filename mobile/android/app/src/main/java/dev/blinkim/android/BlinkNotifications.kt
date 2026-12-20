package dev.blinkim.android

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import dev.blinkim.android.ui.i18n.BlinkStrings
import uniffi.blink_ffi.FfiMsgType

internal enum class MessageAlertAction {
    NONE,
    MARK_READ_ONLY,
    IN_APP_BANNER,
    SYSTEM_NOTIFICATION,
}

internal fun decideMessageAlert(
    isSelf: Boolean,
    isSystem: Boolean,
    isRecalled: Boolean,
    isForeground: Boolean,
    isActiveConversation: Boolean,
): MessageAlertAction = when {
    isSelf || isSystem || isRecalled -> MessageAlertAction.NONE
    isForeground && isActiveConversation -> MessageAlertAction.MARK_READ_ONLY
    isForeground -> MessageAlertAction.IN_APP_BANNER
    else -> MessageAlertAction.SYSTEM_NOTIFICATION
}

internal fun formatBadgeCount(count: Int): String = when {
    count <= 0 -> ""
    count > 99 -> "99+"
    else -> count.toString()
}

internal fun decodeHexBytes(hex: String?): ByteArray? {
    val clean = hex?.trim().orEmpty()
    if (clean.isEmpty() || clean.length % 2 != 0) return null
    val out = ByteArray(clean.length / 2)
    for (i in out.indices) {
        val hi = Character.digit(clean[i * 2], 16)
        val lo = Character.digit(clean[i * 2 + 1], 16)
        if (hi < 0 || lo < 0) return null
        out[i] = ((hi shl 4) or lo).toByte()
    }
    return out
}

internal fun formatNotificationPreview(
    plainText: String,
    msgType: FfiMsgType,
    fileName: String?,
    imageLabel: String,
    fileLabel: String,
    clipboardLabel: String,
    fallbackLabel: String,
): String {
    val normalized = plainText.trim().replace(Regex("\\s+"), " ")
    if (normalized.isNotEmpty()) {
        return if (normalized.length > 120) normalized.take(119) + "…" else normalized
    }
    val cleanFile = fileName?.trim().orEmpty()
    return when (msgType) {
        FfiMsgType.IMAGE -> if (cleanFile.isNotEmpty()) "$imageLabel $cleanFile" else imageLabel
        FfiMsgType.FILE -> if (cleanFile.isNotEmpty()) "$fileLabel $cleanFile" else fileLabel
        FfiMsgType.CLIPBOARD -> clipboardLabel
        else -> fallbackLabel
    }
}

internal fun notificationIdFor(convId: ByteArray): Int =
    (convId.contentHashCode() and 0x7FFFFFFF) or 1

internal object BlinkNotifications {
    const val CHANNEL_MESSAGES = "blinkim_messages"
    const val CHANNEL_KEEP_ALIVE = "blinkim_keep_alive"
    const val NOTIFICATION_ID_KEEP_ALIVE = 2001
    const val ACTION_OPEN_CONVERSATION = "dev.blinkim.android.action.OPEN_CONVERSATION"
    const val EXTRA_CONVERSATION_ID = "dev.blinkim.android.extra.CONVERSATION_ID"

    fun ensureChannel(context: Context, strings: BlinkStrings) {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        val channel = NotificationChannel(
            CHANNEL_MESSAGES,
            strings.notifChannelMessages,
            NotificationManager.IMPORTANCE_HIGH,
        ).apply {
            description = strings.notifChannelMessagesDesc
            enableVibration(true)
            setShowBadge(true)
            lockscreenVisibility = Notification.VISIBILITY_PRIVATE
        }
        manager.createNotificationChannel(channel)
    }

    fun ensureKeepAliveChannel(context: Context, strings: BlinkStrings) {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        val channel = NotificationChannel(
            CHANNEL_KEEP_ALIVE,
            strings.notifChannelKeepAlive,
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = strings.notifChannelKeepAliveDesc
            setSound(null, null)
            enableVibration(false)
            setShowBadge(false)
            lockscreenVisibility = Notification.VISIBILITY_PUBLIC
        }
        manager.createNotificationChannel(channel)
    }

    fun buildKeepAliveNotification(context: Context, strings: BlinkStrings): Notification {
        ensureKeepAliveChannel(context, strings)
        val openIntent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val openPending = PendingIntent.getActivity(
            context,
            NOTIFICATION_ID_KEEP_ALIVE,
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val stopIntent = Intent(context, BlinkKeepAliveService::class.java).apply {
            action = BlinkKeepAliveService.ACTION_STOP
        }
        val stopPending = PendingIntent.getService(
            context,
            NOTIFICATION_ID_KEEP_ALIVE + 1,
            stopIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        return NotificationCompat.Builder(context, CHANNEL_KEEP_ALIVE)
            .setSmallIcon(R.drawable.ic_stat_blink)
            .setContentTitle(strings.keepAliveNotifTitle)
            .setContentText(strings.keepAliveNotifBody)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .setOngoing(true)
            .setSilent(true)
            .setContentIntent(openPending)
            .addAction(0, strings.actionStopKeepAlive, stopPending)
            .build()
    }

    fun hasPostPermission(context: Context): Boolean {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                context,
                Manifest.permission.POST_NOTIFICATIONS,
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) return false
        }
        return NotificationManagerCompat.from(context).areNotificationsEnabled()
    }

    fun notifyMessage(
        context: Context,
        strings: BlinkStrings,
        convId: ByteArray,
        title: String,
        body: String,
        unreadCount: Int,
    ) {
        ensureChannel(context, strings)
        if (!hasPostPermission(context)) return

        val notifId = notificationIdFor(convId)
        val launchIntent = Intent(context, MainActivity::class.java).apply {
            action = ACTION_OPEN_CONVERSATION
            putExtra(EXTRA_CONVERSATION_ID, convId.toHexPrefix(convId.size))
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val pendingIntent = PendingIntent.getActivity(
            context,
            notifId,
            launchIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val notification = NotificationCompat.Builder(context, CHANNEL_MESSAGES)
            .setSmallIcon(R.drawable.ic_stat_blink)
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
            .setCategory(NotificationCompat.CATEGORY_MESSAGE)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setDefaults(NotificationCompat.DEFAULT_ALL)
            .setAutoCancel(true)
            .setNumber(unreadCount.coerceAtLeast(1))
            .setContentIntent(pendingIntent)
            .setWhen(System.currentTimeMillis())
            .setShowWhen(true)
            .build()

        runCatching {
            NotificationManagerCompat.from(context).notify(notifId, notification)
        }
    }

    fun cancelConversation(context: Context, convId: ByteArray) {
        runCatching {
            NotificationManagerCompat.from(context).cancel(notificationIdFor(convId))
        }
    }
}
