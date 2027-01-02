package dev.blinkim.android

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.PersistableBundle
import android.os.Looper
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import dev.blinkim.android.ui.screens.resolveAndroidRichPaste
import uniffi.blink_ffi.FfiPlatformAdapters
import java.io.File
import java.security.KeyStore
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Android [FfiPlatformAdapters] implementation:
 * - Wraps the Ed25519 device identity secret using AndroidKeyStore AES-256-GCM.
 * - Reads/writes [ClipboardManager] safely on the main looper (Android 10+ compliant).
 * - Manages [WifiManager.MulticastLock] for reliable LAN mDNS discovery.
 * - Observes Wi-Fi/Ethernet connectivity transitions to trigger QUIC/mDNS refresh.
 */
class BlinkAndroidAdapters(private val context: Context) : FfiPlatformAdapters {
    private val appContext = context.applicationContext
    private val mainHandler = Handler(Looper.getMainLooper())
    private val keyAlias = "blinkim_identity_wrap_key"
    private val secretFile = File(appContext.filesDir, "blink_identity.enc")
    private var multicastLock: WifiManager.MulticastLock? = null
    private var networkCallback: ConnectivityManager.NetworkCallback? = null

    fun acquireMulticastLock() {
        runSafely {
            if (multicastLock?.isHeld == true) return
            val wifi = appContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager ?: return
            multicastLock = wifi.createMulticastLock("BlinkIM-mDNS").apply {
                setReferenceCounted(false)
                acquire()
            }
        }
    }

    fun releaseMulticastLock() {
        runSafely {
            multicastLock?.takeIf { it.isHeld }?.release()
            multicastLock = null
        }
    }

    fun registerNetworkObserver(onNetworkChanged: () -> Unit) {
        if (networkCallback != null) return
        runSafely {
            val cm = appContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
                ?: return
            val request = NetworkRequest.Builder()
                .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
                .addTransportType(NetworkCapabilities.TRANSPORT_ETHERNET)
                .build()
            val callback = object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) = onNetworkChanged()
                override fun onLost(network: Network) = onNetworkChanged()
            }
            cm.registerNetworkCallback(request, callback)
            networkCallback = callback
        }
    }

    fun unregisterNetworkObserver() {
        runSafely {
            val cb = networkCallback ?: return
            val cm = appContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            cm?.unregisterNetworkCallback(cb)
            networkCallback = null
        }
    }

    private fun getOrCreateWrapKey(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(keyAlias, null) as? SecretKey)?.let { return it }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        gen.init(
            KeyGenParameterSpec.Builder(
                keyAlias,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build()
        )
        return gen.generateKey()
    }

    override fun loadIdentitySecret(): ByteArray? {
        if (!secretFile.exists()) return null
        return runCatching {
            val raw = secretFile.readBytes()
            if (raw.size <= 12) return null
            val iv = raw.copyOfRange(0, 12)
            val ct = raw.copyOfRange(12, raw.size)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, getOrCreateWrapKey(), GCMParameterSpec(128, iv))
            cipher.doFinal(ct)
        }.getOrNull()
    }

    override fun saveIdentitySecret(bytes: ByteArray) {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, getOrCreateWrapKey())
        val ct = cipher.doFinal(bytes)
        secretFile.writeBytes(cipher.iv + ct)
    }

    override fun readClipboardText(): String {
        return runOnMainBlocking("") {
            val cm = appContext.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
            val item = cm?.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)
            val plain = item?.coerceToText(appContext)?.toString().orEmpty()
            resolveAndroidRichPaste(item?.htmlText, plain)
        }
    }

    override fun writeClipboardText(text: String) {
        runOnMainBlocking(Unit) {
            val cm = appContext.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
            cm?.setPrimaryClip(ClipData.newPlainText("BlinkIM", text))
        }
    }

    fun writeSensitiveClipboardText(text: String) {
        runOnMainBlocking(Unit) {
            val cm = appContext.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                ?: return@runOnMainBlocking
            val clip = ClipData.newPlainText("BlinkIM TOTP", text).apply {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    description.extras = PersistableBundle().apply {
                        putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true)
                    }
                }
            }
            cm.setPrimaryClip(clip)
        }
    }

    private fun <T> runOnMainBlocking(default: T, block: () -> T): T {
        if (Looper.myLooper() == Looper.getMainLooper()) {
            return runCatching(block).getOrDefault(default)
        }
        var result: T = default
        val latch = CountDownLatch(1)
        mainHandler.post {
            result = runCatching(block).getOrDefault(default)
            latch.countDown()
        }
        latch.await(1500, TimeUnit.MILLISECONDS)
        return result
    }
}
