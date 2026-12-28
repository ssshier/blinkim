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
    public let actionBack: String
    public let actionClearSearch: String
    public let actionMoreActions: String
    public let copiedToast: String
    public let forwardedToast: String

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
    public let reactAction: String
    public let recallAction: String
    public let recalledText: String
    public let typingLabel: String
    public let pinnedLabel: String
    public let pinAction: String
    public let unpinAction: String
    public let markReadAction: String
    public let deleteConversation: String
    public let downloadAction: String
    public let cancelDownloadAction: String
    public let sendPhotoAction: String
    public let sendFileAction: String
    public let pushClipboardAction: String
    public let chatJumpToBottom: String
    public let chatE2eeSubtitle: String
    public let chatSearchInChat: String
    public let chatSearchNoMatches: String
    public let chatSecurityDetailsTitle: String
    public let chatE2eeBadge: String
    public let chatPinConversation: String
    public let chatSharedFilesEmpty: String
    public let chatAttachmentsMenu: String
    public let chatCancelReply: String
    public let mediaLoadFailed: String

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
    public let upgradePendingTitle: String
    public let pairingStartedToast: String
    public let pairingFailedToast: String
    public let upgradeDeclinedToast: String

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
    public let totpMigrationTitle: String
    public let totpMigrationDesc: String
    public let totpBatchPlaceholder: String
    public let totpExportAll: String
    public let totpBatchImport: String
    public let totpNoEntriesToast: String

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
    public let settingsCatGeneral: String
    public let settingsCatTransfer: String
    public let settingsCatStorage: String
    public let settingsCatAbout: String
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
    public let settingsMdnsActive: String
    public let settingsStorageTitle: String
    public let settingsStorage: String
    public let settingsEncryptedOk: String
    public let settingsCacheTitle: String
    public let settingsCleanCache: String
    public let settingsAboutTitle: String
    public let settingsVersionLabel: String

    // App-Level Backup & Restore
    public let appBackupTitle: String
    public let appBackupCardDesc: String
    public let appBackupManageBtn: String
    public let appBackupTabExport: String
    public let appBackupTabRestore: String
    public let appBackupExportDesc: String
    public let appBackupRestoreDesc: String
    public let appBackupPassphrase: String
    public let appBackupPassphraseConfirm: String
    public let appBackupPassphraseShort: String
    public let appBackupPassphraseMismatch: String
    public let appBackupIncludeIdentity: String
    public let appBackupIncludeBlobs: String
    public let appBackupIncludeClipboard: String
    public let appBackupExportBtn: String
    public let appBackupShareFile: String
    public let appBackupPickFile: String
    public let appBackupSummaryTitle: String
    public let appBackupStatDevices: String
    public let appBackupStatChats: String
    public let appBackupStatMsgs: String
    public let appBackupHasIdentity: String
    public let appBackupMergeBtn: String
    public let appBackupReplaceBtn: String
    public let appBackupReplaceTitle: String
    public let appBackupReplaceWarning: String
    public let appBackupReplaceConfirm: String
    public let appBackupExportSuccess: String
    public let appBackupMergeSuccess: String
    public let appBackupRestartNotice: String
    public let appBackupReadFailed: String
    public let appBackupRetryInspectBtn: String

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

    public var deleteConversationInfo: String {
        switch locale {
        case .zhCN: return "将从本机删除此会话及全部聊天记录，无法恢复。其他设备上的记录不受影响。"
        case .enUS: return "This permanently deletes the conversation and all its messages from this device. Other devices are unaffected."
        case .jaJP: return "この端末から会話とすべてのメッセージを削除します。元に戻せません。他の端末の履歴には影響しません。"
        case .koKR: return "이 기기에서 대화와 모든 메시지를 영구 삭제합니다. 다른 기기의 기록에는 영향을 주지 않습니다."
        }
    }

    public func chatNewMessagesBelow(_ count: Int) -> String {
        switch locale {
        case .zhCN: return "\(count) 条新消息"
        case .enUS: return count == 1 ? "1 new message" : "\(count) new messages"
        case .jaJP: return "\(count) 件の新着メッセージ"
        case .koKR: return "새 메시지 \(count)개"
        }
    }

    public func chatSharedFilesHeader(_ count: Int) -> String {
        switch locale {
        case .zhCN: return "共享文件 (\(count))"
        case .enUS: return "Shared Files (\(count))"
        case .jaJP: return "共有ファイル (\(count))"
        case .koKR: return "공유 파일 (\(count))"
        }
    }

    public func connectingAddressToast(_ addr: String) -> String {
        switch locale {
        case .zhCN: return "正在连接 \(addr)"
        case .enUS: return "Connecting \(addr)"
        case .jaJP: return "\(addr) に接続中"
        case .koKR: return "\(addr)에 연결 중"
        }
    }

    public func autoLinkedToast(_ devName: String) -> String {
        switch locale {
        case .zhCN: return "已自动关联 \(devName)"
        case .enUS: return "Auto-linked \(devName)"
        case .jaJP: return "\(devName) を自動リンクしました"
        case .koKR: return "\(devName) 자동 연결됨"
        }
    }

    public func removedDeviceToast(_ devName: String) -> String {
        switch locale {
        case .zhCN: return "已移除 \(devName)"
        case .enUS: return "Removed \(devName)"
        case .jaJP: return "\(devName) を削除しました"
        case .koKR: return "\(devName) 제거됨"
        }
    }

    public func totpImportedToast(_ count: UInt32) -> String {
        switch locale {
        case .zhCN: return "已导入 \(count) 条"
        case .enUS: return "Imported \(count)"
        case .jaJP: return "\(count) 件インポートしました"
        case .koKR: return "\(count)개 가져옴"
        }
    }

    public func totpBatchImportToast(imported: UInt32, dup: UInt32, invalid: UInt32) -> String {
        switch locale {
        case .zhCN: return "已导入 \(imported) · 重复 \(dup) · 无效 \(invalid)"
        case .enUS: return "Imported \(imported) · dup \(dup) · invalid \(invalid)"
        case .jaJP: return "インポート \(imported) · 重複 \(dup) · 無効 \(invalid)"
        case .koKR: return "가져옴 \(imported) · 중복 \(dup) · 무효 \(invalid)"
        }
    }

    public func freedCacheToast(_ bytesLabel: String) -> String {
        switch locale {
        case .zhCN: return "已释放 \(bytesLabel)"
        case .enUS: return "Freed \(bytesLabel)"
        case .jaJP: return "\(bytesLabel) を解放しました"
        case .koKR: return "\(bytesLabel) 확보됨"
        }
    }

    public static func forLocale(_ locale: BlinkLocale) -> BlinkStrings {
        switch locale {
        case .zhCN: return .zhCN
        case .enUS: return .enUS
        case .jaJP: return .jaJP
        case .koKR: return .koKR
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
