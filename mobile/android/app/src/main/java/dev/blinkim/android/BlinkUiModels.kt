package dev.blinkim.android

import android.net.Uri
import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.theme.DshAccent
import dev.blinkim.android.ui.theme.ThemeMode
import uniffi.blink_ffi.FfiBlobStorageStats
import uniffi.blink_ffi.FfiClipboardItemRecord
import uniffi.blink_ffi.FfiConversationSummary
import uniffi.blink_ffi.FfiConversationType
import uniffi.blink_ffi.FfiDeviceInfo
import uniffi.blink_ffi.FfiMessageView
import uniffi.blink_ffi.FfiQuickDropReceivePolicy
import uniffi.blink_ffi.FfiQuickDropSessionView
import uniffi.blink_ffi.FfiSearchHit
import uniffi.blink_ffi.FfiTotpCodeView
import uniffi.blink_ffi.FfiTotpParsedPreview
import uniffi.blink_ffi.FfiUpdateStateKind
import uniffi.blink_ffi.FfiUpdateStatusSnapshot
import java.io.File

// Raw values exported by blink_core::ConversationType via UniFFI.
internal object ConversationType {
    val CHAT = FfiConversationType.CHAT
    val GROUP = FfiConversationType.GROUP
    val SELF_CLUSTER = FfiConversationType.SELF_CLUSTER
}

enum class ChatFilter { ALL, UNREAD, GROUPS, SELF_DEVICES }
enum class ClipboardFilter { ALL, TEXT, FILES }
enum class ToolboxTool { QUICK_DROP, TOTP, CLIPBOARD }

data class PendingTotpPreview(
    val uri: String,
    val preview: FfiTotpParsedPreview,
    val fetchedAtSec: Long,
)

data class IncomingPairingPrompt(
    val deviceId: ByteArray,
    val shortFingerprint: String,
    val nickname: String,
)

data class OutgoingPairingState(
    val deviceId: ByteArray,
    val nickname: String,
    val pin: String,
)

data class SelfUpgradePrompt(
    val deviceId: ByteArray,
    val shortFingerprint: String,
    val nickname: String,
)

data class ReadyFile(val key: String, val messageId: String, val name: String, val source: File)

data class InAppMessageAlert(
    val convId: ByteArray,
    val title: String,
    val preview: String,
    val unreadCount: Int,
    val timestampMs: Long,
)

data class PendingShare(
    val text: String? = null,
    val uris: List<Uri> = emptyList(),
    val preferQuickDrop: Boolean = false,
) {
    val isEmpty: Boolean get() = text.isNullOrBlank() && uris.isEmpty()
}

data class AppVersionInfo(
    val versionName: String,
    val versionCode: UInt,
)

fun idleUpdateStatusSnapshot(): FfiUpdateStatusSnapshot = FfiUpdateStatusSnapshot(
    kind = FfiUpdateStateKind.IDLE,
    manual = false,
    info = null,
    pending = null,
    downloadedBytes = 0uL,
    totalBytes = 0uL,
    errorMessage = null,
)

data class BlinkUiState(
    val isReady: Boolean = false,
    val initError: String? = null,
    val toastMessage: String? = null,
    val inAppAlert: InAppMessageAlert? = null,
    val selfDeviceId: ByteArray = ByteArray(0),
    val selfFingerprint: String = "----",
    val localPort: Int = 0,
    val deviceName: String = "",
    val conversations: List<FfiConversationSummary> = emptyList(),
    val activeConvId: ByteArray? = null,
    val messages: List<FfiMessageView> = emptyList(),
    val isLoadingMessages: Boolean = false,
    val hasMoreMessages: Boolean = false,
    val isLoadingOlderMessages: Boolean = false,
    val replyTarget: FfiMessageView? = null,
    val drafts: Map<String, String> = emptyMap(),
    val searchQuery: String = "",
    val searchHits: List<FfiSearchHit> = emptyList(),
    val chatFilter: ChatFilter = ChatFilter.ALL,
    val devices: List<FfiDeviceInfo> = emptyList(),
    val deviceSearchQuery: String = "",
    val incomingPairing: IncomingPairingPrompt? = null,
    val outgoingPairing: OutgoingPairingState? = null,
    val incomingSelfUpgrade: SelfUpgradePrompt? = null,
    val outgoingSelfUpgrade: SelfUpgradePrompt? = null,
    val pairingQrUri: String? = null,
    val pairingQrAllowSelf: Boolean = true,
    val isProcessingBackup: Boolean = false,
    val appBackupSummary: uniffi.blink_ffi.FfiAppBackupSummary? = null,
    val appBackupSelectedName: String? = null,
    val appBackupRestartRequired: Boolean = false,
    val activeToolboxTool: ToolboxTool? = null,
    val quickDropSessions: List<FfiQuickDropSessionView> = emptyList(),
    val quickDropPolicy: FfiQuickDropReceivePolicy = FfiQuickDropReceivePolicy.AUTO_ACCEPT_SELF,
    val quickDropTargetDeviceId: ByteArray? = null,
    val isSendingQuickDrop: Boolean = false,
    val totpCodes: List<FfiTotpCodeView> = emptyList(),
    val totpFetchedAtSec: Long = 0L,
    val totpSearchQuery: String = "",
    val totpMasked: Boolean = false,
    val totpPendingPreview: PendingTotpPreview? = null,
    val clipboardItems: List<FfiClipboardItemRecord> = emptyList(),
    val clipSearchQuery: String = "",
    val clipFilter: ClipboardFilter = ClipboardFilter.ALL,
    val downloading: Set<String> = emptySet(),
    val readyFiles: List<ReadyFile> = emptyList(),
    val fileLocations: Map<String, Uri> = emptyMap(),
    val transferProgress: Map<String, Pair<Int, Int>> = emptyMap(),
    val transferSpeed: Map<String, Long> = emptyMap(),
    val autoClipboardSync: Boolean = false,
    val keepAliveEnabled: Boolean = false,
    val appVersionName: String = "",
    val appVersionCode: UInt = 0u,
    val autoCheckUpdates: Boolean = true,
    val updateStatus: FfiUpdateStatusSnapshot = idleUpdateStatusSnapshot(),
    val updateCheckedUpToDate: Boolean = false,
    val showUpdateDialog: Boolean = false,
    val storageStats: FfiBlobStorageStats? = null,
    val isCleaningCache: Boolean = false,
    val pendingShare: PendingShare? = null,
    val forwardMessageId: ByteArray? = null,
    val typingConvKeys: Set<String> = emptySet(),
    val themeMode: ThemeMode = ThemeMode.SYSTEM,
    val accent: DshAccent = DshAccent.MIST,
    val locale: BlinkLocale = BlinkLocale.ZH_CN,
) {
    val activeConversation: FfiConversationSummary?
        get() = activeConvId?.let { id -> conversations.firstOrNull { it.convId.contentEquals(id) } }

    val onlinePeerCount: Int
        get() = devices.count { it.online }

    fun isPeerOnline(convId: ByteArray): Boolean =
        devices.any { it.online && it.directChatId.contentEquals(convId) }

    fun isConversationTyping(convId: ByteArray?): Boolean =
        convId != null && convId.toHexPrefix(convId.size) in typingConvKeys

    val totalUnreadCount: Int
        get() = conversations.sumOf { it.unreadCount.toInt() }

    val hasUpdateIndicator: Boolean
        get() = updateStatus.kind == FfiUpdateStateKind.AVAILABLE ||
            updateStatus.kind == FfiUpdateStateKind.READY_TO_INSTALL
}
