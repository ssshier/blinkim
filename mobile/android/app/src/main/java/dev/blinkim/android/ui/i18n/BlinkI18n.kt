package dev.blinkim.android.ui.i18n

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import dev.blinkim.android.ui.theme.DshAccent

/**
 * 4-language locale enum — aligned with `crates/blink-i18n/src/lib.rs` (`Locale`).
 */
enum class BlinkLocale(
    val code: String,
    val nativeName: String,
    val shortCode: String,
) {
    ZH_CN("zh-CN", "简体中文", "中"),
    EN_US("en-US", "English", "EN"),
    JA_JP("ja-JP", "日本語", "日"),
    KO_KR("ko-KR", "한국어", "한"),
}

@Immutable
interface BlinkStrings {
    // Bottom Navigation & Top Bar
    val navMessages: String
    val navDevices: String
    val navClipboard: String
    val navSettings: String
    val selfAvatar: String
    val initLoading: String
    val initFailed: String

    // Chat List & Filters
    val searchChatsPlaceholder: String
    val filterAll: String
    val filterUnread: String
    val filterGroups: String
    val filterSelfDevices: String
    val e2eeSession: String
    val draftPrefix: String
    val searchHitsTitle: String
    val emptyChatsTitle: String
    val emptyChatsDesc: String
    val dialogNewTitle: String
    val dialogGroupLabel: String
    val dialogGroupPlaceholder: String
    val actionCreateGroup: String
    val inviteDevices: String
    val confirmInvite: String
    val noInviteDevices: String
    val groupMembersLoadFailed: String
    val groupSelectionChanged: String
    val groupInvited: String
    val groupInviteFailed: String
    val dialogManualLabel: String
    val actionConnect: String
    val actionCancel: String
    val actionClose: String
    val conversationActions: String
    val jumpToLatest: String
    val actionDeleteConversation: String
    val actionDelete: String
    val deleteConversationInfo: String
    val toastConversationDeleted: String
    val toastConversationDeleteFailed: String

    // Chat Detail & Bubbles
    val badgeSelfCluster: String
    val badgeVerified: String
    val badgeGroupEpoch: String
    val hlcDivider: String
    val loadOlderMessages: String
    val emptyChat: String
    val fileDedupTag: String
    val downloadFile: String
    val downloadAgain: String
    val downloading: String
    val openFileLocation: String
    val openFileShort: String
    val downloadFailed: String
    val fileSaved: String
    val saveFileFailed: String
    val openLocationFailed: String
    val previewImage: String
    val zoomIn: String
    val zoomOut: String
    val resetZoom: String
    val imageUnavailable: String
    val clipSnapshot: String
    val clipExpand: String
    val clipCollapse: String
    val clipMetaLines: String
    val clipMetaChars: String
    val filePreparing: String
    val filePaused: String
    val fileReadyShort: String
    val actionResumeDownload: String
    val fileEtaPrefix: String
    val msgDecryptFailed: String
    val actionSyncKeys: String
    val actionSend: String
    val clipFullBlob: String
    val actionWriteClip: String
    val actionWriteClipShort: String
    val actionCopyMsg: String
    val actionSelectCopy: String
    val selectCopyTitle: String
    val selectCopyHint: String
    val actionCopyAll: String
    val actionReply: String
    val actionRecall: String
    val replyPrefix: String
    val composerPlaceholder: String
    val msgRecalled: String
    val securitySheetTitle: String
    val e2eeChannelDesc: String
    val recentFiles: String
    val emptyFiles: String
    val chunksSuffix: String

    // Devices & SPAKE2 Pairing
    val devicesTitle: String
    val devicesSearchPlaceholder: String
    val lanDiscovered: String
    val lanOnlineSuffix: String
    val spakeWaiting: String
    val spakePinLabel: String
    val spakePinPlaceholder: String
    val actionTrustPeer: String
    val actionJoinSelf: String
    val trustVerified: String
    val trustSelf: String
    val trustUnverified: String
    val actionStartPair: String
    val actionOpenChat: String
    val actionRemoveDevice: String
    val removeDeviceInfo: String
    val toastDeviceRemoved: String
    val toastDeviceRemoveFailed: String
    val devicesEmptyTitle: String
    val devicesEmptyDesc: String
    val manualConnectTitle: String
    val actionQuicConnect: String

    // Clipboard Hub
    val clipTitle: String
    val clipClusterBadge: String
    val clipSearchPlaceholder: String
    val clipFilterAll: String
    val clipFilterText: String
    val clipFilterFiles: String
    val clipAutoTitle: String
    val clipAutoDesc: String
    val clipFromDevice: String
    val actionPushClip: String
    val actionForwardChat: String
    val clipEmptyTitle: String
    val clipEmptyDesc: String

    // Settings
    val settingsTitle: String
    val settingsCatGeneral: String
    val settingsCatTransfer: String
    val settingsCatStorage: String
    val settingsCatAbout: String
    val settingsStorageTitle: String
    val settingsIdentityTitle: String
    val deviceNameLabel: String
    val saveName: String
    val resetName: String
    val nameSaved: String
    val invalidName: String
    val actionCopyFp: String
    val settingsThemeTitle: String
    val settingsThemeDesc: String
    val modeLight: String
    val modeDark: String
    val modeSystem: String
    val settingsLangTitle: String
    val settingsLangDesc: String
    val settingsTransportTitle: String
    val settingsAutoSync: String
    val settingsAutoSyncDesc: String
    val settingsAutoDl: String
    val settingsQuicPort: String
    val settingsStorage: String
    val settingsStorageCache: String
    val settingsStorageManaged: String
    val settingsStorageOrphans: String
    val settingsStorageExternal: String
    val actionCleanCache: String
    val toastCacheCleaned: String
    val toastCacheNothing: String
    val actionCancelDownload: String
    val toastDownloadCancelled: String
    val stateEncryptedOk: String
    val mdnsActive: String

    // 6 Accent names
    val accentMist: String
    val accentDaiqing: String
    val accentDusk: String
    val accentTurquoise: String
    val accentAmber: String
    val accentGraphite: String

    // Toasts
    val toastClipPushed: String
    val toastClipEmpty: String
    val toastFileSent: String
    val toastCopied: String
    val toastFpCopied: String
    val toastForwarded: String
    val toastGroupCreated: String
    val toastPairVerified: String
    val toastPairFailed: String
    val toastPairSubmitted: String

    val notifChannelMessages: String
    val notifChannelMessagesDesc: String
    val notifPreviewImage: String
    val notifPreviewFile: String
    val notifPreviewClipboard: String
    val notifPreviewFallback: String

    val notifChannelKeepAlive: String
    val notifChannelKeepAliveDesc: String
    val keepAliveNotifTitle: String
    val keepAliveNotifBody: String
    val actionStopKeepAlive: String
    val settingsKeepAlive: String
    val settingsKeepAliveDesc: String
    val actionPinConversation: String
    val actionUnpinConversation: String
    val actionForward: String
    val dialogForwardTitle: String
    val dialogShareTitle: String
    val dialogGroupMembersTitle: String
    val actionRemoveMember: String
    val actionRotateKey: String
    val actionLeaveGroup: String
    val confirmLeaveGroupInfo: String
    val statusTyping: String
    val searchInChatPlaceholder: String
    val searchNoMatches: String
    val toastConversationPinned: String
    val toastConversationUnpinned: String
    val toastMemberRemoved: String
    val toastGroupLeft: String
    val toastKeyRotated: String
    val toastMessageForwarded: String
    val toastSharedSent: String
    val badgeSelf: String
    val actionBack: String
    val navToolbox: String
    val toolboxTitle: String
    val toolboxCategorySecuritySync: String
    val toolboxToolQuickDrop: String
    val toolboxToolTotp: String
    val toolboxToolClipboard: String
    val toolboxQuickDropDesc: String
    val toolboxQuickDropSummary: (Int) -> String
    val toolboxTotpDesc: String
    val toolboxTotpSummary: (Int) -> String
    val toolboxClipboardDesc: String
    val toolboxClipboardSummary: (Int, Boolean) -> String
    val toolboxAutoOn: String
    val qdTitle: String
    val qdSubtitle: String
    val qdOnlineDevices: String
    val qdNoOnlineDevices: String
    val qdNoOnlineDesc: String
    val qdSelfBadge: String
    val qdVerifiedBadge: String
    val qdUnverifiedBadge: String
    val qdPolicyLabel: String
    val qdPolicyAutoSelf: String
    val qdPolicyAutoAll: String
    val qdPolicyAlwaysAsk: String
    val qdPickFiles: String
    val qdPickPhotos: String
    val qdPickFolder: String
    val qdSelectDeviceFirst: String
    val qdIncomingTitle: String
    val qdIncomingFrom: (String) -> String
    val qdAccept: String
    val qdDecline: String
    val qdCancel: String
    val qdClearHistory: String
    val qdSessionsTitle: String
    val qdSessionsEmpty: String
    val qdSavedToDownloads: String
    val qdStatusPending: String
    val qdStatusTransferring: String
    val qdStatusCompleted: String
    val qdStatusDeclined: String
    val qdStatusCancelled: String
    val qdStatusFailed: String
    val qdDirSending: String
    val qdDirReceiving: String
    val qdDirSent: String
    val qdDirReceived: String
    val qdSentToast: String
    val qdReceivedToast: (String) -> String
    val qdFilesCount: (Int) -> String
    val qdShareViaQuickDrop: String
    val totpTitle: String
    val totpSearchPlaceholder: String
    val totpScanAdd: String
    val totpAddManual: String
    val totpEditTitle: String
    val totpDeleteTitle: String
    val totpDeleteDesc: String
    val totpEmptyTitle: String
    val totpEmptyDesc: String
    val totpNoMatch: String
    val totpMaskShow: String
    val totpMaskHide: String
    val totpCopied: String
    val totpToastCopied: String
    val totpToastAdded: String
    val totpToastUpdated: String
    val totpToastDeleted: String
    val totpToastSynced: String
    val totpNextPrefix: String
    val totpPin: String
    val totpUnpin: String
    val totpEdit: String
    val totpSave: String
    val totpSyncTitle: String
    val totpSyncDesc: String
    val totpSyncNone: String
    val totpSyncNow: String
    val totpSyncBadge: (Int) -> String
    val totpOnline: String
    val totpOffline: String
    val totpFieldIssuer: String
    val totpFieldIssuerHint: String
    val totpFieldAccount: String
    val totpFieldAccountHint: String
    val totpFieldSecret: String
    val totpFieldSecretHint: String
    val totpFieldNote: String
    val totpFieldNoteHint: String
    val totpFieldAlgorithm: String
    val totpFieldDigits: String
    val totpFieldPeriod: String
    val totpPreviewTitle: String
    val totpPreviewSubtitle: String
    val totpDuplicateWarn: (String) -> String
    val totpDuplicateReplace: String
    val totpDuplicateKeepBoth: String
    val totpScannerTitle: String
    val totpScannerHint: String
    val totpScannerAlbum: String
    val totpScannerManual: String
    val totpScannerTorch: String
    val totpScannerPermTitle: String
    val totpScannerPermDesc: String
    val totpScannerPermGrant: String
    val totpScannerNoQr: String
    val totpScannerMigrationUnsupported: String
    val totpScannerHotpUnsupported: String
    val totpScannerInvalidQr: String
    val actionUpgradeSelf: String
    val actionAcceptUpgrade: String
    val actionDeclineUpgrade: String
    val selfUpgradeIncomingTitle: String
    val selfUpgradeIncomingDesc: String
    val selfUpgradeOutgoingTitle: String
    val selfUpgradeOutgoingDesc: String
    val selfUpgradeBadgeReq: String
    val selfUpgradeBadgeWait: String
    val toastSelfUpgradeSent: String
    val toastSelfUpgradeDeclined: String
    val toastSelfUpgradeRequested: String
    val toastSelfUpgradeSuccess: String
    val toastSelfClusterAutoLinked: String
    val toastSelfClusterRevoked: String
    val pairQrShow: String
    val pairQrScan: String
    val pairQrTitle: String
    val pairQrDesc: String
    val pairQrScanTitle: String
    val pairQrScanHint: String
    val pairQrInvalid: String
    val pairQrAllowSelf: String
    val pairQrRefresh: String
    val pairQrCopyUri: String
    val pairQrUriCopied: String
    val pairQrManualHint: String
    val pairQrConnected: String
    val totpBackupBtn: String
    val totpBackupTitle: String
    val totpBackupTabExport: String
    val totpBackupTabImport: String
    val totpBackupTabMigrate: String
    val totpBackupExportDesc: String
    val totpBackupImportDesc: String
    val totpBackupMigrateDesc: String
    val totpBackupPassphrase: String
    val totpBackupPassphraseConfirm: String
    val totpBackupIncludeIdentity: String
    val totpBackupExportBtn: String
    val totpBackupImportBtn: String
    val totpBackupUriPh: String
    val totpBackupUriImportBtn: String
    val totpBackupUriExportBtn: String
    val totpBackupPassphraseMismatch: String
    val totpBackupPassphraseShort: String
    val totpBackupExported: String
    val totpBackupImported: (Int, Int, Int) -> String
    val totpBackupUrisCopied: (Int) -> String
    val totpBackupEmptyExport: String
    val qdShareDirectTitle: String
    val qdShareNoPeers: String
    val qdShareSwitchToChat: String
    val chatJumpToBottom: String
    val chatNewMessagesBelow: (Int) -> String
    val appBackupTitle: String
    val appBackupCardDesc: String
    val appBackupManageBtn: String
    val appBackupTabExport: String
    val appBackupTabRestore: String
    val appBackupExportDesc: String
    val appBackupRestoreDesc: String
    val appBackupPassphrase: String
    val appBackupPassphraseConfirm: String
    val appBackupPassphraseShort: String
    val appBackupPassphraseMismatch: String
    val appBackupIncludeIdentity: String
    val appBackupIncludeBlobs: String
    val appBackupIncludeClipboard: String
    val appBackupExportBtn: String
    val appBackupPickFile: String
    val appBackupSummaryTitle: String
    val appBackupStatDevices: String
    val appBackupStatChats: String
    val appBackupStatMsgs: String
    val appBackupHasIdentity: String
    val appBackupMergeBtn: String
    val appBackupReplaceBtn: String
    val appBackupReplaceTitle: String
    val appBackupReplaceWarning: String
    val appBackupReplaceConfirm: String
    val appBackupExportSuccess: String
    val appBackupMergeSuccess: String
    val appBackupRestartNotice: String
    val appBackupReadFailed: String
    val appBackupRetryInspectBtn: String
    val actionClear: String
    val actionPrevMatch: String
    val actionNextMatch: String
    val actionAttachFile: String
    val toastActionFailed: String
    val update: BlinkUpdateStrings
    val keepAlive: BlinkKeepAliveStrings
    fun accentName(accent: DshAccent): String = when (accent) {
        DshAccent.MIST -> accentMist
        DshAccent.DAIQING -> accentDaiqing
        DshAccent.DUSK -> accentDusk
        DshAccent.TURQUOISE -> accentTurquoise
        DshAccent.AMBER -> accentAmber
        DshAccent.GRAPHITE -> accentGraphite
    }
    fun accentShortName(accent: DshAccent): String =
        accentName(accent).replace(Regex("\\s+[A-Za-z]+$"), "")
}

fun blinkStringsFor(locale: BlinkLocale): BlinkStrings = when (locale) {
    BlinkLocale.ZH_CN -> ZhCnStrings
    BlinkLocale.EN_US -> EnUsStrings
    BlinkLocale.JA_JP -> JaJpStrings
    BlinkLocale.KO_KR -> KoKrStrings
}

val LocalBlinkStrings = staticCompositionLocalOf { blinkStringsFor(BlinkLocale.ZH_CN) }
