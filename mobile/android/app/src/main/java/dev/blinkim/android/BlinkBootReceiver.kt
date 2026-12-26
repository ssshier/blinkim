package dev.blinkim.android

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.i18n.blinkStringsFor

/**
 * Handles device boot and app replacement when the user opted in to keep-alive (`KEY_KEEP_ALIVE == true`).
 *
 * On Android 15+ (API 35), `BOOT_COMPLETED` is restricted from starting `dataSync` foreground
 * services, and after a cold reboot the Rust QUIC engine has not yet been initialized until the
 * user opens the app. When the engine is not yet active in-process, post a quiet tap-to-resume
 * notification instead of launching an empty foreground service.
 */
class BlinkBootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        val action = intent?.action ?: return
        if (action != Intent.ACTION_BOOT_COMPLETED && action != Intent.ACTION_MY_PACKAGE_REPLACED) {
            return
        }
        val prefs = context.getSharedPreferences(PREFS_UI, Context.MODE_PRIVATE)
        if (!prefs.getBoolean(KEY_KEEP_ALIVE, false)) {
            return
        }
        val engineRunning = BlinkNotificationEngineBridge.currentGateway() != null
        val canStartFgs = engineRunning &&
            !(action == Intent.ACTION_BOOT_COMPLETED && Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM)
        if (canStartFgs) {
            BlinkKeepAliveService.start(context)
        } else {
            val locale = parseStoredEnum(prefs.getString(KEY_LOCALE, null), enumValues(), BlinkLocale.ZH_CN)
            BlinkNotifications.notifyResumeKeepAlive(context, blinkStringsFor(locale))
        }
    }
}
