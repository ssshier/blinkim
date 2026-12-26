package dev.blinkim.android

import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.i18n.blinkStringsFor

/**
 * Opt-in foreground service that keeps the BlinkIM process alive in the background
 * for reliable LAN/QUIC message reception. Disabled by default.
 */
class BlinkKeepAliveService : Service() {

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            isRunning = false
            getSharedPreferences(PREFS_UI, Context.MODE_PRIVATE)
                .edit()
                .putBoolean(KEY_KEEP_ALIVE, false)
                .apply()
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            return START_NOT_STICKY
        }

        val prefs = getSharedPreferences(PREFS_UI, Context.MODE_PRIVATE)
        if (!prefs.getBoolean(KEY_KEEP_ALIVE, false)) {
            isRunning = false
            stopSelf()
            return START_NOT_STICKY
        }

        val locale = parseStoredEnum(prefs.getString(KEY_LOCALE, null), enumValues(), BlinkLocale.ZH_CN)
        val strings = blinkStringsFor(locale)
        val onlinePeers = intent?.getIntExtra(EXTRA_ONLINE_PEERS, -1)?.takeIf { it >= 0 }
        val notification = BlinkNotifications.buildKeepAliveNotification(this, strings, onlinePeers)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(
                BlinkNotifications.NOTIFICATION_ID_KEEP_ALIVE,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC,
            )
        } else {
            startForeground(BlinkNotifications.NOTIFICATION_ID_KEEP_ALIVE, notification)
        }
        isRunning = true
        return START_STICKY
    }

    override fun onDestroy() {
        isRunning = false
        super.onDestroy()
    }

    override fun onTimeout(startId: Int, fgsType: Int) {
        isRunning = false
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    companion object {
        const val ACTION_STOP = "dev.blinkim.android.action.STOP_KEEP_ALIVE"
        const val EXTRA_ONLINE_PEERS = "dev.blinkim.android.extra.ONLINE_PEERS"

        @Volatile
        internal var isRunning: Boolean = false

        fun start(context: Context, onlinePeers: Int? = null) {
            val intent = Intent(context, BlinkKeepAliveService::class.java).apply {
                if (onlinePeers != null) putExtra(EXTRA_ONLINE_PEERS, onlinePeers)
            }
            runCatching { ContextCompat.startForegroundService(context, intent) }
        }

        fun updateOnlinePeers(context: Context, onlinePeers: Int) {
            if (!isRunning) return
            val prefs = context.getSharedPreferences(PREFS_UI, Context.MODE_PRIVATE)
            if (!prefs.getBoolean(KEY_KEEP_ALIVE, false)) return
            val locale = parseStoredEnum(prefs.getString(KEY_LOCALE, null), enumValues(), BlinkLocale.ZH_CN)
            val strings = blinkStringsFor(locale)
            val notification = BlinkNotifications.buildKeepAliveNotification(context, strings, onlinePeers)
            runCatching {
                NotificationManagerCompat.from(context)
                    .notify(BlinkNotifications.NOTIFICATION_ID_KEEP_ALIVE, notification)
            }
        }

        fun stop(context: Context) {
            val intent = Intent(context, BlinkKeepAliveService::class.java)
            runCatching { context.stopService(intent) }
        }
    }
}
