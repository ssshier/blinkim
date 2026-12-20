import SwiftUI

public enum BlinkLocale: String, CaseIterable, Identifiable {
    case zhCN = "zh-CN"
    case enUS = "en-US"
    case jaJP = "ja-JP"
    case koKR = "ko-KR"

    public var id: String { rawValue }

    public var nativeName: String {
        switch self {
        case .zhCN: return "简体中文"
        case .enUS: return "English"
        case .jaJP: return "日本語"
        case .koKR: return "한국어"
        }
    }

    public var shortCode: String {
        switch self {
        case .zhCN: return "中"
        case .enUS: return "EN"
        case .jaJP: return "日"
        case .koKR: return "한"
        }
    }
}

public struct BlinkStrings {
    public let locale: BlinkLocale
    public let selfAvatar: String
    public let tabMessages: String
    public let tabDevices: String
    public let tabToolbox: String
    public let tabSettings: String

    // Common
    public let actionCancel: String
    public let actionConfirm: String
    public let actionSave: String
    public let actionReset: String
    public let actionDelete: String
    public let actionCopy: String
    public let actionClose: String
    public let actionRefresh: String
    public let actionForward: String
    public let copiedToast: String

    // Chats
    public let chatTitle: String
    public let chatSearchPlaceholder: String
    public let filterAll: String
    public let filterUnread: String
    public let filterGroups: String
    public let filterMyDevices: String
    public let emptyChats: String
    public let newGroupTitle: String
    public let groupNamePlaceholder: String
    public let manualConnectTitle: String
    public let manualConnectPlaceholder: String
    public let manualConnectAction: String
    public let messagePlaceholder: String
    public let sendAction: String
    public let replyAction: String
    public let recallAction: String
    public let recalledText: String
    public let typingLabel: String
    public let pinnedLabel: String
    public let pinAction: String
    public let unpinAction: String
    public let deleteConversation: String
    public let downloadAction: String
    public let cancelDownloadAction: String
    public let sendPhotoAction: String
    public let sendFileAction: String
    public let pushClipboardAction: String

    // Devices
    public let devicesTitle: String
    public let devicesSearchPlaceholder: String
    public let onlineSuffix: String
    public let scanQrPair: String
    public let showQrPair: String
    public let discoveredHeader: String
    public let noDevicesTitle: String
    public let noDevicesDesc: String
    public let trustSelf: String
    public let trustVerified: String
    public let trustUnverified: String
    public let openChat: String
    public let startPair: String
    public let upgradeSelf: String
    public let joinSelf: String
    public let acceptUpgrade: String
    public let declineUpgrade: String
    public let removeDevice: String
    public let pairingPinLabel: String
    public let pairingEnterPin: String
    public let pairingConfirmTrust: String
    public let pairingQrTitle: String
    public let pairingQrAllowSelf: String

    // Toolbox
    public let toolboxTitle: String
    public let toolboxCategorySecuritySync: String
    public let toolQuickDropTitle: String
    public let toolQuickDropDesc: String
    public let toolTotpTitle: String
    public let toolTotpDesc: String
    public let toolClipboardTitle: String
    public let toolClipboardDesc: String
    public let noOnlineLabel: String

    // Quick Drop
    public let qdTitle: String
    public let qdSubtitle: String
    public let qdOnlineDevices: String
    public let qdNoOnlineTitle: String
    public let qdNoOnlineDesc: String
    public let qdPickFiles: String
    public let qdPickPhotos: String
    public let qdPickFolder: String
    public let qdPolicyLabel: String
    public let qdPolicyAutoSelf: String
    public let qdPolicyAutoAll: String
    public let qdPolicyAlwaysAsk: String
    public let qdSessionsTitle: String
    public let qdSessionsEmpty: String
    public let qdClearHistory: String
    public let qdIncomingTitle: String
    public let qdAccept: String
    public let qdDecline: String
    public let qdDirSending: String
    public let qdDirReceiving: String
    public let qdDirSent: String
    public let qdDirReceived: String
    public let qdStatusPending: String
    public let qdStatusTransferring: String
    public let qdStatusCompleted: String
    public let qdStatusDeclined: String
    public let qdStatusCancelled: String
    public let qdStatusFailed: String
    public let qdSavedHint: String

    // TOTP
    public let totpTitle: String
    public let totpSearchPlaceholder: String
    public let totpEmptyTitle: String
    public let totpEmptyDesc: String
    public let totpAddScan: String
    public let totpAddManual: String
    public let totpIssuerLabel: String
    public let totpAccountLabel: String
    public let totpSecretLabel: String
    public let totpNoteLabel: String
    public let totpExportBackup: String
    public let totpImportBackup: String
    public let totpPassphraseLabel: String
    public let totpSyncNow: String
    public let totpDeleteTitle: String

    // Clipboard
    public let clipTitle: String
    public let clipSearchPlaceholder: String
    public let clipFilterAll: String
    public let clipFilterText: String
    public let clipFilterFiles: String
    public let clipAutoSyncTitle: String
    public let clipAutoSyncDesc: String
    public let clipEmpty: String
    public let clipCopyLocal: String
    public let clipSnapshot: String
    public let clipExpand: String
    public let clipCollapse: String
    public let clipMetaLines: String
    public let clipMetaChars: String
    public let filePreparing: String
    public let filePaused: String
    public let fileReadyShort: String
    public let actionResumeDownload: String
    public let fileEtaPrefix: String
    public let actionOpenFile: String
    public let msgDecryptFailed: String
    public let actionSyncKeys: String
    public let clipFullBlob: String
    public let forwardToChatTitle: String

    // Settings
    public let settingsTitle: String
    public let settingsThisDevice: String
    public let settingsDeviceName: String
    public let settingsCopyFingerprint: String
    public let settingsAppearanceTitle: String
    public let settingsAppearanceDesc: String
    public let modeLight: String
    public let modeDark: String
    public let modeSystem: String
    public let settingsLangTitle: String
    public let settingsLangDesc: String
    public let settingsTransportTitle: String
    public let settingsListenPort: String
    public let settingsStorage: String
    public let settingsEncryptedOk: String
    public let settingsCacheTitle: String
    public let settingsCleanCache: String

    public func accentName(_ accent: BlinkAccent) -> String {
        switch locale {
        case .zhCN:
            switch accent {
            case .mist: return "雾蓝"
            case .daiqing: return "黛青"
            case .dusk: return "暮紫"
            case .turquoise: return "松石"
            case .amber: return "琥珀"
            case .graphite: return "石墨"
            }
        case .enUS:
            switch accent {
            case .mist: return "Mist"
            case .daiqing: return "Indigo"
            case .dusk: return "Dusk"
            case .turquoise: return "Teal"
            case .amber: return "Amber"
            case .graphite: return "Graphite"
            }
        case .jaJP:
            switch accent {
            case .mist: return "ミスト"
            case .daiqing: return "藍青"
            case .dusk: return "ダスク"
            case .turquoise: return "ターコイズ"
            case .amber: return "アンバー"
            case .graphite: return "グラファイト"
            }
        case .koKR:
            switch accent {
            case .mist: return "미스트"
            case .daiqing: return "남청"
            case .dusk: return "더스크"
            case .turquoise: return "터콰이즈"
            case .amber: return "앰버"
            case .graphite: return "그래파이트"
            }
        }
    }

    public static func forLocale(_ locale: BlinkLocale) -> BlinkStrings {
        switch locale {
        case .zhCN:
            return BlinkStrings(
                locale: locale,
                selfAvatar: "我",
                tabMessages: "消息", tabDevices: "设备", tabToolbox: "工具箱", tabSettings: "设置",
                actionCancel: "取消", actionConfirm: "确认", actionSave: "保存", actionReset: "恢复默认",
                actionDelete: "删除", actionCopy: "复制", actionClose: "关闭", actionRefresh: "刷新",
                actionForward: "转发", copiedToast: "已复制",
                chatTitle: "消息", chatSearchPlaceholder: "搜索消息、设备或剪贴板…",
                filterAll: "全部", filterUnread: "未读", filterGroups: "群聊", filterMyDevices: "我的设备",
                emptyChats: "暂无会话", newGroupTitle: "新建群聊", groupNamePlaceholder: "群聊名称",
                manualConnectTitle: "手动 QUIC 直连", manualConnectPlaceholder: "例如 192.168.1.10:4433",
                manualConnectAction: "直连", messagePlaceholder: "输入端到端加密消息…", sendAction: "发送",
                replyAction: "回复", recallAction: "撤回", recalledText: "消息已撤回",
                typingLabel: "对方正在输入…", pinnedLabel: "置顶", pinAction: "置顶", unpinAction: "取消置顶",
                deleteConversation: "删除会话", downloadAction: "下载", cancelDownloadAction: "取消下载",
                sendPhotoAction: "发送照片", sendFileAction: "发送文件", pushClipboardAction: "发送剪贴板",
                devicesTitle: "设备与配对", devicesSearchPlaceholder: "搜索设备名、IP 或指纹…",
                onlineSuffix: "在线", scanQrPair: "扫码配对", showQrPair: "配对二维码",
                discoveredHeader: "已发现与直连节点", noDevicesTitle: "暂未发现局域网内其他节点",
                noDevicesDesc: "请在同一 Wi-Fi 下启动 BlinkIM，或点击右上角输入 IP:Port 手动直连。",
                trustSelf: "Self 簇", trustVerified: "已验证", trustUnverified: "未配对",
                openChat: "发起会话", startPair: "配对", upgradeSelf: "升为 Self 簇",
                joinSelf: "加入 Self 簇", acceptUpgrade: "同意升级", declineUpgrade: "拒绝",
                removeDevice: "移除设备", pairingPinLabel: "配对 PIN 码", pairingEnterPin: "输入 6 位配对码",
                pairingConfirmTrust: "信任对方", pairingQrTitle: "扫码配对", pairingQrAllowSelf: "允许加入 Self 簇",
                toolboxTitle: "工具箱", toolboxCategorySecuritySync: "安全与同步",
                toolQuickDropTitle: "局域网快传", toolQuickDropDesc: "免进会话直传文件与文件夹，零聊天记录占用",
                toolTotpTitle: "动态口令", toolTotpDesc: "端到端加密两步验证，仅在我的设备间同步",
                toolClipboardTitle: "剪贴板", toolClipboardDesc: "Self 簇跨设备剪贴板历史与快捷转发",
                noOnlineLabel: "暂无在线设备",
                qdTitle: "局域网快传", qdSubtitle: "免进会话直传，不占聊天记录",
                qdOnlineDevices: "在线设备", qdNoOnlineTitle: "暂无在线设备",
                qdNoOnlineDesc: "请确保对方设备与本机在同一局域网内并已打开 BlinkIM",
                qdPickFiles: "选文件", qdPickPhotos: "选照片", qdPickFolder: "选文件夹",
                qdPolicyLabel: "接收策略", qdPolicyAutoSelf: "我的设备自动", qdPolicyAutoAll: "全部自动", qdPolicyAlwaysAsk: "每次询问",
                qdSessionsTitle: "传输记录", qdSessionsEmpty: "暂无传输记录，选择设备并挑选文件即可开始",
                qdClearHistory: "清空", qdIncomingTitle: "收到快传请求", qdAccept: "接收", qdDecline: "拒绝",
                qdDirSending: "发送至", qdDirReceiving: "接收自", qdDirSent: "已发送至", qdDirReceived: "已接收自",
                qdStatusPending: "等待确认", qdStatusTransferring: "传输中", qdStatusCompleted: "已完成",
                qdStatusDeclined: "已拒绝", qdStatusCancelled: "已取消", qdStatusFailed: "失败",
                qdSavedHint: "已保存至“文件 / BlinkIM”",
                totpTitle: "动态口令", totpSearchPlaceholder: "搜索发行方或账号…",
                totpEmptyTitle: "暂无验证器", totpEmptyDesc: "扫码或手动添加 2FA 密钥，仅在 Self 簇内加密同步",
                totpAddScan: "扫码添加", totpAddManual: "手动录入",
                totpIssuerLabel: "发行方", totpAccountLabel: "账号", totpSecretLabel: "Base32 密钥", totpNoteLabel: "备注（可选）",
                totpExportBackup: "导出加密备份", totpImportBackup: "导入备份", totpPassphraseLabel: "备份口令",
                totpSyncNow: "立即同步", totpDeleteTitle: "删除此验证器？",
                clipTitle: "剪贴板", clipSearchPlaceholder: "搜索剪贴板历史…",
                clipFilterAll: "全部", clipFilterText: "文本与代码", clipFilterFiles: "文件引用",
                clipAutoSyncTitle: "前台自动同步", clipAutoSyncDesc: "仅在 Self 簇设备间防回环静默同步",
                clipEmpty: "暂无剪贴板历史", clipCopyLocal: "复制到本机剪贴板",
                clipSnapshot: "剪贴板快照", clipExpand: "展开全文", clipCollapse: "收起",
                clipMetaLines: "行", clipMetaChars: "字",
                filePreparing: "准备接收…", filePaused: "已暂停", fileReadyShort: "已保存",
                actionResumeDownload: "继续下载", fileEtaPrefix: "剩余", actionOpenFile: "打开",
                msgDecryptFailed: "暂无法解密（旧密钥或未同步设备密钥）", actionSyncKeys: "同步密钥",
                clipFullBlob: "完整文本", forwardToChatTitle: "转发到会话",
                settingsTitle: "系统设置", settingsThisDevice: "本机设备", settingsDeviceName: "本机设备名",
                settingsCopyFingerprint: "复制指纹", settingsAppearanceTitle: "外观与主题色",
                settingsAppearanceDesc: "选择浅色、深色或跟随系统，以及主题色。",
                modeLight: "晨雾浅色", modeDark: "深海石板", modeSystem: "跟随系统",
                settingsLangTitle: "界面语言", settingsLangDesc: "支持简体中文、English、日本語、한국어 实时切换。",
                settingsTransportTitle: "局域网与存储策略", settingsListenPort: "监听端口",
                settingsStorage: "本地加密存储", settingsEncryptedOk: "已加密",
                settingsCacheTitle: "缓存与附件空间", settingsCleanCache: "一键清理缓存"
            )
        case .enUS:
            return BlinkStrings(
                locale: locale,
                selfAvatar: "ME",
                tabMessages: "Messages", tabDevices: "Devices", tabToolbox: "Toolbox", tabSettings: "Settings",
                actionCancel: "Cancel", actionConfirm: "Confirm", actionSave: "Save", actionReset: "Reset",
                actionDelete: "Delete", actionCopy: "Copy", actionClose: "Close", actionRefresh: "Refresh",
                actionForward: "Forward", copiedToast: "Copied",
                chatTitle: "Messages", chatSearchPlaceholder: "Search messages, devices, clipboard…",
                filterAll: "All", filterUnread: "Unread", filterGroups: "Groups", filterMyDevices: "My Devices",
                emptyChats: "No conversations yet", newGroupTitle: "New Group", groupNamePlaceholder: "Group name",
                manualConnectTitle: "Manual QUIC Connect", manualConnectPlaceholder: "e.g. 192.168.1.10:4433",
                manualConnectAction: "Connect", messagePlaceholder: "Send an encrypted message…", sendAction: "Send",
                replyAction: "Reply", recallAction: "Recall", recalledText: "Message recalled",
                typingLabel: "Typing…", pinnedLabel: "Pinned", pinAction: "Pin", unpinAction: "Unpin",
                deleteConversation: "Delete Chat", downloadAction: "Download", cancelDownloadAction: "Cancel",
                sendPhotoAction: "Send Photo", sendFileAction: "Send File", pushClipboardAction: "Push Clipboard",
                devicesTitle: "Devices & Pairing", devicesSearchPlaceholder: "Search name, IP or fingerprint…",
                onlineSuffix: "online", scanQrPair: "Scan QR", showQrPair: "Pair QR",
                discoveredHeader: "Discovered & Direct Nodes", noDevicesTitle: "No peers found yet",
                noDevicesDesc: "Launch BlinkIM on the same Wi-Fi, or tap top-right to connect via IP:Port.",
                trustSelf: "Self Cluster", trustVerified: "Verified", trustUnverified: "Unpaired",
                openChat: "Message", startPair: "Pair", upgradeSelf: "Upgrade to Self",
                joinSelf: "Join Self", acceptUpgrade: "Accept", declineUpgrade: "Decline",
                removeDevice: "Remove", pairingPinLabel: "Pairing PIN", pairingEnterPin: "Enter 6-digit PIN",
                pairingConfirmTrust: "Trust Peer", pairingQrTitle: "Pairing QR", pairingQrAllowSelf: "Allow Self Cluster",
                toolboxTitle: "Toolbox", toolboxCategorySecuritySync: "Security & Sync",
                toolQuickDropTitle: "Quick Drop", toolQuickDropDesc: "Direct LAN file transfer without chat storage",
                toolTotpTitle: "Authenticator", toolTotpDesc: "E2EE 2FA codes synced across Self Cluster",
                toolClipboardTitle: "Clipboard", toolClipboardDesc: "Shared clipboard history across Self Cluster",
                noOnlineLabel: "No peers online",
                qdTitle: "Quick Drop", qdSubtitle: "Direct LAN transfer, zero chat storage",
                qdOnlineDevices: "Online Devices", qdNoOnlineTitle: "No online devices",
                qdNoOnlineDesc: "Ensure peer devices are on the same LAN with BlinkIM open",
                qdPickFiles: "Files", qdPickPhotos: "Photos", qdPickFolder: "Folder",
                qdPolicyLabel: "Receive Policy", qdPolicyAutoSelf: "My Devices", qdPolicyAutoAll: "Accept All", qdPolicyAlwaysAsk: "Always Ask",
                qdSessionsTitle: "Transfers", qdSessionsEmpty: "No transfers yet. Pick a device and files to begin.",
                qdClearHistory: "Clear", qdIncomingTitle: "Incoming Quick Drop", qdAccept: "Accept", qdDecline: "Decline",
                qdDirSending: "Sending to", qdDirReceiving: "Receiving from", qdDirSent: "Sent to", qdDirReceived: "Received from",
                qdStatusPending: "Pending", qdStatusTransferring: "Transferring", qdStatusCompleted: "Completed",
                qdStatusDeclined: "Declined", qdStatusCancelled: "Cancelled", qdStatusFailed: "Failed",
                qdSavedHint: "Saved to Files / BlinkIM",
                totpTitle: "Authenticator", totpSearchPlaceholder: "Search issuer or account…",
                totpEmptyTitle: "No 2FA entries yet", totpEmptyDesc: "Scan or enter a secret manually to sync across Self Cluster",
                totpAddScan: "Scan QR", totpAddManual: "Manual",
                totpIssuerLabel: "Issuer", totpAccountLabel: "Account", totpSecretLabel: "Base32 Secret", totpNoteLabel: "Note (optional)",
                totpExportBackup: "Export Backup", totpImportBackup: "Import Backup", totpPassphraseLabel: "Backup passphrase",
                totpSyncNow: "Sync Now", totpDeleteTitle: "Delete this authenticator?",
                clipTitle: "Clipboard", clipSearchPlaceholder: "Search clipboard history…",
                clipFilterAll: "All", clipFilterText: "Text & Code", clipFilterFiles: "File Refs",
                clipAutoSyncTitle: "Foreground Auto-Sync", clipAutoSyncDesc: "Silent anti-loop sync within Self Cluster",
                clipEmpty: "No clipboard items yet", clipCopyLocal: "Copy to Clipboard",
                clipSnapshot: "Clipboard Snapshot", clipExpand: "Show full text", clipCollapse: "Collapse",
                clipMetaLines: "lines", clipMetaChars: "chars",
                filePreparing: "Preparing…", filePaused: "Paused", fileReadyShort: "Saved",
                actionResumeDownload: "Resume", fileEtaPrefix: "ETA", actionOpenFile: "Open",
                msgDecryptFailed: "Unable to decrypt (older or unsynced key)", actionSyncKeys: "Sync Keys",
                clipFullBlob: "Full text", forwardToChatTitle: "Forward to Chat",
                settingsTitle: "Settings", settingsThisDevice: "This Device", settingsDeviceName: "Device Name",
                settingsCopyFingerprint: "Copy Fingerprint", settingsAppearanceTitle: "Appearance & Accent",
                settingsAppearanceDesc: "Choose light, dark or system mode and accent palette.",
                modeLight: "Light", modeDark: "Dark", modeSystem: "System",
                settingsLangTitle: "Language", settingsLangDesc: "Switch between zh-CN, English, 日本語 and 한국어.",
                settingsTransportTitle: "LAN & Storage", settingsListenPort: "Listen Port",
                settingsStorage: "Encrypted Storage", settingsEncryptedOk: "Encrypted",
                settingsCacheTitle: "Cache & Attachments", settingsCleanCache: "Clean Cache"
            )
        case .jaJP:
            return BlinkStrings(
                locale: locale,
                selfAvatar: "私",
                tabMessages: "メッセージ", tabDevices: "デバイス", tabToolbox: "ツール", tabSettings: "設定",
                actionCancel: "キャンセル", actionConfirm: "確認", actionSave: "保存", actionReset: "リセット",
                actionDelete: "削除", actionCopy: "コピー", actionClose: "閉じる", actionRefresh: "更新",
                actionForward: "転送", copiedToast: "コピーしました",
                chatTitle: "メッセージ", chatSearchPlaceholder: "メッセージやデバイスを検索…",
                filterAll: "すべて", filterUnread: "未読", filterGroups: "グループ", filterMyDevices: "自分のデバイス",
                emptyChats: "会話はありません", newGroupTitle: "新規グループ", groupNamePlaceholder: "グループ名",
                manualConnectTitle: "手動 QUIC 接続", manualConnectPlaceholder: "例: 192.168.1.10:4433",
                manualConnectAction: "接続", messagePlaceholder: "暗号化メッセージを入力…", sendAction: "送信",
                replyAction: "返信", recallAction: "取消", recalledText: "送信を取り消しました",
                typingLabel: "入力中…", pinnedLabel: "ピン", pinAction: "ピン留め", unpinAction: "ピン解除",
                deleteConversation: "会話を削除", downloadAction: "ダウンロード", cancelDownloadAction: "中止",
                sendPhotoAction: "写真", sendFileAction: "ファイル", pushClipboardAction: "クリップボード送信",
                devicesTitle: "デバイスとペアリング", devicesSearchPlaceholder: "名前・IP・指紋を検索…",
                onlineSuffix: "オンライン", scanQrPair: "QRスキャン", showQrPair: "ペアリングQR",
                discoveredHeader: "検出・直接接続ノード", noDevicesTitle: "デバイスが見つかりません",
                noDevicesDesc: "同じWi-FiでBlinkIMを起動するか、右上からIP:Portで接続してください。",
                trustSelf: "Self クラスター", trustVerified: "認証済み", trustUnverified: "未ペア",
                openChat: "チャット", startPair: "ペアリング", upgradeSelf: "Selfへ昇格",
                joinSelf: "Selfに参加", acceptUpgrade: "承認", declineUpgrade: "拒否",
                removeDevice: "削除", pairingPinLabel: "ペアリングPIN", pairingEnterPin: "6桁のPINを入力",
                pairingConfirmTrust: "信頼する", pairingQrTitle: "ペアリングQR", pairingQrAllowSelf: "Self参加を許可",
                toolboxTitle: "ツール", toolboxCategorySecuritySync: "セキュリティと同期",
                toolQuickDropTitle: "クイックドロップ", toolQuickDropDesc: "チャット容量ゼロでLAN直接転送",
                toolTotpTitle: "認証アプリ", toolTotpDesc: "E2EE 2FAコードをSelf内で同期",
                toolClipboardTitle: "クリップボード", toolClipboardDesc: "Self内クリップボード履歴と転送",
                noOnlineLabel: "オンラインなし",
                qdTitle: "クイックドロップ", qdSubtitle: "チャット記録なしでLAN直接転送",
                qdOnlineDevices: "オンラインデバイス", qdNoOnlineTitle: "オンラインデバイスなし",
                qdNoOnlineDesc: "同じLAN上でBlinkIMが開かれていることを確認してください",
                qdPickFiles: "ファイル", qdPickPhotos: "写真", qdPickFolder: "フォルダ",
                qdPolicyLabel: "受信ポリシー", qdPolicyAutoSelf: "自分のみ自動", qdPolicyAutoAll: "すべて自動", qdPolicyAlwaysAsk: "毎回確認",
                qdSessionsTitle: "転送履歴", qdSessionsEmpty: "転送履歴はありません",
                qdClearHistory: "消去", qdIncomingTitle: "受信リクエスト", qdAccept: "受信", qdDecline: "拒否",
                qdDirSending: "送信先", qdDirReceiving: "受信元", qdDirSent: "送信済み", qdDirReceived: "受信済み",
                qdStatusPending: "待機中", qdStatusTransferring: "転送中", qdStatusCompleted: "完了",
                qdStatusDeclined: "拒否", qdStatusCancelled: "キャンセル", qdStatusFailed: "失敗",
                qdSavedHint: "ファイル / BlinkIM に保存済み",
                totpTitle: "認証アプリ", totpSearchPlaceholder: "発行元・アカウント検索…",
                totpEmptyTitle: "2FA項目がありません", totpEmptyDesc: "QRスキャンまたは手動入力で追加",
                totpAddScan: "QRスキャン", totpAddManual: "手動入力",
                totpIssuerLabel: "発行元", totpAccountLabel: "アカウント", totpSecretLabel: "Base32 シークレット", totpNoteLabel: "メモ",
                totpExportBackup: "バックアップ出力", totpImportBackup: "インポート", totpPassphraseLabel: "パスフレーズ",
                totpSyncNow: "今すぐ同期", totpDeleteTitle: "この項目を削除しますか？",
                clipTitle: "クリップボード", clipSearchPlaceholder: "履歴を検索…",
                clipFilterAll: "すべて", clipFilterText: "テキスト", clipFilterFiles: "ファイル",
                clipAutoSyncTitle: "フォアグラウンド自動同期", clipAutoSyncDesc: "Selfクラスター内でループ防止同期",
                clipEmpty: "履歴はありません", clipCopyLocal: "コピー",
                clipSnapshot: "クリップボードスナップショット", clipExpand: "全文を表示", clipCollapse: "折りたたむ",
                clipMetaLines: "行", clipMetaChars: "文字",
                filePreparing: "準備中…", filePaused: "一時停止", fileReadyShort: "保存済み",
                actionResumeDownload: "再開", fileEtaPrefix: "残り", actionOpenFile: "開く",
                msgDecryptFailed: "復号できません（旧鍵または未同期）", actionSyncKeys: "鍵を同期",
                clipFullBlob: "全文保存", forwardToChatTitle: "チャットへ転送",
                settingsTitle: "設定", settingsThisDevice: "このデバイス", settingsDeviceName: "デバイス名",
                settingsCopyFingerprint: "指紋をコピー", settingsAppearanceTitle: "外観とアクセント",
                settingsAppearanceDesc: "ライト・ダーク・システム設定とテーマ色。",
                modeLight: "ライト", modeDark: "ダーク", modeSystem: "システム",
                settingsLangTitle: "言語", settingsLangDesc: "4言語をリアルタイム切り替え。",
                settingsTransportTitle: "LANとストレージ", settingsListenPort: "待受ポート",
                settingsStorage: "暗号化ストレージ", settingsEncryptedOk: "暗号化済み",
                settingsCacheTitle: "キャッシュ管理", settingsCleanCache: "キャッシュ削除"
            )
        case .koKR:
            return BlinkStrings(
                locale: locale,
                selfAvatar: "나",
                tabMessages: "메시지", tabDevices: "기기", tabToolbox: "도구함", tabSettings: "설정",
                actionCancel: "취소", actionConfirm: "확인", actionSave: "저장", actionReset: "초기화",
                actionDelete: "삭제", actionCopy: "복사", actionClose: "닫기", actionRefresh: "새로고침",
                actionForward: "전달", copiedToast: "복사됨",
                chatTitle: "메시지", chatSearchPlaceholder: "메시지, 기기, 클립보드 검색…",
                filterAll: "전체", filterUnread: "안 읽음", filterGroups: "그룹", filterMyDevices: "내 기기",
                emptyChats: "대화가 없습니다", newGroupTitle: "새 그룹", groupNamePlaceholder: "그룹 이름",
                manualConnectTitle: "수동 QUIC 연결", manualConnectPlaceholder: "예: 192.168.1.10:4433",
                manualConnectAction: "연결", messagePlaceholder: "암호화된 메시지 입력…", sendAction: "보내기",
                replyAction: "답장", recallAction: "회수", recalledText: "메시지가 회수되었습니다",
                typingLabel: "입력 중…", pinnedLabel: "고정", pinAction: "고정", unpinAction: "고정 해제",
                deleteConversation: "대화 삭제", downloadAction: "다운로드", cancelDownloadAction: "취소",
                sendPhotoAction: "사진", sendFileAction: "파일", pushClipboardAction: "클립보드 전송",
                devicesTitle: "기기 및 페어링", devicesSearchPlaceholder: "이름, IP, 지문 검색…",
                onlineSuffix: "온라인", scanQrPair: "QR 스캔", showQrPair: "페어링 QR",
                discoveredHeader: "발견 및 직접 연결 노드", noDevicesTitle: "기기를 찾을 수 없음",
                noDevicesDesc: "같은 Wi-Fi에서 BlinkIM을 실행하거나 우측 상단에서 IP:Port로 연결하세요.",
                trustSelf: "Self 클러스터", trustVerified: "인증됨", trustUnverified: "미연결",
                openChat: "메시지", startPair: "페어링", upgradeSelf: "Self 승격",
                joinSelf: "Self 참여", acceptUpgrade: "수락", declineUpgrade: "거절",
                removeDevice: "제거", pairingPinLabel: "페어링 PIN", pairingEnterPin: "6자리 PIN 입력",
                pairingConfirmTrust: "신뢰", pairingQrTitle: "페어링 QR", pairingQrAllowSelf: "Self 참여 허용",
                toolboxTitle: "도구함", toolboxCategorySecuritySync: "보안 및 동기화",
                toolQuickDropTitle: "퀵 드롭", toolQuickDropDesc: "채팅 용량 없이 LAN 파일 직접 전송",
                toolTotpTitle: "인증기", toolTotpDesc: "E2EE 2FA 코드 Self 내 동기화",
                toolClipboardTitle: "클립보드", toolClipboardDesc: "Self 기기 간 클립보드 기록 및 전달",
                noOnlineLabel: "온라인 기기 없음",
                qdTitle: "퀵 드롭", qdSubtitle: "채팅 기록 없이 LAN 직접 전송",
                qdOnlineDevices: "온라인 기기", qdNoOnlineTitle: "온라인 기기 없음",
                qdNoOnlineDesc: "상대 기기가 같은 LAN에서 BlinkIM을 실행 중인지 확인하세요",
                qdPickFiles: "파일", qdPickPhotos: "사진", qdPickFolder: "폴더",
                qdPolicyLabel: "수신 정책", qdPolicyAutoSelf: "내 기기 자동", qdPolicyAutoAll: "모두 자동", qdPolicyAlwaysAsk: "매번 확인",
                qdSessionsTitle: "전송 기록", qdSessionsEmpty: "전송 기록이 없습니다",
                qdClearHistory: "지우기", qdIncomingTitle: "수신 요청", qdAccept: "수락", qdDecline: "거절",
                qdDirSending: "보내는 대상", qdDirReceiving: "받는 대상", qdDirSent: "전송 완료", qdDirReceived: "수신 완료",
                qdStatusPending: "대기 중", qdStatusTransferring: "전송 중", qdStatusCompleted: "완료됨",
                qdStatusDeclined: "거절됨", qdStatusCancelled: "취소됨", qdStatusFailed: "실패",
                qdSavedHint: "파일 / BlinkIM에 저장됨",
                totpTitle: "인증기", totpSearchPlaceholder: "발급기관 또는 계정 검색…",
                totpEmptyTitle: "2FA 항목이 없습니다", totpEmptyDesc: "QR 스캔 또는 수동 입력으로 추가하세요",
                totpAddScan: "QR 스캔", totpAddManual: "수동 입력",
                totpIssuerLabel: "발급기관", totpAccountLabel: "계정", totpSecretLabel: "Base32 시크릿", totpNoteLabel: "메모",
                totpExportBackup: "백업 내보내기", totpImportBackup: "백업 가져오기", totpPassphraseLabel: "백업 암호",
                totpSyncNow: "지금 동기화", totpDeleteTitle: "이 항목을 삭제할까요?",
                clipTitle: "클립보드", clipSearchPlaceholder: "클립보드 검색…",
                clipFilterAll: "전체", clipFilterText: "텍스트", clipFilterFiles: "파일",
                clipAutoSyncTitle: "포그라운드 자동 동기화", clipAutoSyncDesc: "Self 클러스터 내 루프 방지 동기화",
                clipEmpty: "기록이 없습니다", clipCopyLocal: "복사",
                clipSnapshot: "클립보드 스냅샷", clipExpand: "전체 보기", clipCollapse: "접기",
                clipMetaLines: "줄", clipMetaChars: "자",
                filePreparing: "준비 중…", filePaused: "일시정지됨", fileReadyShort: "저장됨",
                actionResumeDownload: "이어받기", fileEtaPrefix: "남음", actionOpenFile: "열기",
                msgDecryptFailed: "복호화할 수 없음 (이전/미동기화 키)", actionSyncKeys: "키 동기화",
                clipFullBlob: "전체 텍스트", forwardToChatTitle: "대화로 전달",
                settingsTitle: "설정", settingsThisDevice: "이 기기", settingsDeviceName: "기기 이름",
                settingsCopyFingerprint: "지문 복사", settingsAppearanceTitle: "외관 및 강조색",
                settingsAppearanceDesc: "라이트, 다크, 시스템 모드 및 강조색 선택.",
                modeLight: "라이트", modeDark: "다크", modeSystem: "시스템",
                settingsLangTitle: "언어", settingsLangDesc: "4개 언어 실시간 전환.",
                settingsTransportTitle: "LAN 및 저장소", settingsListenPort: "수신 포트",
                settingsStorage: "암호화 저장소", settingsEncryptedOk: "암호화됨",
                settingsCacheTitle: "캐시 관리", settingsCleanCache: "캐시 정리"
            )
        }
    }
}

private struct BlinkStringsKey: EnvironmentKey {
    static let defaultValue = BlinkStrings.forLocale(.zhCN)
}

public extension EnvironmentValues {
    var blinkStrings: BlinkStrings {
        get { self[BlinkStringsKey.self] }
        set { self[BlinkStringsKey.self] = newValue }
    }
}
