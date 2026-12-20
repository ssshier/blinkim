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
    fun accentName(accent: DshAccent): String = when (accent) {
        DshAccent.MIST -> accentMist
        DshAccent.DAIQING -> accentDaiqing
        DshAccent.DUSK -> accentDusk
        DshAccent.TURQUOISE -> accentTurquoise
        DshAccent.AMBER -> accentAmber
        DshAccent.GRAPHITE -> accentGraphite
    }
}

fun blinkStringsFor(locale: BlinkLocale): BlinkStrings = when (locale) {
    BlinkLocale.ZH_CN -> ZhCnStrings
    BlinkLocale.EN_US -> EnUsStrings
    BlinkLocale.JA_JP -> JaJpStrings
    BlinkLocale.KO_KR -> KoKrStrings
}

private object ZhCnStrings : BlinkStrings {
    override val navMessages = "消息"
    override val navDevices = "设备"
    override val navClipboard = "剪贴板"
    override val navSettings = "设置"
    override val selfAvatar = "我"
    override val initLoading = "正在初始化加密身份与局域网引擎..."
    override val initFailed = "BlinkIM 引擎启动失败"

    override val searchChatsPlaceholder = "搜索消息、设备或剪贴板..."
    override val filterAll = "全部"
    override val filterUnread = "未读"
    override val filterGroups = "群聊"
    override val filterSelfDevices = "我的设备"
    override val e2eeSession = "端到端加密会话"
    override val draftPrefix = "[草稿] "
    override val searchHitsTitle = "搜索结果"
    override val emptyChatsTitle = "暂无局域网会话"
    override val emptyChatsDesc = "前往「设备」发现同行节点，或点击右上角发起群聊 / 手动直连。"
    override val dialogNewTitle = "新建群聊或连接设备"
    override val dialogGroupLabel = "创建加密群聊"
    override val dialogGroupPlaceholder = "输入群聊名称，如 BlinkIM 核心研发"
    override val actionCreateGroup = "创建群聊"
    override val inviteDevices = "邀请设备"
    override val confirmInvite = "确认邀请"
    override val noInviteDevices = "暂无可邀请的在线设备。请确认对方已打开 BlinkIM 并连接同一局域网。"
    override val groupMembersLoadFailed = "无法加载群成员，请重试"
    override val groupSelectionChanged = "所选设备已离线或已在群内，请重新选择"
    override val groupInvited = "已发起群组邀请，群密钥已更新"
    override val groupInviteFailed = "邀请设备失败，请重试"
    override val dialogManualLabel = "手动连接设备（IP:Port 或配对链接）"
    override val actionConnect = "连接"
    override val actionCancel = "取消"
    override val actionClose = "关闭"
    override val conversationActions = "会话操作"
    override val jumpToLatest = "回到最新消息"
    override val actionDeleteConversation = "删除会话"
    override val actionDelete = "删除"
    override val deleteConversationInfo = "将从本机删除此会话及全部聊天记录，无法恢复。其他设备上的记录不受影响。"
    override val toastConversationDeleted = "已删除会话"
    override val toastConversationDeleteFailed = "删除会话失败，请重试"

    override val badgeSelfCluster = "Self 簇加密"
    override val badgeVerified = "已验证"
    override val badgeGroupEpoch = "加密群聊"
    override val hlcDivider = "今天"
    override val loadOlderMessages = "加载更早消息"
    override val emptyChat = "暂无消息，输入文字、推送剪贴板或发送文件开始局域网加密通信。"
    override val fileDedupTag = "局域网秒传"
    override val downloadFile = "下载"
    override val downloadAgain = "重新下载"
    override val downloading = "下载中…"
    override val openFileLocation = "打开文件位置"
    override val openFileShort = "打开"
    override val downloadFailed = "下载失败，请确认发送设备在线后重试"
    override val fileSaved = "文件已保存"
    override val saveFileFailed = "保存失败，请选择可写入的文件夹重试"
    override val openLocationFailed = "无法打开文件夹，请在文件管理器中查看"
    override val previewImage = "查看图片"
    override val zoomIn = "放大"
    override val zoomOut = "缩小"
    override val resetZoom = "重置缩放"
    override val imageUnavailable = "无法加载图片"
    override val clipSnapshot = "剪贴板快照"
    override val clipExpand = "展开全文"
    override val clipCollapse = "收起"
    override val clipMetaLines = "行"
    override val clipMetaChars = "字"
    override val filePreparing = "准备接收…"
    override val filePaused = "已暂停"
    override val fileReadyShort = "已保存"
    override val actionResumeDownload = "继续下载"
    override val fileEtaPrefix = "剩余"
    override val msgDecryptFailed = "暂无法解密（旧密钥或未同步设备密钥）"
    override val actionSyncKeys = "同步密钥"
    override val clipFullBlob = "完整文本"
    override val actionWriteClip = "写入本机剪贴板"
    override val actionWriteClipShort = "写入"
    override val actionCopyMsg = "直接复制"
    override val actionSelectCopy = "选择复制"
    override val selectCopyTitle = "自由选择文本复制"
    override val selectCopyHint = "长按或拖动下方文本即可自由选择并复制任意片段"
    override val actionCopyAll = "复制全部"
    override val actionReply = "回复"
    override val actionRecall = "撤回消息"
    override val replyPrefix = "回复："
    override val composerPlaceholder = "输入加密消息..."
    override val msgRecalled = "消息已撤回"
    override val securitySheetTitle = "端到端加密与会话文件"
    override val e2eeChannelDesc = "消息与剪贴板内容均仅在本机与会话成员间加密传输和保存。"
    override val recentFiles = "近期共享文件"
    override val emptyFiles = "点击左下角附件按钮发送文件，支持加密分片传输。"
    override val chunksSuffix = "片"

    override val devicesTitle = "设备与配对"
    override val devicesSearchPlaceholder = "搜索设备名、IP 或指纹..."
    override val lanDiscovered = "已发现与直连节点"
    override val lanOnlineSuffix = "在线"
    override val spakeWaiting = "等待确认配对码"
    override val spakePinLabel = "一次性配对码"
    override val spakePinPlaceholder = "输入对方 6 位配对码"
    override val actionTrustPeer = "确认已信任"
    override val actionJoinSelf = "设为我的设备"
    override val trustVerified = "已信任"
    override val trustSelf = "Self 簇"
    override val trustUnverified = "未验证"
    override val actionStartPair = "配对"
    override val actionOpenChat = "发起会话"
    override val actionRemoveDevice = "删除设备"
    override val removeDeviceInfo = "将清除本机保存的配对和信任关系，并从本机会话成员中移除此设备。历史消息会保留。设备在线时可能再次被发现。"
    override val toastDeviceRemoved = "已删除设备"
    override val toastDeviceRemoveFailed = "删除设备失败，请重试"
    override val devicesEmptyTitle = "暂未发现局域网内其他节点"
    override val devicesEmptyDesc = "请在同 Wi-Fi 下启动 BlinkIM，或点击右上角输入 IP:Port 手动直连。"
    override val manualConnectTitle = "手动连接设备"
    override val actionQuicConnect = "连接"

    override val clipTitle = "剪贴板中枢"
    override val clipClusterBadge = "Self 簇"
    override val clipSearchPlaceholder = "搜索跨设备剪贴板历史..."
    override val clipFilterAll = "全部"
    override val clipFilterText = "文本/代码"
    override val clipFilterFiles = "文件引用"
    override val clipAutoTitle = "前台自动同步至我的设备"
    override val clipAutoDesc = "小于 2 MB 内容自动同步"
    override val clipFromDevice = "来自设备"
    override val actionPushClip = "立即推送剪贴板"
    override val actionForwardChat = "转发"
    override val clipEmptyTitle = "暂无跨设备剪贴板记录"
    override val clipEmptyDesc = "点击右上角推送按钮，将当前剪贴板加密广播至局域网。"

    override val settingsTitle = "系统设置"
    override val settingsIdentityTitle = "本机设备"
    override val deviceNameLabel = "本机设备名"
    override val saveName = "保存"
    override val resetName = "恢复默认"
    override val nameSaved = "设备名已更新"
    override val invalidName = "请输入 1 至 60 个字符的单行设备名。"
    override val actionCopyFp = "复制指纹"
    override val settingsThemeTitle = "外观与主题色"
    override val settingsThemeDesc = "选择浅色、深色或跟随系统，以及主题色。"
    override val modeLight = "晨雾浅色"
    override val modeDark = "深海石板"
    override val modeSystem = "跟随系统"
    override val settingsLangTitle = "界面语言"
    override val settingsLangDesc = "支持简体中文、English、日本語、한국어 实时切换。"
    override val settingsTransportTitle = "局域网与剪贴板策略"
    override val settingsAutoSync = "自动同步剪贴板至 Self 簇"
    override val settingsAutoSyncDesc = "自动避免跨设备重复同步"
    override val settingsAutoDl = "静默自动下载阈值"
    override val settingsQuicPort = "监听端口"
    override val settingsStorage = "本地加密存储"
    override val settingsStorageCache = "缓存与附件空间"
    override val settingsStorageManaged = "托管缓存"
    override val settingsStorageOrphans = "可清理冗余"
    override val settingsStorageExternal = "已下载文件"
    override val actionCleanCache = "一键清理缓存"
    override val toastCacheCleaned = "已清理缓存，释放"
    override val toastCacheNothing = "暂无可清理的冗余缓存"
    override val actionCancelDownload = "取消下载"
    override val toastDownloadCancelled = "已取消下载"
    override val stateEncryptedOk = "已加密"
    override val mdnsActive = "局域网发现运行中"

    override val accentMist = "雾蓝 Mist"
    override val accentDaiqing = "黛青 Daiqing"
    override val accentDusk = "暮紫 Dusk"
    override val accentTurquoise = "松石 Turquoise"
    override val accentAmber = "琥珀 Amber"
    override val accentGraphite = "石墨 Graphite"

    override val toastClipPushed = "已同步当前系统剪贴板"
    override val toastFileSent = "文件已加密发送"
    override val toastCopied = "已写入本机剪贴板"
    override val toastFpCopied = "已复制本机 Ed25519 指纹"
    override val toastForwarded = "已将剪贴板内容转发到会话"
    override val toastGroupCreated = "已创建加密群聊"
    override val toastPairVerified = "配对验证完成"
    override val toastPairFailed = "配对失败或已过期，请重新配对"
    override val toastPairSubmitted = "已提交配对确认"

    override val notifChannelMessages = "新消息通知"
    override val notifChannelMessagesDesc = "收到来自其他设备的局域网加密消息提醒"
    override val notifPreviewImage = "[图片]"
    override val notifPreviewFile = "[文件]"
    override val notifPreviewClipboard = "[剪贴板]"
    override val notifPreviewFallback = "发来一条新消息"

    override val notifChannelKeepAlive = "后台连接保活"
    override val notifChannelKeepAliveDesc = "开启后台保活时显示的常驻静默通知"
    override val keepAliveNotifTitle = "BlinkIM 正在后台运行"
    override val keepAliveNotifBody = "保持局域网加密连接以实时接收消息"
    override val actionStopKeepAlive = "停止"
    override val settingsKeepAlive = "后台连接保活"
    override val settingsKeepAliveDesc = "显示低干扰常驻通知，降低切到后台后断连概率"
    override val actionPinConversation = "置顶会话"
    override val actionUnpinConversation = "取消置顶"
    override val actionForward = "转发"
    override val dialogForwardTitle = "转发消息到"
    override val dialogShareTitle = "分享到会话"
    override val dialogGroupMembersTitle = "群成员与安全"
    override val actionRemoveMember = "移除"
    override val actionRotateKey = "轮换群密钥"
    override val actionLeaveGroup = "退出群聊"
    override val confirmLeaveGroupInfo = "退出后将删除本机群聊记录与群密钥，并通知其他成员。"
    override val statusTyping = "正在输入..."
    override val searchInChatPlaceholder = "搜索当前会话消息..."
    override val searchNoMatches = "0/0"
    override val toastConversationPinned = "已置顶会话"
    override val toastConversationUnpinned = "已取消置顶"
    override val toastMemberRemoved = "已移除成员并轮换群密钥"
    override val toastGroupLeft = "已退出群聊"
    override val toastKeyRotated = "已轮换群密钥"
    override val toastMessageForwarded = "已转发消息"
    override val toastSharedSent = "已发送分享内容"
    override val badgeSelf = "本机"
    override val actionBack = "返回"
    override val navToolbox = "工具箱"
    override val toolboxTitle = "工具箱"
    override val toolboxCategorySecuritySync = "安全与同步"
    override val toolboxToolQuickDrop = "局域网快传"
    override val toolboxToolTotp = "动态口令"
    override val toolboxToolClipboard = "剪贴板"
    override val toolboxQuickDropDesc = "免进会话直传文件与文件夹，零聊天记录占用"
    override val toolboxQuickDropSummary: (Int) -> String = { n -> if (n <= 0) "暂无在线设备" else "$n 台设备在线" }
    override val toolboxTotpDesc = "端到端加密两步验证，仅在我的设备间同步"
    override val toolboxTotpSummary: (Int) -> String = { n -> if (n <= 0) "点击添加验证器" else "$n 个验证器" }
    override val toolboxClipboardDesc = "Self 簇跨设备剪贴板历史与快捷转发"
    override val toolboxClipboardSummary: (Int, Boolean) -> String = { n, auto ->
        val mode = if (auto) "自动同步开" else "手动推送"
        if (n <= 0) mode else "$mode · $n 条"
    }
    override val toolboxAutoOn = "自动"
    override val qdTitle = "局域网快传"
    override val qdSubtitle = "免进会话直传，不占聊天记录"
    override val qdOnlineDevices = "在线设备"
    override val qdNoOnlineDevices = "暂无在线设备"
    override val qdNoOnlineDesc = "请确保对方设备与本机在同一局域网内并已打开 BlinkIM"
    override val qdSelfBadge = "我的设备"
    override val qdVerifiedBadge = "已验证"
    override val qdUnverifiedBadge = "未配对"
    override val qdPolicyLabel = "接收策略"
    override val qdPolicyAutoSelf = "我的设备自动"
    override val qdPolicyAutoAll = "全部自动"
    override val qdPolicyAlwaysAsk = "每次询问"
    override val qdPickFiles = "选文件"
    override val qdPickPhotos = "选照片"
    override val qdPickFolder = "选文件夹"
    override val qdSelectDeviceFirst = "请先选择一个在线目标设备"
    override val qdIncomingTitle = "收到快传请求"
    override val qdIncomingFrom: (String) -> String = { name -> "来自 $name" }
    override val qdAccept = "接收"
    override val qdDecline = "拒绝"
    override val qdCancel = "取消"
    override val qdClearHistory = "清空"
    override val qdSessionsTitle = "传输记录"
    override val qdSessionsEmpty = "暂无传输记录，选择设备并挑选文件即可开始"
    override val qdSavedToDownloads = "已保存到 Download/BlinkIM"
    override val qdStatusPending = "等待确认"
    override val qdStatusTransferring = "传输中"
    override val qdStatusCompleted = "已完成"
    override val qdStatusDeclined = "已拒绝"
    override val qdStatusCancelled = "已取消"
    override val qdStatusFailed = "失败"
    override val qdDirSending = "发送至"
    override val qdDirReceiving = "接收自"
    override val qdDirSent = "已发送至"
    override val qdDirReceived = "已接收自"
    override val qdSentToast = "已发起局域网快传"
    override val qdReceivedToast: (String) -> String = { name -> "收到来自 $name 的快传请求" }
    override val qdFilesCount: (Int) -> String = { n -> "$n 个文件" }
    override val qdShareViaQuickDrop = "局域网快传（直传，不占聊天存储）"
    override val totpTitle = "动态口令"
    override val totpSearchPlaceholder = "搜索服务名、账号或备注..."
    override val totpScanAdd = "扫码添加"
    override val totpAddManual = "手动输入"
    override val totpEditTitle = "编辑动态口令"
    override val totpDeleteTitle = "删除动态口令"
    override val totpDeleteDesc = "删除后将同步移除所有「我的设备」上的该条目，此操作不可撤销。"
    override val totpEmptyTitle = "还没有动态口令"
    override val totpEmptyDesc = "点击右上角扫描网站二步验证二维码，或手动输入 Base32 密钥。所有条目会在「我的设备」间自动加密同步。"
    override val totpNoMatch = "未找到匹配的动态口令"
    override val totpMaskShow = "显示验证码"
    override val totpMaskHide = "隐藏验证码"
    override val totpCopied = "已复制"
    override val totpToastCopied = "验证码已复制（不会同步到剪贴板）"
    override val totpToastAdded = "已添加动态口令"
    override val totpToastUpdated = "已更新动态口令"
    override val totpToastDeleted = "已删除动态口令"
    override val totpToastSynced = "已向我的设备发起同步"
    override val totpNextPrefix = "下个"
    override val totpPin = "置顶"
    override val totpUnpin = "取消置顶"
    override val totpEdit = "编辑"
    override val totpSave = "保存"
    override val totpSyncTitle = "已同步设备"
    override val totpSyncDesc = "仅在已验证的「我的设备」之间端到端加密双向同步，好友与群聊不可见。"
    override val totpSyncNone = "暂无其他已验证的「我的设备」，前往设备页完成配对后会自动同步。"
    override val totpSyncNow = "立即同步"
    override val totpSyncBadge: (Int) -> String = { n -> if (n <= 0) "仅本机" else "已同步 $n 台" }
    override val totpOnline = "在线"
    override val totpOffline = "离线"
    override val totpFieldIssuer = "服务商 / 网站"
    override val totpFieldIssuerHint = "例如 GitHub、Cloudflare"
    override val totpFieldAccount = "账号 / 邮箱"
    override val totpFieldAccountHint = "例如 alice@example.com"
    override val totpFieldSecret = "密钥（Base32 或 otpauth://）"
    override val totpFieldSecretHint = "输入 Base32 密钥或粘贴 otpauth:// 链接"
    override val totpFieldNote = "备注（可选）"
    override val totpFieldNoteHint = "例如 生产环境"
    override val totpFieldAlgorithm = "算法"
    override val totpFieldDigits = "位数"
    override val totpFieldPeriod = "周期"
    override val totpPreviewTitle = "确认添加动态口令"
    override val totpPreviewSubtitle = "请核对信息并确认实时验证码正常后再保存"
    override val totpDuplicateWarn: (String) -> String = { label -> "已存在相同密钥的条目：$label" }
    override val totpDuplicateReplace = "更新已有条目"
    override val totpDuplicateKeepBoth = "仍然新增"
    override val totpScannerTitle = "扫描动态口令二维码"
    override val totpScannerHint = "将网站二步验证二维码放入框内自动识别"
    override val totpScannerAlbum = "从相册选择"
    override val totpScannerManual = "手动输入密钥"
    override val totpScannerTorch = "手电筒"
    override val totpScannerPermTitle = "需要相机权限"
    override val totpScannerPermDesc = "授予相机权限以扫描二步验证二维码，或直接从相册选图 / 手动输入密钥。"
    override val totpScannerPermGrant = "授予相机权限"
    override val totpScannerNoQr = "未在图片中识别到二维码"
    override val totpScannerMigrationUnsupported = "暂不支持批量迁移二维码（otpauth-migration），请逐条扫描单个账号二维码"
    override val totpScannerHotpUnsupported = "暂不支持计次型 HOTP，仅支持时间型 TOTP 动态口令"
    override val totpScannerInvalidQr = "未识别到有效的 otpauth://totp 二维码"
    override val actionUpgradeSelf = "升级为我的设备"
    override val actionAcceptUpgrade = "同意升级"
    override val actionDeclineUpgrade = "拒绝"
    override val selfUpgradeIncomingTitle = "收到升级为我的设备请求"
    override val selfUpgradeIncomingDesc = "该设备已完成配对。同意后将加入我的设备簇，自动同步剪贴板与 TOTP 动态口令。"
    override val selfUpgradeOutgoingTitle = "等待对方同意升级"
    override val selfUpgradeOutgoingDesc = "已发送升级请求，请在对方设备的「设备」页点击同意（无需 PIN）。"
    override val selfUpgradeBadgeReq = "升级请求"
    override val selfUpgradeBadgeWait = "等待同意"
    override val toastSelfUpgradeSent = "已发送升级请求，等待对方同意"
    override val toastSelfUpgradeDeclined = "升级请求已取消、被拒绝或已过期"
    override val toastSelfUpgradeRequested = "收到升级为我的设备请求"
    override val toastSelfUpgradeSuccess = "已升级为我的设备并加入设备簇"
    override val toastSelfClusterAutoLinked = "已通过 {voucher} 自动关联我的设备 {device}"
    override val toastSelfClusterRevoked = "已同步移出我的设备 {device}（由 {voucher} 操作）"
    override val pairQrShow = "配对二维码"
    override val pairQrScan = "扫码配对"
    override val pairQrTitle = "扫码一键直连配对"
    override val pairQrDesc = "使用另一台 BlinkIM 设备扫描此二维码，无需手动输入 IP 或 6 位配对码即可跨网段直连配对。"
    override val pairQrScanTitle = "扫描设备配对二维码"
    override val pairQrScanHint = "将另一台 BlinkIM 设备的配对二维码放入框内"
    override val pairQrInvalid = "未识别到有效的 BlinkIM 配对二维码"
    override val pairQrAllowSelf = "允许对方加入「我的设备」簇"
    override val pairQrRefresh = "刷新"
    override val pairQrCopyUri = "复制链接"
    override val pairQrUriCopied = "已复制配对链接"
    override val pairQrManualHint = "IP:Port 或粘贴 blinkim://pair..."
    override val pairQrConnected = "已通过配对码直连并完成验证"
    override val totpBackupBtn = "加密备份 / 迁移"
    override val totpBackupTitle = "2FA 加密备份与迁移"
    override val totpBackupTabExport = "导出备份"
    override val totpBackupTabImport = "恢复备份"
    override val totpBackupTabMigrate = "URI / 谷歌迁移"
    override val totpBackupExportDesc = "设置口令，将动态口令加密导出为 .blinkbackup 备份文件。"
    override val totpBackupImportDesc = "输入导出时设置的口令，并选择 .blinkbackup 文件恢复 2FA 保险库（自动去重）。"
    override val totpBackupMigrateDesc = "粘贴 otpauth:// 或 Google Authenticator 的 otpauth-migration:// 链接批量导入，或一键复制导出全部 URI。"
    override val totpBackupPassphrase = "设置/输入备份口令（至少 8 位）"
    override val totpBackupPassphraseConfirm = "再次输入备份口令"
    override val totpBackupIncludeIdentity = "同时打包本机 Ed25519 身份密钥"
    override val totpBackupExportBtn = "导出 .blinkbackup 文件"
    override val totpBackupImportBtn = "选择 .blinkbackup 文件导入"
    override val totpBackupUriPh = "每行一条 otpauth://totp/... 或 otpauth-migration://offline?data=..."
    override val totpBackupUriImportBtn = "批量导入"
    override val totpBackupUriExportBtn = "复制全部 URI"
    override val totpBackupPassphraseMismatch = "两次输入的备份口令不一致"
    override val totpBackupPassphraseShort = "备份口令至少需要 8 个字符"
    override val totpBackupExported = "已导出加密备份文件"
    override val totpBackupImported: (Int, Int, Int) -> String = { imp, dup, inv -> "已导入 $imp 条，跳过重复 $dup 条，无效 $inv 条" }
    override val totpBackupUrisCopied: (Int) -> String = { n -> "已复制 $n 条 otpauth:// 链接到剪贴板" }
    override val totpBackupEmptyExport = "当前没有可导出的动态口令"
}

private object EnUsStrings : BlinkStrings {
    override val navMessages = "Messages"
    override val navDevices = "Devices"
    override val navClipboard = "Clipboard"
    override val navSettings = "Settings"
    override val selfAvatar = "ME"
    override val initLoading = "Initializing E2EE identity & LAN engine..."
    override val initFailed = "BlinkIM Engine Startup Failed"

    override val searchChatsPlaceholder = "Search messages, devices, or clipboard..."
    override val filterAll = "All"
    override val filterUnread = "Unread"
    override val filterGroups = "Groups"
    override val filterSelfDevices = "My Devices"
    override val e2eeSession = "End-to-End Encrypted Chat"
    override val draftPrefix = "[Draft] "
    override val searchHitsTitle = "Search Results"
    override val emptyChatsTitle = "No LAN conversations yet"
    override val emptyChatsDesc = "Open Devices to discover peers or tap top-right to create a group."
    override val dialogNewTitle = "New Group or Connect Device"
    override val dialogGroupLabel = "Create Encrypted Group"
    override val dialogGroupPlaceholder = "Group name, e.g. BlinkIM Core Team"
    override val actionCreateGroup = "Create Group"
    override val inviteDevices = "Invite Devices"
    override val confirmInvite = "Invite"
    override val noInviteDevices = "No online devices to invite. Make sure the other device is running BlinkIM on the same local network."
    override val groupMembersLoadFailed = "Could not load group members. Try again."
    override val groupSelectionChanged = "A selected device went offline or joined the group. Please select again."
    override val groupInvited = "Group invitation started and group key updated."
    override val groupInviteFailed = "Could not invite devices. Try again."
    override val dialogManualLabel = "2. Manual Direct Connect (IP:Port)"
    override val actionConnect = "Connect"
    override val actionCancel = "Cancel"
    override val actionClose = "Close"
    override val conversationActions = "Conversation actions"
    override val jumpToLatest = "Jump to latest"
    override val actionDeleteConversation = "Delete conversation"
    override val actionDelete = "Delete"
    override val deleteConversationInfo = "This permanently deletes the conversation and all its messages from this device. Other devices are unaffected."
    override val toastConversationDeleted = "Conversation deleted"
    override val toastConversationDeleteFailed = "Could not delete the conversation. Try again."

    override val badgeSelfCluster = "Self Cluster E2EE"
    override val badgeVerified = "Verified"
    override val badgeGroupEpoch = "Encrypted Group"
    override val hlcDivider = "Today"
    override val loadOlderMessages = "Load earlier messages"
    override val emptyChat = "No messages yet. Type a message, push clipboard, or attach a file."
    override val fileDedupTag = "Instant LAN Transfer"
    override val downloadFile = "Download"
    override val downloadAgain = "Download again"
    override val downloading = "Downloading…"
    override val openFileLocation = "Open file location"
    override val openFileShort = "Open"
    override val downloadFailed = "Download failed. Check that the sender is online and try again."
    override val fileSaved = "File saved"
    override val saveFileFailed = "Couldn’t save the file. Try a writable folder."
    override val openLocationFailed = "Can’t open the folder. Check your file manager."
    override val previewImage = "View image"
    override val zoomIn = "Zoom in"
    override val zoomOut = "Zoom out"
    override val resetZoom = "Reset zoom"
    override val imageUnavailable = "Image unavailable"
    override val clipSnapshot = "Clipboard Snapshot"
    override val clipExpand = "Show full text"
    override val clipCollapse = "Collapse"
    override val clipMetaLines = "lines"
    override val clipMetaChars = "chars"
    override val filePreparing = "Preparing…"
    override val filePaused = "Paused"
    override val fileReadyShort = "Saved"
    override val actionResumeDownload = "Resume"
    override val fileEtaPrefix = "ETA"
    override val msgDecryptFailed = "Unable to decrypt (older or unsynced key)"
    override val actionSyncKeys = "Sync Keys"
    override val clipFullBlob = "Full text"
    override val actionWriteClip = "Copy to Local Clipboard"
    override val actionWriteClipShort = "Copy"
    override val actionCopyMsg = "Direct Copy"
    override val actionSelectCopy = "Select & Copy"
    override val selectCopyTitle = "Select & Copy Text"
    override val selectCopyHint = "Long-press and drag below to select and copy any part of the text"
    override val actionCopyAll = "Copy All"
    override val actionReply = "Reply"
    override val actionRecall = "Recall"
    override val replyPrefix = "Reply: "
    override val composerPlaceholder = "Encrypted message..."
    override val msgRecalled = "Message recalled"
    override val securitySheetTitle = "E2EE Channel & Shared Files"
    override val e2eeChannelDesc = "Messages and clipboard previews are end-to-end encrypted and stored only on participating devices."
    override val recentFiles = "Recent Shared Files"
    override val emptyFiles = "Attach files to send securely over your local network."
    override val chunksSuffix = "chunks"

    override val devicesTitle = "Devices & Pairing"
    override val devicesSearchPlaceholder = "Search device, IP, or fingerprint..."
    override val lanDiscovered = "Discovered & Direct Peers"
    override val lanOnlineSuffix = "online"
    override val spakeWaiting = "Waiting for pairing code"
    override val spakePinLabel = "One-Time Pairing Code"
    override val spakePinPlaceholder = "Enter peer's 6-digit code"
    override val actionTrustPeer = "Verify & Trust"
    override val actionJoinSelf = "Add to Self Cluster"
    override val trustVerified = "Verified"
    override val trustSelf = "Self Cluster"
    override val trustUnverified = "Unverified"
    override val actionStartPair = "Pair"
    override val actionOpenChat = "Chat"
    override val actionRemoveDevice = "Delete device"
    override val removeDeviceInfo = "This clears pairing and trust and removes the device from local conversation membership. Messages are kept. An online device may be discovered again."
    override val toastDeviceRemoved = "Device deleted"
    override val toastDeviceRemoveFailed = "Could not delete the device. Try again."
    override val devicesEmptyTitle = "No other BlinkIM peers on LAN"
    override val devicesEmptyDesc = "Launch BlinkIM on another device on the same Wi-Fi or connect via IP:Port."
    override val manualConnectTitle = "Manual Connect"
    override val actionQuicConnect = "Connect"

    override val clipTitle = "Clipboard Hub"
    override val clipClusterBadge = "Self Cluster"
    override val clipSearchPlaceholder = "Search clipboard history..."
    override val clipFilterAll = "All"
    override val clipFilterText = "Text & Code"
    override val clipFilterFiles = "File Refs"
    override val clipAutoTitle = "Foreground Auto-Sync"
    override val clipAutoDesc = "Auto-sync items under 2 MB"
    override val clipFromDevice = "From device"
    override val actionPushClip = "Push Clipboard"
    override val actionForwardChat = "Forward"
    override val clipEmptyTitle = "No clipboard snapshots yet"
    override val clipEmptyDesc = "Tap the top-right button to push your current clipboard over LAN."

    override val settingsTitle = "Settings"
    override val settingsIdentityTitle = "This Device"
    override val deviceNameLabel = "Device name"
    override val saveName = "Save"
    override val resetName = "Restore default"
    override val nameSaved = "Device name updated"
    override val invalidName = "Enter a single-line name of 1–60 characters."
    override val actionCopyFp = "Copy Fingerprint"
    override val settingsThemeTitle = "Appearance & Accent"
    override val settingsThemeDesc = "Choose light, dark, or system mode and accent color."
    override val modeLight = "Mist Light"
    override val modeDark = "Night Slate"
    override val modeSystem = "System"
    override val settingsLangTitle = "Language"
    override val settingsLangDesc = "Instant switch across Chinese, English, Japanese, and Korean."
    override val settingsTransportTitle = "LAN & Clipboard Policies"
    override val settingsAutoSync = "Auto-Sync to Self Cluster"
    override val settingsAutoSyncDesc = "Automatically avoids duplicate sync loops"
    override val settingsAutoDl = "Silent Auto-Download Threshold"
    override val settingsQuicPort = "Listen port"
    override val settingsStorage = "Encrypted storage"
    override val settingsStorageCache = "Cache & Attachment Storage"
    override val settingsStorageManaged = "Managed cache"
    override val settingsStorageOrphans = "Reclaimable"
    override val settingsStorageExternal = "Downloaded files"
    override val actionCleanCache = "Clean Cache"
    override val toastCacheCleaned = "Cache cleaned, freed"
    override val toastCacheNothing = "No reclaimable cache to clean"
    override val actionCancelDownload = "Cancel download"
    override val toastDownloadCancelled = "Download cancelled"
    override val stateEncryptedOk = "Encrypted"
    override val mdnsActive = "LAN Discovery Active"

    override val accentMist = "Mist"
    override val accentDaiqing = "Daiqing"
    override val accentDusk = "Dusk"
    override val accentTurquoise = "Turquoise"
    override val accentAmber = "Amber"
    override val accentGraphite = "Graphite"

    override val toastClipPushed = "Synced current system clipboard"
    override val toastFileSent = "File sent securely"
    override val toastCopied = "Copied to local clipboard"
    override val toastFpCopied = "Copied Ed25519 device fingerprint"
    override val toastForwarded = "Forwarded clipboard item to chat"
    override val toastGroupCreated = "Encrypted group created"
    override val toastPairVerified = "Pairing verification complete"
    override val toastPairFailed = "Pairing failed or expired. Start again."
    override val toastPairSubmitted = "Pairing confirmation submitted"

    override val notifChannelMessages = "Messages"
    override val notifChannelMessagesDesc = "Alerts for incoming encrypted messages from other devices"
    override val notifPreviewImage = "[Image]"
    override val notifPreviewFile = "[File]"
    override val notifPreviewClipboard = "[Clipboard]"
    override val notifPreviewFallback = "Sent a new message"

    override val notifChannelKeepAlive = "Background keep-alive"
    override val notifChannelKeepAliveDesc = "Silent ongoing notification while background keep-alive is enabled"
    override val keepAliveNotifTitle = "BlinkIM is running in the background"
    override val keepAliveNotifBody = "Keeping the encrypted LAN link active for new messages"
    override val actionStopKeepAlive = "Stop"
    override val settingsKeepAlive = "Background keep-alive"
    override val settingsKeepAliveDesc = "Show a silent ongoing notification to stay connected in the background"
    override val actionPinConversation = "Pin conversation"
    override val actionUnpinConversation = "Unpin conversation"
    override val actionForward = "Forward"
    override val dialogForwardTitle = "Forward message to"
    override val dialogShareTitle = "Share to conversation"
    override val dialogGroupMembersTitle = "Group members & security"
    override val actionRemoveMember = "Remove"
    override val actionRotateKey = "Rotate group key"
    override val actionLeaveGroup = "Leave group"
    override val confirmLeaveGroupInfo = "Leaving removes local history and the group key on this device and notifies peers."
    override val statusTyping = "Typing..."
    override val searchInChatPlaceholder = "Search in this chat..."
    override val searchNoMatches = "0/0"
    override val toastConversationPinned = "Conversation pinned"
    override val toastConversationUnpinned = "Conversation unpinned"
    override val toastMemberRemoved = "Member removed and key rotated"
    override val toastGroupLeft = "Left group"
    override val toastKeyRotated = "Group key rotated"
    override val toastMessageForwarded = "Message forwarded"
    override val toastSharedSent = "Shared content sent"
    override val badgeSelf = "This device"
    override val actionBack = "Back"
    override val navToolbox = "Toolbox"
    override val toolboxTitle = "Toolbox"
    override val toolboxCategorySecuritySync = "Security & Sync"
    override val toolboxToolQuickDrop = "Quick Drop"
    override val toolboxToolTotp = "Authenticator"
    override val toolboxToolClipboard = "Clipboard"
    override val toolboxQuickDropDesc = "Direct LAN file & folder transfer with zero IM storage"
    override val toolboxQuickDropSummary: (Int) -> String = { n ->
        when {
            n <= 0 -> "No online devices"
            n == 1 -> "1 device online"
            else -> "$n devices online"
        }
    }
    override val toolboxTotpDesc = "E2EE 2FA codes synced across My Devices"
    override val toolboxTotpSummary: (Int) -> String = { n ->
        when {
            n <= 0 -> "Tap to add codes"
            n == 1 -> "1 account"
            else -> "$n accounts"
        }
    }
    override val toolboxClipboardDesc = "Cross-device clipboard history in Self Cluster"
    override val toolboxClipboardSummary: (Int, Boolean) -> String = { n, auto ->
        val mode = if (auto) "Auto-sync on" else "Manual push"
        if (n <= 0) mode else "$mode · $n"
    }
    override val toolboxAutoOn = "Auto"
    override val qdTitle = "Quick Drop"
    override val qdSubtitle = "Direct LAN file & folder transfer without IM storage overhead"
    override val qdOnlineDevices = "Online Devices"
    override val qdNoOnlineDevices = "No online devices"
    override val qdNoOnlineDesc = "Make sure the peer is on the same LAN with BlinkIM open"
    override val qdSelfBadge = "My Device"
    override val qdVerifiedBadge = "Verified"
    override val qdUnverifiedBadge = "Unpaired"
    override val qdPolicyLabel = "Receive Policy"
    override val qdPolicyAutoSelf = "Auto My Devices"
    override val qdPolicyAutoAll = "Auto All"
    override val qdPolicyAlwaysAsk = "Always Ask"
    override val qdPickFiles = "Files"
    override val qdPickPhotos = "Photos"
    override val qdPickFolder = "Folder"
    override val qdSelectDeviceFirst = "Select an online target device first"
    override val qdIncomingTitle = "Incoming Quick Drop"
    override val qdIncomingFrom: (String) -> String = { name -> "From $name" }
    override val qdAccept = "Accept"
    override val qdDecline = "Decline"
    override val qdCancel = "Cancel"
    override val qdClearHistory = "Clear"
    override val qdSessionsTitle = "Transfers"
    override val qdSessionsEmpty = "No transfers yet. Pick a device and choose files to send."
    override val qdSavedToDownloads = "Saved to Download/BlinkIM"
    override val qdStatusPending = "Waiting"
    override val qdStatusTransferring = "Transferring"
    override val qdStatusCompleted = "Completed"
    override val qdStatusDeclined = "Declined"
    override val qdStatusCancelled = "Cancelled"
    override val qdStatusFailed = "Failed"
    override val qdDirSending = "Sending to"
    override val qdDirReceiving = "Receiving from"
    override val qdDirSent = "Sent to"
    override val qdDirReceived = "Received from"
    override val qdSentToast = "Quick Drop started"
    override val qdReceivedToast: (String) -> String = { name -> "Incoming Quick Drop from $name" }
    override val qdFilesCount: (Int) -> String = { n -> "$n files" }
    override val qdShareViaQuickDrop = "Quick Drop (Direct, zero IM storage)"
    override val totpTitle = "Authenticator"
    override val totpSearchPlaceholder = "Search issuer, account, or note..."
    override val totpScanAdd = "Scan QR"
    override val totpAddManual = "Enter manually"
    override val totpEditTitle = "Edit account"
    override val totpDeleteTitle = "Delete account"
    override val totpDeleteDesc = "Deleting removes this entry from all of your My Devices. This cannot be undone."
    override val totpEmptyTitle = "No authenticator codes yet"
    override val totpEmptyDesc = "Tap Scan QR to capture a 2FA code or enter a Base32 secret manually. Entries auto-sync across your My Devices."
    override val totpNoMatch = "No matching entries"
    override val totpMaskShow = "Show codes"
    override val totpMaskHide = "Hide codes"
    override val totpCopied = "Copied"
    override val totpToastCopied = "Code copied (excluded from clipboard sync)"
    override val totpToastAdded = "Authenticator entry added"
    override val totpToastUpdated = "Authenticator entry updated"
    override val totpToastDeleted = "Authenticator entry deleted"
    override val totpToastSynced = "Sync requested across My Devices"
    override val totpNextPrefix = "Next"
    override val totpPin = "Pin"
    override val totpUnpin = "Unpin"
    override val totpEdit = "Edit"
    override val totpSave = "Save"
    override val totpSyncTitle = "Synced Devices"
    override val totpSyncDesc = "Automatically synced end-to-end only across verified My Devices. Hidden from friends and groups."
    override val totpSyncNone = "No other verified My Devices yet. Pair your own devices in the Devices tab to sync automatically."
    override val totpSyncNow = "Sync now"
    override val totpSyncBadge: (Int) -> String = { n -> if (n <= 0) "This device" else "Synced · $n" }
    override val totpOnline = "Online"
    override val totpOffline = "Offline"
    override val totpFieldIssuer = "Issuer / Service"
    override val totpFieldIssuerHint = "e.g. GitHub, Cloudflare"
    override val totpFieldAccount = "Account / Email"
    override val totpFieldAccountHint = "e.g. alice@example.com"
    override val totpFieldSecret = "Secret (Base32 or otpauth://)"
    override val totpFieldSecretHint = "Enter Base32 secret or paste otpauth:// URI"
    override val totpFieldNote = "Note (optional)"
    override val totpFieldNoteHint = "e.g. Production"
    override val totpFieldAlgorithm = "Algorithm"
    override val totpFieldDigits = "Digits"
    override val totpFieldPeriod = "Period"
    override val totpPreviewTitle = "Confirm new account"
    override val totpPreviewSubtitle = "Verify the details and live code before saving"
    override val totpDuplicateWarn: (String) -> String = { label -> "An entry with the same secret already exists: $label" }
    override val totpDuplicateReplace = "Update existing"
    override val totpDuplicateKeepBoth = "Add anyway"
    override val totpScannerTitle = "Scan 2FA QR Code"
    override val totpScannerHint = "Align the authenticator QR code inside the frame"
    override val totpScannerAlbum = "From gallery"
    override val totpScannerManual = "Manual entry"
    override val totpScannerTorch = "Flashlight"
    override val totpScannerPermTitle = "Camera permission needed"
    override val totpScannerPermDesc = "Allow camera access to scan 2FA QR codes, or pick an image from your gallery / enter the secret manually."
    override val totpScannerPermGrant = "Grant camera access"
    override val totpScannerNoQr = "No QR code detected in the selected image"
    override val totpScannerMigrationUnsupported = "Batch migration QR codes (otpauth-migration) are not supported yet. Scan individual account QR codes."
    override val totpScannerHotpUnsupported = "Counter-based HOTP tokens are not supported yet. Only time-based TOTP is supported."
    override val totpScannerInvalidQr = "Not a valid otpauth://totp QR code"
    override val actionUpgradeSelf = "Make My Device"
    override val actionAcceptUpgrade = "Accept"
    override val actionDeclineUpgrade = "Decline"
    override val selfUpgradeIncomingTitle = "Upgrade to My Device request"
    override val selfUpgradeIncomingDesc = "This device is already paired. Accepting adds it to your Self Cluster for automatic clipboard and TOTP sync."
    override val selfUpgradeOutgoingTitle = "Waiting for approval"
    override val selfUpgradeOutgoingDesc = "Upgrade request sent. Tap Accept on the Devices page of the other device (no PIN needed)."
    override val selfUpgradeBadgeReq = "Upgrade Request"
    override val selfUpgradeBadgeWait = "Pending"
    override val toastSelfUpgradeSent = "Upgrade request sent; waiting for approval"
    override val toastSelfUpgradeDeclined = "Upgrade request was canceled, declined, or expired"
    override val toastSelfUpgradeRequested = "Upgrade to My Device request received"
    override val toastSelfUpgradeSuccess = "Upgraded to My Device (Self Cluster)"
    override val toastSelfClusterAutoLinked = "Auto-linked My Device {device} via {voucher}"
    override val toastSelfClusterRevoked = "Removed My Device {device} (by {voucher})"
    override val pairQrShow = "Pairing QR"
    override val pairQrScan = "Scan to Pair"
    override val pairQrTitle = "One-Tap QR Pairing"
    override val pairQrDesc = "Scan this QR code from another BlinkIM device to connect directly and pair without typing an IP or 6-digit PIN."
    override val pairQrScanTitle = "Scan Pairing QR Code"
    override val pairQrScanHint = "Align the BlinkIM pairing QR code inside the frame"
    override val pairQrInvalid = "Not a valid BlinkIM pairing QR code"
    override val pairQrAllowSelf = "Allow joining My Devices (Self Cluster)"
    override val pairQrRefresh = "Refresh"
    override val pairQrCopyUri = "Copy Link"
    override val pairQrUriCopied = "Pairing link copied"
    override val pairQrManualHint = "IP:Port or paste blinkim://pair..."
    override val pairQrConnected = "Connected and verified via pairing QR"
    override val totpBackupBtn = "Backup / Migrate"
    override val totpBackupTitle = "2FA Encrypted Backup & Migration"
    override val totpBackupTabExport = "Export"
    override val totpBackupTabImport = "Restore"
    override val totpBackupTabMigrate = "URI / Google"
    override val totpBackupExportDesc = "Protect your authenticator codes with a passphrase and export to a .blinkbackup file."
    override val totpBackupImportDesc = "Enter your passphrase and pick a .blinkbackup file to restore entries (duplicates skipped)."
    override val totpBackupMigrateDesc = "Paste otpauth:// or Google Authenticator otpauth-migration:// URIs to batch import, or copy all exported URIs."
    override val totpBackupPassphrase = "Backup passphrase (min 8 chars)"
    override val totpBackupPassphraseConfirm = "Confirm backup passphrase"
    override val totpBackupIncludeIdentity = "Also include device Ed25519 identity key"
    override val totpBackupExportBtn = "Export .blinkbackup File"
    override val totpBackupImportBtn = "Choose .blinkbackup to Restore"
    override val totpBackupUriPh = "One otpauth://totp/... or otpauth-migration://offline?data=... per line"
    override val totpBackupUriImportBtn = "Batch Import"
    override val totpBackupUriExportBtn = "Copy All URIs"
    override val totpBackupPassphraseMismatch = "Passphrases do not match"
    override val totpBackupPassphraseShort = "Passphrase must be at least 8 characters"
    override val totpBackupExported = "Encrypted backup exported"
    override val totpBackupImported: (Int, Int, Int) -> String = { imp, dup, inv -> "Imported $imp, skipped $dup duplicates, $inv invalid" }
    override val totpBackupUrisCopied: (Int) -> String = { n -> "Copied $n otpauth:// URIs to clipboard" }
    override val totpBackupEmptyExport = "No authenticator entries to export"
}

private object JaJpStrings : BlinkStrings {
    override val navMessages = "メッセージ"
    override val navDevices = "デバイス"
    override val navClipboard = "クリップボード"
    override val navSettings = "設定"
    override val selfAvatar = "自分"
    override val initLoading = "暗号化 ID と LAN エンジンを初期化中..."
    override val initFailed = "BlinkIM エンジンの起動に失敗しました"

    override val searchChatsPlaceholder = "メッセージ・端末・クリップボードを検索..."
    override val filterAll = "すべて"
    override val filterUnread = "未読"
    override val filterGroups = "グループ"
    override val filterSelfDevices = "自分の端末"
    override val e2eeSession = "エンドツーエンド暗号化チャット"
    override val draftPrefix = "[下書き] "
    override val searchHitsTitle = "SQLite FTS5 検索結果"
    override val emptyChatsTitle = "LAN 会話はまだありません"
    override val emptyChatsDesc = "「デバイス」で端末を検出するか、右上からグループ作成・手動接続できます。"
    override val dialogNewTitle = "新規グループ / 手動 QUIC 接続"
    override val dialogGroupLabel = "1. 暗号化グループを作成（Epoch 鍵ローテーション）"
    override val dialogGroupPlaceholder = "グループ名（例：BlinkIM コア開発）"
    override val actionCreateGroup = "グループ作成"
    override val inviteDevices = "デバイスを招待"
    override val confirmInvite = "招待する"
    override val noInviteDevices = "招待できるオンラインのデバイスがありません。相手が同じネットワークで BlinkIM を開いているか確認してください。"
    override val groupMembersLoadFailed = "グループメンバーを読み込めませんでした。もう一度お試しください。"
    override val groupSelectionChanged = "選択したデバイスがオフラインになったか、すでに参加しています。選び直してください。"
    override val groupInvited = "招待を開始し、グループ鍵を更新しました。"
    override val groupInviteFailed = "デバイスを招待できませんでした。もう一度お試しください。"
    override val dialogManualLabel = "2. 手動直接接続 (IP:Port)"
    override val actionConnect = "接続"
    override val actionCancel = "キャンセル"
    override val actionClose = "閉じる"
    override val conversationActions = "会話メニュー"
    override val jumpToLatest = "最新のメッセージへ"
    override val actionDeleteConversation = "会話を削除"
    override val actionDelete = "削除"
    override val deleteConversationInfo = "この端末から会話とすべてのメッセージを削除します。元に戻せません。他の端末の履歴には影響しません。"
    override val toastConversationDeleted = "会話を削除しました"
    override val toastConversationDeleteFailed = "会話を削除できませんでした。もう一度お試しください。"

    override val badgeSelfCluster = "Self クラスター暗号化"
    override val badgeVerified = "Noise_IK 検証済み"
    override val badgeGroupEpoch = "グループ暗号化"
    override val hlcDivider = "今日 · HLC 因果同期済み"
    override val loadOlderMessages = "以前のメッセージを読み込む"
    override val emptyChat = "メッセージはまだありません。入力・クリップボード送信・ファイル添付で開始できます。"
    override val fileDedupTag = "BLAKE3 LAN 高速転送"
    override val downloadFile = "ダウンロード"
    override val downloadAgain = "再ダウンロード"
    override val downloading = "ダウンロード中…"
    override val openFileLocation = "保存先を開く"
    override val openFileShort = "開く"
    override val downloadFailed = "ダウンロードできません。送信元がオンラインか確認して再試行してください。"
    override val fileSaved = "ファイルを保存しました"
    override val saveFileFailed = "保存できません。書き込み可能なフォルダを選択してください。"
    override val openLocationFailed = "フォルダを開けません。ファイル管理アプリで確認してください。"
    override val previewImage = "画像を表示"
    override val zoomIn = "拡大"
    override val zoomOut = "縮小"
    override val resetZoom = "倍率をリセット"
    override val imageUnavailable = "画像を読み込めません"
    override val clipSnapshot = "クリップボードスナップショット"
    override val clipExpand = "全文を表示"
    override val clipCollapse = "折りたたむ"
    override val clipMetaLines = "行"
    override val clipMetaChars = "文字"
    override val filePreparing = "準備中…"
    override val filePaused = "一時停止"
    override val fileReadyShort = "保存済み"
    override val actionResumeDownload = "再開"
    override val fileEtaPrefix = "残り"
    override val msgDecryptFailed = "復号できません（旧鍵または未同期）"
    override val actionSyncKeys = "鍵を同期"
    override val clipFullBlob = "全文保存"
    override val actionWriteClip = "ローカルにコピー"
    override val actionWriteClipShort = "コピー"
    override val actionCopyMsg = "そのままコピー"
    override val actionSelectCopy = "選択してコピー"
    override val selectCopyTitle = "テキストを選択してコピー"
    override val selectCopyHint = "下のテキストを長押し・ドラッグして任意の範囲を選択コピーできます"
    override val actionCopyAll = "すべてコピー"
    override val actionReply = "返信"
    override val actionRecall = "送信取消"
    override val replyPrefix = "返信: "
    override val composerPlaceholder = "暗号化メッセージを入力..."
    override val msgRecalled = "メッセージは取り消されました"
    override val securitySheetTitle = "E2EE チャネルと共有ファイル"
    override val e2eeChannelDesc = "メッセージ本文とクリップボードのプレビューは端末内で ChaCha20-Poly1305 により暗号化されます。ペアリング状態はデバイス画面で確認できます。"
    override val recentFiles = "最近の共有ファイル"
    override val emptyFiles = "左下の添付ボタンから BLAKE3 分割暗号化転送を行えます。"
    override val chunksSuffix = "チャンク"

    override val devicesTitle = "デバイスとペアリング"
    override val devicesSearchPlaceholder = "端末名・IP・指紋を検索..."
    override val lanDiscovered = "検出・直結端末"
    override val lanOnlineSuffix = "オンライン"
    override val spakeWaiting = "SPAKE2 検証待ち"
    override val spakePinLabel = "ワンタイム SPAKE2 コード"
    override val spakePinPlaceholder = "相手の 6 桁コードを入力"
    override val actionTrustPeer = "一致確認して信頼"
    override val actionJoinSelf = "自分の端末に追加"
    override val trustVerified = "信頼済み"
    override val trustSelf = "Self クラスター"
    override val trustUnverified = "未検証 (TOFU)"
    override val actionStartPair = "ペアリング"
    override val actionOpenChat = "チャット"
    override val actionRemoveDevice = "デバイスを削除"
    override val removeDeviceInfo = "ペアリングと信頼設定を解除し、この端末の会話メンバーから削除します。過去のメッセージは残ります。オンラインの場合は再検出されることがあります。"
    override val toastDeviceRemoved = "デバイスを削除しました"
    override val toastDeviceRemoveFailed = "デバイスを削除できませんでした。もう一度お試しください。"
    override val devicesEmptyTitle = "LAN 内に他のノードが見つかりません"
    override val devicesEmptyDesc = "同じ Wi-Fi で BlinkIM を起動するか、右上から IP:Port で直接接続してください。"
    override val manualConnectTitle = "手動 QUIC 接続 (IP:Port)"
    override val actionQuicConnect = "QUIC 直接接続"

    override val clipTitle = "クリップボードハブ"
    override val clipClusterBadge = "Self クラスター"
    override val clipSearchPlaceholder = "クリップボード履歴を検索..."
    override val clipFilterAll = "すべて"
    override val clipFilterText = "テキスト/コード"
    override val clipFilterFiles = "ファイル参照"
    override val clipAutoTitle = "フォアグラウンド自動同期"
    override val clipAutoDesc = "Self クラスター内で 2 MB 未満を自動同期"
    override val clipFromDevice = "送信元端末"
    override val actionPushClip = "クリップボード送信"
    override val actionForwardChat = "転送"
    override val clipEmptyTitle = "クリップボード履歴はまだありません"
    override val clipEmptyDesc = "右上のボタンから現在のクリップボードを LAN へ送信できます。"

    override val settingsTitle = "システム設定"
    override val settingsIdentityTitle = "端末 ID (Device-as-Identity)"
    override val deviceNameLabel = "端末名"
    override val saveName = "保存"
    override val resetName = "既定に戻す"
    override val nameSaved = "端末名を更新しました"
    override val invalidName = "端末名は改行なしで 1～60 文字にしてください。"
    override val actionCopyFp = "指紋をコピー"
    override val settingsThemeTitle = "外観とアクセント色"
    override val settingsThemeDesc = "70% の低彩度ガラス面と 6 種類の公式アクセント配色。"
    override val modeLight = "朝霧ライト"
    override val modeDark = "深海スレート"
    override val modeSystem = "システム準拠"
    override val settingsLangTitle = "表示言語 (blink-i18n)"
    override val settingsLangDesc = "中国語・英語・日本語・韓国語を即座に切り替えられます。"
    override val settingsTransportTitle = "LAN 転送とクリップボード"
    override val settingsAutoSync = "Self クラスターへ自動同期"
    override val settingsAutoSyncDesc = "16 件の BLAKE3 ループ防止キャッシュ有効"
    override val settingsAutoDl = "自動受信ファイル上限"
    override val settingsQuicPort = "QUIC 待受ポート (mDNS)"
    override val settingsStorage = "ローカル暗号化保存 (SQLite WAL + ChaCha20-Poly1305)"
    override val settingsStorageCache = "キャッシュと添付ファイル容量"
    override val settingsStorageManaged = "管理キャッシュ"
    override val settingsStorageOrphans = "削除可能"
    override val settingsStorageExternal = "ダウンロード済み"
    override val actionCleanCache = "キャッシュを削除"
    override val toastCacheCleaned = "キャッシュを削除しました · 解放"
    override val toastCacheNothing = "削除可能なキャッシュはありません"
    override val actionCancelDownload = "キャンセル"
    override val toastDownloadCancelled = "ダウンロードをキャンセルしました"
    override val stateEncryptedOk = "暗号化正常"
    override val mdnsActive = "mDNS LAN 検出稼働中"

    override val accentMist = "霧藍 Mist"
    override val accentDaiqing = "黛青 Daiqing"
    override val accentDusk = "暮紫 Dusk"
    override val accentTurquoise = "松石 Turquoise"
    override val accentAmber = "琥珀 Amber"
    override val accentGraphite = "石墨 Graphite"

    override val toastClipPushed = "システムクリップボードを同期しました"
    override val toastFileSent = "BLAKE3 分割ストリームでファイルを送信しました"
    override val toastCopied = "クリップボードにコピーしました"
    override val toastFpCopied = "端末の Ed25519 指紋をコピーしました"
    override val toastForwarded = "クリップボード内容をチャットへ転送しました"
    override val toastGroupCreated = "暗号化グループを作成しました"
    override val toastPairVerified = "SPAKE2 ペアリング検証完了"
    override val toastPairFailed = "ペアリングに失敗したか期限が切れました。もう一度お試しください。"
    override val toastPairSubmitted = "ペアリング確認を送信しました"

    override val notifChannelMessages = "新着メッセージ"
    override val notifChannelMessagesDesc = "他のデバイスからの暗号化メッセージ通知"
    override val notifPreviewImage = "[画像]"
    override val notifPreviewFile = "[ファイル]"
    override val notifPreviewClipboard = "[クリップボード]"
    override val notifPreviewFallback = "新しいメッセージが届きました"

    override val notifChannelKeepAlive = "バックグラウンド接続維持"
    override val notifChannelKeepAliveDesc = "バックグラウンド維持が有効な間の静かな常駐通知"
    override val keepAliveNotifTitle = "BlinkIM はバックグラウンドで実行中"
    override val keepAliveNotifBody = "暗号化 LAN 接続を維持してメッセージを受信しています"
    override val actionStopKeepAlive = "停止"
    override val settingsKeepAlive = "バックグラウンド接続維持"
    override val settingsKeepAliveDesc = "静かな常駐通知を表示し、バックグラウンドでの切断を減らします"
    override val actionPinConversation = "ピン留め"
    override val actionUnpinConversation = "ピン留めを解除"
    override val actionForward = "転送"
    override val dialogForwardTitle = "転送先を選択"
    override val dialogShareTitle = "共有先を選択"
    override val dialogGroupMembersTitle = "グループメンバーとセキュリティ"
    override val actionRemoveMember = "削除"
    override val actionRotateKey = "グループ鍵をローテーション"
    override val actionLeaveGroup = "グループを退出"
    override val confirmLeaveGroupInfo = "退出するとこの端末の履歴とグループ鍵が削除され、他のメンバーに通知されます。"
    override val statusTyping = "入力中..."
    override val searchInChatPlaceholder = "このトーク内を検索..."
    override val searchNoMatches = "0/0"
    override val toastConversationPinned = "会話をピン留めしました"
    override val toastConversationUnpinned = "ピン留めを解除しました"
    override val toastMemberRemoved = "メンバーを削除し鍵を更新しました"
    override val toastGroupLeft = "グループを退出しました"
    override val toastKeyRotated = "グループ鍵を更新しました"
    override val toastMessageForwarded = "メッセージを転送しました"
    override val toastSharedSent = "共有内容を送信しました"
    override val badgeSelf = "この端末"
    override val actionBack = "戻る"
    override val navToolbox = "ツール"
    override val toolboxTitle = "ツールボックス"
    override val toolboxCategorySecuritySync = "セキュリティと同期"
    override val toolboxToolQuickDrop = "クイック転送"
    override val toolboxToolTotp = "認証コード"
    override val toolboxToolClipboard = "クリップボード"
    override val toolboxQuickDropDesc = "チャット履歴を残さず LAN 内でファイル・フォルダを直接送信"
    override val toolboxQuickDropSummary: (Int) -> String = { n -> if (n <= 0) "オンラインなし" else "${n} 台オンライン" }
    override val toolboxTotpDesc = "マイデバイス間で暗号化同期する二段階認証"
    override val toolboxTotpSummary: (Int) -> String = { n -> if (n <= 0) "タップして追加" else "${n} 件登録済み" }
    override val toolboxClipboardDesc = "Self クラスター間のクリップボード履歴と転送"
    override val toolboxClipboardSummary: (Int, Boolean) -> String = { n, auto ->
        val mode = if (auto) "自動同期オン" else "手動送信"
        if (n <= 0) mode else "$mode · ${n}件"
    }
    override val toolboxAutoOn = "自動"
    override val qdTitle = "クイック転送"
    override val qdSubtitle = "チャット履歴を残さず LAN 内で直接送信"
    override val qdOnlineDevices = "オンラインデバイス"
    override val qdNoOnlineDevices = "オンラインのデバイスがありません"
    override val qdNoOnlineDesc = "同じ LAN 上で BlinkIM が起動していることを確認してください"
    override val qdSelfBadge = "自分のデバイス"
    override val qdVerifiedBadge = "認証済み"
    override val qdUnverifiedBadge = "未ペアリング"
    override val qdPolicyLabel = "受信ポリシー"
    override val qdPolicyAutoSelf = "自分のみ自動"
    override val qdPolicyAutoAll = "すべて自動"
    override val qdPolicyAlwaysAsk = "毎回確認"
    override val qdPickFiles = "ファイル"
    override val qdPickPhotos = "写真"
    override val qdPickFolder = "フォルダ"
    override val qdSelectDeviceFirst = "送信先のオンラインデバイスを選択してください"
    override val qdIncomingTitle = "クイック転送を受信"
    override val qdIncomingFrom: (String) -> String = { name -> "$name から" }
    override val qdAccept = "受信"
    override val qdDecline = "拒否"
    override val qdCancel = "キャンセル"
    override val qdClearHistory = "クリア"
    override val qdSessionsTitle = "転送履歴"
    override val qdSessionsEmpty = "転送履歴はまだありません"
    override val qdSavedToDownloads = "Download/BlinkIM に保存済み"
    override val qdStatusPending = "確認待ち"
    override val qdStatusTransferring = "転送中"
    override val qdStatusCompleted = "完了"
    override val qdStatusDeclined = "拒否済み"
    override val qdStatusCancelled = "キャンセル済み"
    override val qdStatusFailed = "失敗"
    override val qdDirSending = "送信先"
    override val qdDirReceiving = "受信元"
    override val qdDirSent = "送信済み"
    override val qdDirReceived = "受信済み"
    override val qdSentToast = "クイック転送を開始しました"
    override val qdReceivedToast: (String) -> String = { name -> "$name からファイルが届きました" }
    override val qdFilesCount: (Int) -> String = { n -> "${n} 件のファイル" }
    override val qdShareViaQuickDrop = "クイック転送（直接送信・履歴なし）"
    override val totpTitle = "認証コード"
    override val totpSearchPlaceholder = "サービス名・アカウント・メモを検索..."
    override val totpScanAdd = "QR スキャン"
    override val totpAddManual = "手動入力"
    override val totpEditTitle = "項目を編集"
    override val totpDeleteTitle = "項目を削除"
    override val totpDeleteDesc = "削除するとすべてのマイデバイスからも削除されます。元に戻せません。"
    override val totpEmptyTitle = "認証コードがまだありません"
    override val totpEmptyDesc = "右上のボタンで QR コードをスキャンするか、Base32 キーを手動入力してください。マイデバイス間で自動同期されます。"
    override val totpNoMatch = "一致する項目がありません"
    override val totpMaskShow = "コードを表示"
    override val totpMaskHide = "コードを隠す"
    override val totpCopied = "コピー済み"
    override val totpToastCopied = "コピーしました（クリップボード同期から除外）"
    override val totpToastAdded = "認証コードを追加しました"
    override val totpToastUpdated = "認証コードを更新しました"
    override val totpToastDeleted = "認証コードを削除しました"
    override val totpToastSynced = "マイデバイスへ同期を要求しました"
    override val totpNextPrefix = "次"
    override val totpPin = "ピン留め"
    override val totpUnpin = "ピン解除"
    override val totpEdit = "編集"
    override val totpSave = "保存"
    override val totpSyncTitle = "同期デバイス"
    override val totpSyncDesc = "認証済みのマイデバイス間のみで E2EE 双方向同期されます。"
    override val totpSyncNone = "他のマイデバイスがまだありません。デバイスタブでペアリングしてください。"
    override val totpSyncNow = "今すぐ同期"
    override val totpSyncBadge: (Int) -> String = { n -> if (n <= 0) "この端末のみ" else "同期 $n 台" }
    override val totpOnline = "オンライン"
    override val totpOffline = "オフライン"
    override val totpFieldIssuer = "サービス名"
    override val totpFieldIssuerHint = "例: GitHub, Cloudflare"
    override val totpFieldAccount = "アカウント / メール"
    override val totpFieldAccountHint = "例: alice@example.com"
    override val totpFieldSecret = "シークレット（Base32 / otpauth://）"
    override val totpFieldSecretHint = "Base32 キーを入力または otpauth:// を貼り付け"
    override val totpFieldNote = "メモ（任意）"
    override val totpFieldNoteHint = "例: 本番環境"
    override val totpFieldAlgorithm = "アルゴリズム"
    override val totpFieldDigits = "桁数"
    override val totpFieldPeriod = "周期"
    override val totpPreviewTitle = "認証コードを追加"
    override val totpPreviewSubtitle = "内容とリアルタイムコードを確認して保存してください"
    override val totpDuplicateWarn: (String) -> String = { label -> "同じキーの項目が既にあります: $label" }
    override val totpDuplicateReplace = "既存を更新"
    override val totpDuplicateKeepBoth = "新規追加"
    override val totpScannerTitle = "QR コードをスキャン"
    override val totpScannerHint = "二段階認証の QR コードを枠内に合わせてください"
    override val totpScannerAlbum = "アルバムから選択"
    override val totpScannerManual = "キーを手動入力"
    override val totpScannerTorch = "ライト"
    override val totpScannerPermTitle = "カメラ権限が必要です"
    override val totpScannerPermDesc = "QR スキャンのためカメラを許可するか、画像選択・手動入力をご利用ください。"
    override val totpScannerPermGrant = "カメラを許可"
    override val totpScannerNoQr = "画像から QR コードを検出できませんでした"
    override val totpScannerMigrationUnsupported = "一括移行 QR（otpauth-migration）は未対応です。個別の QR をスキャンしてください。"
    override val totpScannerHotpUnsupported = "カウンタ型 HOTP は未対応です。TOTP のみ対応しています。"
    override val totpScannerInvalidQr = "有効な otpauth://totp QR コードではありません"
    override val actionUpgradeSelf = "自分のデバイスに昇格"
    override val actionAcceptUpgrade = "承認する"
    override val actionDeclineUpgrade = "拒否"
    override val selfUpgradeIncomingTitle = "自分のデバイスへの昇格リクエスト"
    override val selfUpgradeIncomingDesc = "このデバイスはペアリング済みです。承認すると Self クラスターに追加され、クリップボードと TOTP が自動同期されます。"
    override val selfUpgradeOutgoingTitle = "相手の承認待ち"
    override val selfUpgradeOutgoingDesc = "昇格リクエストを送信しました。相手のデバイス画面で「承認する」を押してください（PIN 不要）。"
    override val selfUpgradeBadgeReq = "昇格リクエスト"
    override val selfUpgradeBadgeWait = "承認待ち"
    override val toastSelfUpgradeSent = "昇格リクエストを送信しました。承認を待っています"
    override val toastSelfUpgradeDeclined = "昇格リクエストはキャンセル・拒否または期限切れになりました"
    override val toastSelfUpgradeRequested = "自分のデバイスへの昇格リクエストが届きました"
    override val toastSelfUpgradeSuccess = "自分のデバイス（Self クラスター）に昇格しました"
    override val toastSelfClusterAutoLinked = "{voucher} 経由で自分のデバイス {device} を自動連携しました"
    override val toastSelfClusterRevoked = "自分のデバイス {device} を同期削除しました（{voucher} による操作）"
    override val pairQrShow = "ペアリング QR"
    override val pairQrScan = "QR でペアリング"
    override val pairQrTitle = "ワンタップ QR ペアリング"
    override val pairQrDesc = "別の BlinkIM 端末でこの QR をスキャンすると、IP や 6 桁コードを入力せずに直接接続・ペアリングできます。"
    override val pairQrScanTitle = "ペアリング QR をスキャン"
    override val pairQrScanHint = "相手の BlinkIM ペアリング QR を枠内に合わせてください"
    override val pairQrInvalid = "有効な BlinkIM ペアリング QR ではありません"
    override val pairQrAllowSelf = "マイデバイス（Self クラスター）への参加を許可"
    override val pairQrRefresh = "更新"
    override val pairQrCopyUri = "リンクをコピー"
    override val pairQrUriCopied = "ペアリングリンクをコピーしました"
    override val pairQrManualHint = "IP:Port または blinkim://pair..."
    override val pairQrConnected = "ペアリング QR で直接接続・検証しました"
    override val totpBackupBtn = "暗号化バックアップ / 移行"
    override val totpBackupTitle = "2FA 暗号化バックアップと移行"
    override val totpBackupTabExport = "書き出し"
    override val totpBackupTabImport = "復元"
    override val totpBackupTabMigrate = "URI / Google 移行"
    override val totpBackupExportDesc = "Argon2id + XChaCha20-Poly1305 で暗号化した .blinkbackup ファイルを書き出します。"
    override val totpBackupImportDesc = "パスフレーズを入力し、.blinkbackup ファイルを選択して復元します（重複はスキップ）。"
    override val totpBackupMigrateDesc = "otpauth:// または Google Authenticator の otpauth-migration:// を貼り付けて一括インポート、または全 URI をコピーします。"
    override val totpBackupPassphrase = "バックアップパスフレーズ（8 文字以上）"
    override val totpBackupPassphraseConfirm = "パスフレーズを再入力"
    override val totpBackupIncludeIdentity = "端末の Ed25519 ID 鍵も含める"
    override val totpBackupExportBtn = ".blinkbackup を書き出す"
    override val totpBackupImportBtn = ".blinkbackup を選択して復元"
    override val totpBackupUriPh = "1 行に 1 つ otpauth://totp/... または otpauth-migration://offline?data=..."
    override val totpBackupUriImportBtn = "一括インポート"
    override val totpBackupUriExportBtn = "全 URI をコピー"
    override val totpBackupPassphraseMismatch = "パスフレーズが一致しません"
    override val totpBackupPassphraseShort = "パスフレーズは 8 文字以上にしてください"
    override val totpBackupExported = "暗号化バックアップを書き出しました"
    override val totpBackupImported: (Int, Int, Int) -> String = { imp, dup, inv -> "${imp} 件インポート、重複 ${dup} 件、無効 ${inv} 件" }
    override val totpBackupUrisCopied: (Int) -> String = { n -> "${n} 件の otpauth:// URI をコピーしました" }
    override val totpBackupEmptyExport = "エクスポートする認証コードがありません"
}

private object KoKrStrings : BlinkStrings {
    override val navMessages = "메시지"
    override val navDevices = "기기"
    override val navClipboard = "클립보드"
    override val navSettings = "설정"
    override val selfAvatar = "나"
    override val initLoading = "암호화 신원 및 LAN 엔진 초기화 중..."
    override val initFailed = "BlinkIM 엔진 시작 실패"

    override val searchChatsPlaceholder = "메시지, 기기, 클립보드 검색..."
    override val filterAll = "전체"
    override val filterUnread = "안 읽음"
    override val filterGroups = "그룹"
    override val filterSelfDevices = "내 기기"
    override val e2eeSession = "종단간 암호화 대화"
    override val draftPrefix = "[초안] "
    override val searchHitsTitle = "SQLite FTS5 검색 결과"
    override val emptyChatsTitle = "LAN 대화가 아직 없습니다"
    override val emptyChatsDesc = "'기기' 탭에서 피어를 찾거나 우측 상단에서 그룹 생성/직접 연결을 시작하세요."
    override val dialogNewTitle = "새 그룹 / 수동 QUIC 연결"
    override val dialogGroupLabel = "1. 암호화 그룹 생성 (Epoch 키 순환)"
    override val dialogGroupPlaceholder = "그룹 이름 (예: BlinkIM 코어 팀)"
    override val actionCreateGroup = "그룹 만들기"
    override val inviteDevices = "기기 초대"
    override val confirmInvite = "초대하기"
    override val noInviteDevices = "초대할 온라인 기기가 없습니다. 상대 기기가 같은 로컬 네트워크에서 BlinkIM을 실행 중인지 확인하세요."
    override val groupMembersLoadFailed = "그룹 멤버를 불러오지 못했습니다. 다시 시도하세요."
    override val groupSelectionChanged = "선택한 기기가 오프라인이거나 이미 참여 중입니다. 다시 선택하세요."
    override val groupInvited = "그룹 초대를 시작하고 그룹 키를 갱신했습니다."
    override val groupInviteFailed = "기기 초대에 실패했습니다. 다시 시도하세요."
    override val dialogManualLabel = "2. 수동 직접 연결 (IP:Port)"
    override val actionConnect = "연결"
    override val actionCancel = "취소"
    override val actionClose = "닫기"
    override val conversationActions = "대화 메뉴"
    override val jumpToLatest = "최신 메시지로 이동"
    override val actionDeleteConversation = "대화 삭제"
    override val actionDelete = "삭제"
    override val deleteConversationInfo = "이 기기에서 대화와 모든 메시지를 영구 삭제합니다. 다른 기기의 기록에는 영향을 주지 않습니다."
    override val toastConversationDeleted = "대화를 삭제했습니다"
    override val toastConversationDeleteFailed = "대화를 삭제하지 못했습니다. 다시 시도하세요."

    override val badgeSelfCluster = "Self 클러스터 암호화"
    override val badgeVerified = "Noise_IK 검증됨"
    override val badgeGroupEpoch = "그룹 암호화"
    override val hlcDivider = "오늘 · HLC 인과 동기화 정렬됨"
    override val loadOlderMessages = "이전 메시지 불러오기"
    override val emptyChat = "메시지가 없습니다. 텍스트 입력, 클립보드 전송 또는 파일 첨부로 시작하세요."
    override val fileDedupTag = "BLAKE3 LAN 고속 전송"
    override val downloadFile = "다운로드"
    override val downloadAgain = "다시 다운로드"
    override val downloading = "다운로드 중…"
    override val openFileLocation = "파일 위치 열기"
    override val openFileShort = "열기"
    override val downloadFailed = "다운로드에 실패했습니다. 보낸 기기가 온라인인지 확인한 후 다시 시도하세요."
    override val fileSaved = "파일을 저장했습니다"
    override val saveFileFailed = "저장할 수 없습니다. 쓰기 가능한 폴더를 선택하세요."
    override val openLocationFailed = "폴더를 열 수 없습니다. 파일 관리자에서 확인하세요."
    override val previewImage = "이미지 보기"
    override val zoomIn = "확대"
    override val zoomOut = "축소"
    override val resetZoom = "배율 초기화"
    override val imageUnavailable = "이미지를 불러올 수 없습니다"
    override val clipSnapshot = "클립보드 스냅샷"
    override val clipExpand = "전체 보기"
    override val clipCollapse = "접기"
    override val clipMetaLines = "줄"
    override val clipMetaChars = "자"
    override val filePreparing = "준비 중…"
    override val filePaused = "일시정지됨"
    override val fileReadyShort = "저장됨"
    override val actionResumeDownload = "이어받기"
    override val fileEtaPrefix = "남음"
    override val msgDecryptFailed = "복호화할 수 없음 (이전/미동기화 키)"
    override val actionSyncKeys = "키 동기화"
    override val clipFullBlob = "전체 텍스트"
    override val actionWriteClip = "로컬 클립보드에 복사"
    override val actionWriteClipShort = "복사"
    override val actionCopyMsg = "바로 복사"
    override val actionSelectCopy = "선택 복사"
    override val selectCopyTitle = "텍스트 선택 복사"
    override val selectCopyHint = "아래 텍스트를 길게 눌러 원하는 부분만 자유롭게 선택 복사하세요"
    override val actionCopyAll = "전체 복사"
    override val actionReply = "답장"
    override val actionRecall = "전송 취소"
    override val replyPrefix = "답장: "
    override val composerPlaceholder = "암호화 메시지 입력..."
    override val msgRecalled = "메시지 전송이 취소되었습니다"
    override val securitySheetTitle = "E2EE 채널 및 공유 파일"
    override val e2eeChannelDesc = "메시지 본문과 클립보드 미리보기는 기기에서 ChaCha20-Poly1305로 암호화됩니다. 페어링 상태는 기기 화면에서 확인하세요."
    override val recentFiles = "최근 공유 파일"
    override val emptyFiles = "좌측 하단 첨부 버튼으로 BLAKE3 분할 암호화 전송을 시작할 수 있습니다."
    override val chunksSuffix = "청크"

    override val devicesTitle = "기기 및 페어링"
    override val devicesSearchPlaceholder = "기기 이름, IP 또는 지문 검색..."
    override val lanDiscovered = "검색 및 직접 연결 노드"
    override val lanOnlineSuffix = "온라인"
    override val spakeWaiting = "SPAKE2 검증 대기 중"
    override val spakePinLabel = "일회용 SPAKE2 코드"
    override val spakePinPlaceholder = "상대방 6자리 코드 입력"
    override val actionTrustPeer = "일치 확인 및 신뢰"
    override val actionJoinSelf = "내 기기로 추가"
    override val trustVerified = "신뢰됨"
    override val trustSelf = "Self 클러스터"
    override val trustUnverified = "미검증 (TOFU)"
    override val actionStartPair = "페어링"
    override val actionOpenChat = "대화 열기"
    override val actionRemoveDevice = "기기 삭제"
    override val removeDeviceInfo = "페어링 및 신뢰 설정을 지우고 이 기기의 대화 참여자 목록에서 해당 기기를 삭제합니다. 이전 메시지는 유지됩니다. 온라인 기기는 다시 검색될 수 있습니다."
    override val toastDeviceRemoved = "기기를 삭제했습니다"
    override val toastDeviceRemoveFailed = "기기를 삭제하지 못했습니다. 다시 시도하세요."
    override val devicesEmptyTitle = "LAN에서 다른 노드를 찾지 못했습니다"
    override val devicesEmptyDesc = "같은 Wi-Fi에서 BlinkIM을 실행하거나 우측 상단에서 IP:Port로 연결하세요."
    override val manualConnectTitle = "수동 QUIC 연결 (IP:Port)"
    override val actionQuicConnect = "QUIC 직접 연결"

    override val clipTitle = "클립보드 허브"
    override val clipClusterBadge = "Self 클러스터"
    override val clipSearchPlaceholder = "클립보드 기록 검색..."
    override val clipFilterAll = "전체"
    override val clipFilterText = "텍스트/코드"
    override val clipFilterFiles = "파일 참조"
    override val clipAutoTitle = "포그라운드 자동 동기화"
    override val clipAutoDesc = "Self 클러스터 내 2 MB 미만 자동 동기화"
    override val clipFromDevice = "발신 기기"
    override val actionPushClip = "클립보드 전송"
    override val actionForwardChat = "전달"
    override val clipEmptyTitle = "클립보드 기록이 없습니다"
    override val clipEmptyDesc = "우측 상단 버튼으로 현재 클립보드를 LAN에 동기화하세요."

    override val settingsTitle = "시스템 설정"
    override val settingsIdentityTitle = "기기 신원 (Device-as-Identity)"
    override val deviceNameLabel = "기기 이름"
    override val saveName = "저장"
    override val resetName = "기본값 복원"
    override val nameSaved = "기기 이름이 변경되었습니다"
    override val invalidName = "기기 이름은 한 줄로 1~60자 이내로 입력하세요."
    override val actionCopyFp = "지문 복사"
    override val settingsThemeTitle = "외관 및 테마 색상"
    override val settingsThemeDesc = "70% 뉴트럴 글래스 표면과 6종의 공식 저채도 팔레트."
    override val modeLight = "안개 라이트"
    override val modeDark = "심해 슬레이트"
    override val modeSystem = "시스템 설정"
    override val settingsLangTitle = "표시 언어 (blink-i18n)"
    override val settingsLangDesc = "중국어, 영어, 일본어, 한국어를 즉시 전환할 수 있습니다."
    override val settingsTransportTitle = "LAN 전송 및 클립보드"
    override val settingsAutoSync = "Self 클러스터 자동 동기화"
    override val settingsAutoSyncDesc = "16개 BLAKE3 루프 방지 캐시 활성"
    override val settingsAutoDl = "자동 수신 파일 크기 제한"
    override val settingsQuicPort = "QUIC 수신 포트 (mDNS)"
    override val settingsStorage = "로컬 암호화 저장소 (SQLite WAL + ChaCha20-Poly1305)"
    override val settingsStorageCache = "캐시 및 첨부 파일 저장공간"
    override val settingsStorageManaged = "관리 캐시"
    override val settingsStorageOrphans = "정리 가능"
    override val settingsStorageExternal = "다운로드된 파일"
    override val actionCleanCache = "캐시 정리"
    override val toastCacheCleaned = "캐시 정리 완료, 확보됨"
    override val toastCacheNothing = "정리할 캐시가 없습니다"
    override val actionCancelDownload = "다운로드 취소"
    override val toastDownloadCancelled = "다운로드가 취소되었습니다"
    override val stateEncryptedOk = "암호화 정상"
    override val mdnsActive = "mDNS LAN 검색 활성"

    override val accentMist = "안개 블루 Mist"
    override val accentDaiqing = "대청 Daiqing"
    override val accentDusk = "황혼 퍼플 Dusk"
    override val accentTurquoise = "청록 Turquoise"
    override val accentAmber = "호박 Amber"
    override val accentGraphite = "그래파이트 Graphite"

    override val toastClipPushed = "현재 시스템 클립보드를 동기화했습니다"
    override val toastFileSent = "BLAKE3 분할 스트림으로 파일을 전송했습니다"
    override val toastCopied = "로컬 클립보드에 복사했습니다"
    override val toastFpCopied = "기기 Ed25519 지문을 복사했습니다"
    override val toastForwarded = "클립보드 내용을 대화로 전달했습니다"
    override val toastGroupCreated = "암호화 그룹을 생성했습니다"
    override val toastPairVerified = "SPAKE2 기기 검증 완료"
    override val toastPairFailed = "페어링에 실패했거나 만료되었습니다. 다시 시도하세요."
    override val toastPairSubmitted = "페어링 확인이 제출되었습니다"

    override val notifChannelMessages = "새 메시지"
    override val notifChannelMessagesDesc = "다른 기기에서 수신한 암호화 메시지 알림"
    override val notifPreviewImage = "[이미지]"
    override val notifPreviewFile = "[파일]"
    override val notifPreviewClipboard = "[클립보드]"
    override val notifPreviewFallback = "새 메시지를 보냈습니다"

    override val notifChannelKeepAlive = "백그라운드 연결 유지"
    override val notifChannelKeepAliveDesc = "백그라운드 연결 유지가 켜져 있을 때 표시되는 무음 상단 알림"
    override val keepAliveNotifTitle = "BlinkIM이 백그라운드에서 실행 중"
    override val keepAliveNotifBody = "새 메시지를 받기 위해 암호화된 LAN 연결을 유지합니다"
    override val actionStopKeepAlive = "중지"
    override val settingsKeepAlive = "백그라운드 연결 유지"
    override val settingsKeepAliveDesc = "무음 상단 알림을 표시해 백그라운드에서 연결 끊김을 줄입니다"
    override val actionPinConversation = "대화 고정"
    override val actionUnpinConversation = "고정 해제"
    override val actionForward = "전달"
    override val dialogForwardTitle = "전달할 대화 선택"
    override val dialogShareTitle = "공유할 대화 선택"
    override val dialogGroupMembersTitle = "그룹 멤버 및 보안"
    override val actionRemoveMember = "제거"
    override val actionRotateKey = "그룹 키 회전"
    override val actionLeaveGroup = "그룹 나가기"
    override val confirmLeaveGroupInfo = "나가면 이 기기의 기록과 그룹 키가 삭제되고 다른 멤버에게 알립니다."
    override val statusTyping = "입력 중..."
    override val searchInChatPlaceholder = "대화 내용 검색..."
    override val searchNoMatches = "0/0"
    override val toastConversationPinned = "대화를 고정했습니다"
    override val toastConversationUnpinned = "고정을 해제했습니다"
    override val toastMemberRemoved = "멤버를 제거하고 키를 회전했습니다"
    override val toastGroupLeft = "그룹에서 나갔습니다"
    override val toastKeyRotated = "그룹 키를 회전했습니다"
    override val toastMessageForwarded = "메시지를 전달했습니다"
    override val toastSharedSent = "공유 항목을 보냈습니다"
    override val badgeSelf = "이 기기"
    override val actionBack = "뒤로"
    override val navToolbox = "도구함"
    override val toolboxTitle = "도구함"
    override val toolboxCategorySecuritySync = "보안 및 동기화"
    override val toolboxToolQuickDrop = "퀵 드롭"
    override val toolboxToolTotp = "인증 코드"
    override val toolboxToolClipboard = "클립보드"
    override val toolboxQuickDropDesc = "채팅 기록 없이 LAN에서 파일과 폴더를 직접 전송"
    override val toolboxQuickDropSummary: (Int) -> String = { n -> if (n <= 0) "온라인 기기 없음" else "${n}대 온라인" }
    override val toolboxTotpDesc = "내 기기 간 암호화 동기화 2단계 인증"
    override val toolboxTotpSummary: (Int) -> String = { n -> if (n <= 0) "탭하여 추가" else "${n}개 등록됨" }
    override val toolboxClipboardDesc = "Self 클러스터 기기 간 클립보드 기록 및 전달"
    override val toolboxClipboardSummary: (Int, Boolean) -> String = { n, auto ->
        val mode = if (auto) "자동 동기화 켜짐" else "수동 전송"
        if (n <= 0) mode else "$mode · ${n}개"
    }
    override val toolboxAutoOn = "자동"
    override val qdTitle = "퀵 드롭"
    override val qdSubtitle = "채팅 기록 없이 LAN에서 파일과 폴더를 직접 전송"
    override val qdOnlineDevices = "온라인 기기"
    override val qdNoOnlineDevices = "온라인 기기가 없습니다"
    override val qdNoOnlineDesc = "상대 기기가 같은 LAN에서 BlinkIM을 실행 중인지 확인하세요"
    override val qdSelfBadge = "내 기기"
    override val qdVerifiedBadge = "인증됨"
    override val qdUnverifiedBadge = "미연결"
    override val qdPolicyLabel = "수신 정책"
    override val qdPolicyAutoSelf = "내 기기 자동"
    override val qdPolicyAutoAll = "모두 자동"
    override val qdPolicyAlwaysAsk = "매번 확인"
    override val qdPickFiles = "파일"
    override val qdPickPhotos = "사진"
    override val qdPickFolder = "폴더"
    override val qdSelectDeviceFirst = "먼저 온라인 대상 기기를 선택하세요"
    override val qdIncomingTitle = "퀵 드롭 요청 수신"
    override val qdIncomingFrom: (String) -> String = { name -> "보낸 기기: $name" }
    override val qdAccept = "수락"
    override val qdDecline = "거절"
    override val qdCancel = "취소"
    override val qdClearHistory = "지우기"
    override val qdSessionsTitle = "전송 기록"
    override val qdSessionsEmpty = "아직 전송 기록이 없습니다"
    override val qdSavedToDownloads = "Download/BlinkIM에 저장됨"
    override val qdStatusPending = "대기 중"
    override val qdStatusTransferring = "전송 중"
    override val qdStatusCompleted = "완료됨"
    override val qdStatusDeclined = "거절됨"
    override val qdStatusCancelled = "취소됨"
    override val qdStatusFailed = "실패"
    override val qdDirSending = "보내는 대상"
    override val qdDirReceiving = "받는 대상"
    override val qdDirSent = "전송 완료"
    override val qdDirReceived = "수신 완료"
    override val qdSentToast = "퀵 드롭 전송을 시작했습니다"
    override val qdReceivedToast: (String) -> String = { name -> "${name}에서 퀵 드롭 요청이 도착했습니다" }
    override val qdFilesCount: (Int) -> String = { n -> "파일 ${n}개" }
    override val qdShareViaQuickDrop = "퀵 드롭 (직접 전송, 채팅 용량 0)"
    override val totpTitle = "인증 코드"
    override val totpSearchPlaceholder = "서비스, 계정 또는 메모 검색..."
    override val totpScanAdd = "QR 스캔"
    override val totpAddManual = "직접 입력"
    override val totpEditTitle = "항목 편집"
    override val totpDeleteTitle = "항목 삭제"
    override val totpDeleteDesc = "삭제하면 모든 내 기기에서도 함께 제거됩니다. 되돌릴 수 없습니다."
    override val totpEmptyTitle = "등록된 인증 코드가 없습니다"
    override val totpEmptyDesc = "오른쪽 상단에서 QR 코드를 스캔하거나 Base32 키를 직접 입력하세요. 내 기기 간 자동으로 암호화 동기화됩니다."
    override val totpNoMatch = "일치하는 항목이 없습니다"
    override val totpMaskShow = "코드 표시"
    override val totpMaskHide = "코드 숨기기"
    override val totpCopied = "복사됨"
    override val totpToastCopied = "복사되었습니다 (클립보드 동기화 제외)"
    override val totpToastAdded = "인증 코드가 추가되었습니다"
    override val totpToastUpdated = "인증 코드가 업데이트되었습니다"
    override val totpToastDeleted = "인증 코드가 삭제되었습니다"
    override val totpToastSynced = "내 기기에 동기화를 요청했습니다"
    override val totpNextPrefix = "다음"
    override val totpPin = "고정"
    override val totpUnpin = "고정 해제"
    override val totpEdit = "편집"
    override val totpSave = "저장"
    override val totpSyncTitle = "동기화된 기기"
    override val totpSyncDesc = "인증된 내 기기 간에만 종단간 암호화로 자동 양방향 동기화됩니다."
    override val totpSyncNone = "다른 인증된 내 기기가 없습니다. 기기 탭에서 페어링하세요."
    override val totpSyncNow = "지금 동기화"
    override val totpSyncBadge: (Int) -> String = { n -> if (n <= 0) "이 기기만" else "동기화 ${n}대" }
    override val totpOnline = "온라인"
    override val totpOffline = "오프라인"
    override val totpFieldIssuer = "서비스 / 발급자"
    override val totpFieldIssuerHint = "예: GitHub, Cloudflare"
    override val totpFieldAccount = "계정 / 이메일"
    override val totpFieldAccountHint = "예: alice@example.com"
    override val totpFieldSecret = "시크릿 (Base32 / otpauth://)"
    override val totpFieldSecretHint = "Base32 키 입력 또는 otpauth:// 붙여넣기"
    override val totpFieldNote = "메모 (선택)"
    override val totpFieldNoteHint = "예: 운영 환경"
    override val totpFieldAlgorithm = "알고리즘"
    override val totpFieldDigits = "자릿수"
    override val totpFieldPeriod = "주기"
    override val totpPreviewTitle = "인증 코드 추가 확인"
    override val totpPreviewSubtitle = "정보와 실시간 코드를 확인한 후 저장하세요"
    override val totpDuplicateWarn: (String) -> String = { label -> "동일한 키의 항목이 이미 있습니다: $label" }
    override val totpDuplicateReplace = "기존 항목 업데이트"
    override val totpDuplicateKeepBoth = "새로 추가"
    override val totpScannerTitle = "2FA QR 코드 스캔"
    override val totpScannerHint = "인증 QR 코드를 프레임 안에 맞춰 주세요"
    override val totpScannerAlbum = "앨범에서 선택"
    override val totpScannerManual = "키 직접 입력"
    override val totpScannerTorch = "손전등"
    override val totpScannerPermTitle = "카메라 권한 필요"
    override val totpScannerPermDesc = "QR 코드를 스캔하려면 카메라 권한을 허용하거나 앨범 선택 / 직접 입력을 사용하세요."
    override val totpScannerPermGrant = "카메라 권한 허용"
    override val totpScannerNoQr = "선택한 이미지에서 QR 코드를 찾지 못했습니다"
    override val totpScannerMigrationUnsupported = "일괄 마이그레이션 QR(otpauth-migration)은 아직 지원하지 않습니다."
    override val totpScannerHotpUnsupported = "카운터 기반 HOTP는 지원하지 않습니다. TOTP만 지원됩니다."
    override val totpScannerInvalidQr = "유효한 otpauth://totp QR 코드가 아닙니다"
    override val actionUpgradeSelf = "내 기기로 승격"
    override val actionAcceptUpgrade = "수락"
    override val actionDeclineUpgrade = "거절"
    override val selfUpgradeIncomingTitle = "내 기기로 승격 요청"
    override val selfUpgradeIncomingDesc = "이미 페어링된 기기입니다. 수락하면 Self 클러스터에 추가되어 클립보드와 TOTP가 자동 동기화됩니다."
    override val selfUpgradeOutgoingTitle = "상대 기기 승인 대기 중"
    override val selfUpgradeOutgoingDesc = "승격 요청을 보냈습니다. 상대 기기의 기기 화면에서 수락을 눌러 주세요(PIN 불필요)."
    override val selfUpgradeBadgeReq = "승격 요청"
    override val selfUpgradeBadgeWait = "대기 중"
    override val toastSelfUpgradeSent = "승격 요청을 보냈습니다. 승인을 기다리는 중입니다"
    override val toastSelfUpgradeDeclined = "승격 요청이 취소·거절되었거나 만료되었습니다"
    override val toastSelfUpgradeRequested = "내 기기 승격 요청이 도착했습니다"
    override val toastSelfUpgradeSuccess = "내 기기(Self 클러스터)로 승격되었습니다"
    override val toastSelfClusterAutoLinked = "{voucher}을(를) 통해 내 기기 {device}이(가) 자동 연결되었습니다"
    override val toastSelfClusterRevoked = "내 기기 {device}이(가) 동기화 제거되었습니다 ({voucher}에서 실행)"
    override val pairQrShow = "페어링 QR"
    override val pairQrScan = "QR 스캔 페어링"
    override val pairQrTitle = "원탭 QR 페어링"
    override val pairQrDesc = "다른 BlinkIM 기기에서 이 QR 코드를 스캔하면 IP나 6자리 코드 입력 없이 바로 연결·페어링됩니다."
    override val pairQrScanTitle = "페어링 QR 코드 스캔"
    override val pairQrScanHint = "상대 BlinkIM 기기의 페어링 QR 코드를 프레임 안에 맞춰 주세요"
    override val pairQrInvalid = "유효한 BlinkIM 페어링 QR 코드가 아닙니다"
    override val pairQrAllowSelf = "내 기기(Self 클러스터) 참여 허용"
    override val pairQrRefresh = "새로고침"
    override val pairQrCopyUri = "링크 복사"
    override val pairQrUriCopied = "페어링 링크를 복사했습니다"
    override val pairQrManualHint = "IP:Port 또는 blinkim://pair..."
    override val pairQrConnected = "페어링 QR로 직접 연결 및 검증 완료"
    override val totpBackupBtn = "암호화 백업 / 마이그레이션"
    override val totpBackupTitle = "2FA 암호화 백업 및 마이그레이션"
    override val totpBackupTabExport = "백업 내보내기"
    override val totpBackupTabImport = "백업 복원"
    override val totpBackupTabMigrate = "URI / Google 이동"
    override val totpBackupExportDesc = "Argon2id + XChaCha20-Poly1305로 암호화된 .blinkbackup 파일을 내보냅니다."
    override val totpBackupImportDesc = "비밀번호를 입력하고 .blinkbackup 파일을 선택하여 복원합니다 (중복 자동 건너뜀)."
    override val totpBackupMigrateDesc = "otpauth:// 또는 Google Authenticator otpauth-migration:// 링크를 붙여넣어 일괄 가져오거나 전체 URI를 복사합니다."
    override val totpBackupPassphrase = "백업 비밀번호 (최소 8자)"
    override val totpBackupPassphraseConfirm = "백업 비밀번호 확인"
    override val totpBackupIncludeIdentity = "기기 Ed25519 신원 키 함께 포함"
    override val totpBackupExportBtn = ".blinkbackup 파일 내보내기"
    override val totpBackupImportBtn = ".blinkbackup 파일 선택하여 복원"
    override val totpBackupUriPh = "한 줄에 하나씩 otpauth://totp/... 또는 otpauth-migration://offline?data=..."
    override val totpBackupUriImportBtn = "일괄 가져오기"
    override val totpBackupUriExportBtn = "전체 URI 복사"
    override val totpBackupPassphraseMismatch = "비밀번호가 일치하지 않습니다"
    override val totpBackupPassphraseShort = "비밀번호는 최소 8자 이상이어야 합니다"
    override val totpBackupExported = "암호화 백업 파일을 내보냈습니다"
    override val totpBackupImported: (Int, Int, Int) -> String = { imp, dup, inv -> "${imp}건 가져옴, 중복 ${dup}건, 무효 ${inv}건" }
    override val totpBackupUrisCopied: (Int) -> String = { n -> "otpauth:// URI ${n}건을 클립보드에 복사했습니다" }
    override val totpBackupEmptyExport = "내보낼 인증 코드가 없습니다"
}

val LocalBlinkStrings = staticCompositionLocalOf { blinkStringsFor(BlinkLocale.ZH_CN) }
