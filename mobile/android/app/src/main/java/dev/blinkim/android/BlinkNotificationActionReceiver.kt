package dev.blinkim.android

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.app.RemoteInput
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

/**
 * Lightweight in-process bridge connecting [BlinkNotificationActionReceiver] to the active
 * [BlinkEngineGateway] without forcing MainActivity to launch.
 */
internal object BlinkNotificationEngineBridge {
    @Volatile
    private var gateway: BlinkEngineGateway? = null

    @Volatile
    private var onAfterMutation: ((ByteArray) -> Unit)? = null

    fun register(
        engine: BlinkEngineGateway,
        onMutation: (ByteArray) -> Unit,
    ) {
        gateway = engine
        onAfterMutation = onMutation
    }

    fun clear(engine: BlinkEngineGateway?) {
        if (engine == null || gateway === engine) {
            gateway = null
            onAfterMutation = null
        }
    }

    fun currentGateway(): BlinkEngineGateway? = gateway

    fun notifyMutated(convId: ByteArray) {
        runCatching { onAfterMutation?.invoke(convId) }
    }
}

/**
 * Pure JVM-testable dispatcher for notification inline quick-reply and mark-as-read actions.
 */
internal object BlinkNotificationActionDispatcher {
    fun handleQuickReply(
        gateway: BlinkEngineGateway?,
        convId: ByteArray,
        replyText: String?,
    ): Boolean {
        val clean = replyText?.trim().orEmpty()
        if (gateway == null || convId.isEmpty() || clean.isEmpty()) return false
        return runCatching {
            val sent = gateway.sendText(convId, clean, null, emptyList())
            runCatching { gateway.markRead(convId, sent.hlcTs) }
            true
        }.getOrDefault(false)
    }

    fun handleMarkRead(
        gateway: BlinkEngineGateway?,
        convId: ByteArray,
    ): Boolean {
        if (gateway == null || convId.isEmpty()) return false
        return runCatching {
            val latestHlc = gateway.listMessages(convId, null, 1u)
                .maxOfOrNull { it.hlcTs }
                ?: ULong.MAX_VALUE
            gateway.markRead(convId, latestHlc)
            true
        }.getOrDefault(false)
    }
}

class BlinkNotificationActionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        val action = intent?.action ?: return
        val convId = decodeHexBytes(intent.getStringExtra(BlinkNotifications.EXTRA_CONVERSATION_ID))
            ?: return
        val pendingResult = goAsync()
        val appContext = context.applicationContext
        val replyText = if (action == BlinkNotifications.ACTION_QUICK_REPLY) {
            RemoteInput.getResultsFromIntent(intent)
                ?.getCharSequence(BlinkNotifications.KEY_TEXT_REPLY)
                ?.toString()
        } else {
            null
        }

        CoroutineScope(SupervisorJob() + Dispatchers.IO).launch {
            try {
                val engine = BlinkNotificationEngineBridge.currentGateway()
                val ok = when (action) {
                    BlinkNotifications.ACTION_QUICK_REPLY ->
                        BlinkNotificationActionDispatcher.handleQuickReply(engine, convId, replyText)
                    BlinkNotifications.ACTION_MARK_READ ->
                        BlinkNotificationActionDispatcher.handleMarkRead(engine, convId)
                    else -> false
                }
                if (ok) {
                    BlinkNotifications.cancelConversation(appContext, convId)
                    BlinkNotificationEngineBridge.notifyMutated(convId)
                } else if (action == BlinkNotifications.ACTION_QUICK_REPLY) {
                    // Always dismiss or resolve the RemoteInput spinner if the engine was no longer running.
                    BlinkNotifications.cancelConversation(appContext, convId)
                    if (engine == null) {
                        val openIntent = Intent(appContext, MainActivity::class.java).apply {
                            this.action = BlinkNotifications.ACTION_OPEN_CONVERSATION
                            putExtra(BlinkNotifications.EXTRA_CONVERSATION_ID, convId.toHexPrefix(convId.size))
                            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
                        }
                        runCatching { appContext.startActivity(openIntent) }
                    }
                }
            } finally {
                pendingResult.finish()
            }
        }
    }
}
