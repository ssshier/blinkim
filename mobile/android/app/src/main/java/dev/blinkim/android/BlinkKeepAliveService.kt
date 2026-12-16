package dev.blinkim.android

import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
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
            stopSelf()
            return START_NOT_STICKY
        }

        val locale = parseStoredEnum(prefs.getString(KEY_LOCALE, null), enumValues(), BlinkLocale.ZH_CN)
        val strings = blinkStringsFor(locale)
        val notification = BlinkNotifications.buildKeepAliveNotification(this, strings)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(
                BlinkNotifications.NOTIFICATION_ID_KEEP_ALIVE,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC,
            )
        } else {
            startForeground(BlinkNotifications.NOTIFICATION_ID_KEEP_ALIVE, notification)
        }
        return START_STICKY
    }

    override fun onTimeout(startId: Int, fgsType: Int) {
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    companion object {
        const val ACTION_STOP = "dev.blinkim.android.action.STOP_KEEP_ALIVE"

        fun start(context: Context) {
            val intent = Intent(context, BlinkKeepAliveService::class.java)
            runCatching { ContextCompat.startForegroundService(context, intent) }
        }

        fun stop(context: Context) {
            val intent = Intent(context, BlinkKeepAliveService::class.java)
            runCatching { context.stopService(intent) }
        }
    }
}
