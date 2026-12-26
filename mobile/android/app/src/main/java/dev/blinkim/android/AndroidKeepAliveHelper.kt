package dev.blinkim.android

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import java.util.Locale

enum class RomBrand(val displayName: String) {
    XIAOMI("Xiaomi / Redmi"),
    HUAWEI("Huawei / Honor"),
    OPPO("OPPO / OnePlus / Realme"),
    VIVO("vivo / iQOO"),
    SAMSUNG("Samsung"),
    GENERIC("Android"),
}

data class KeepAliveHealth(
    val batteryOptimizationExempt: Boolean,
    val notificationsEnabled: Boolean,
    val romBrand: RomBrand,
)

/**
 * Pure ROM brand classifier used for OEM-specific keep-alive instructions and auto-start Intents.
 */
fun detectRomBrand(manufacturer: String?, brand: String?): RomBrand {
    val combined = "${manufacturer.orEmpty()} ${brand.orEmpty()}".lowercase(Locale.ROOT)
    return when {
        combined.contains("xiaomi") || combined.contains("redmi") || combined.contains("poco") -> RomBrand.XIAOMI
        combined.contains("huawei") || combined.contains("honor") -> RomBrand.HUAWEI
        combined.contains("oppo") || combined.contains("oneplus") || combined.contains("realme") -> RomBrand.OPPO
        combined.contains("vivo") || combined.contains("iqoo") -> RomBrand.VIVO
        combined.contains("samsung") -> RomBrand.SAMSUNG
        else -> RomBrand.GENERIC
    }
}

fun inspectKeepAliveHealth(context: Context): KeepAliveHealth {
    val pm = context.getSystemService(PowerManager::class.java)
    val exempt = runCatching {
        pm?.isIgnoringBatteryOptimizations(context.packageName) == true
    }.getOrDefault(false)
    val notifEnabled = BlinkNotifications.hasPostPermission(context)
    val brand = detectRomBrand(Build.MANUFACTURER, Build.BRAND)
    return KeepAliveHealth(
        batteryOptimizationExempt = exempt,
        notificationsEnabled = notifEnabled,
        romBrand = brand,
    )
}

fun openBatteryOptimizationSettings(context: Context): Boolean {
    val pkgUri = Uri.parse("package:${context.packageName}")
    val candidates = listOf(
        Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, pkgUri),
        Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS),
        appDetailsIntent(context),
    )
    return launchFirstResolvableIntent(context, candidates)
}

fun openNotificationSettings(context: Context): Boolean {
    val candidates = listOf(
        Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).apply {
            putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
        },
        appDetailsIntent(context),
    )
    return launchFirstResolvableIntent(context, candidates)
}

fun openRomAutoStartSettings(context: Context, brand: RomBrand): Boolean {
    val romComponents: List<Pair<String, String>> = when (brand) {
        RomBrand.XIAOMI -> listOf(
            "com.miui.securitycenter" to "com.miui.permcenter.autostart.AutoStartManagementActivity",
            "com.miui.securitycenter" to "com.miui.powercenter.PowerSettings",
        )
        RomBrand.HUAWEI -> listOf(
            "com.huawei.systemmanager" to "com.huawei.systemmanager.startupmgr.ui.StartupNormalAppListActivity",
            "com.huawei.systemmanager" to "com.huawei.systemmanager.optimize.process.ProtectActivity",
        )
        RomBrand.OPPO -> listOf(
            "com.coloros.safecenter" to "com.coloros.safecenter.permission.startup.StartupAppListActivity",
            "com.oplus.battery" to "com.oplus.powermanager.fuelgaue.PowerUsageModelActivity",
            "com.oppo.safe" to "com.oppo.safe.permission.startup.StartupAppListActivity",
        )
        RomBrand.VIVO -> listOf(
            "com.iqoo.secure" to "com.iqoo.secure.ui.phoneoptimize.AddWhiteListActivity",
            "com.vivo.permissionmanager" to "com.vivo.permissionmanager.activity.BgStartUpManagerActivity",
        )
        RomBrand.SAMSUNG -> listOf(
            "com.samsung.android.lool" to "com.samsung.android.sm.battery.ui.BatteryActivity",
        )
        RomBrand.GENERIC -> emptyList()
    }
    val candidates = romComponents.map { (pkg, cls) ->
        Intent().setComponent(ComponentName(pkg, cls))
    } + listOf(
        Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS),
        appDetailsIntent(context),
    )
    return launchFirstResolvableIntent(context, candidates)
}

private fun appDetailsIntent(context: Context): Intent =
    Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${context.packageName}"))

private fun launchFirstResolvableIntent(context: Context, intents: List<Intent>): Boolean {
    for (intent in intents) {
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        val started = runCatching {
            context.startActivity(intent)
            true
        }.getOrDefault(false)
        if (started) return true
    }
    return false
}
