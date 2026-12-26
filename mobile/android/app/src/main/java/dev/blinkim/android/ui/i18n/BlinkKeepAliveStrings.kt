package dev.blinkim.android.ui.i18n

import androidx.compose.runtime.Immutable
import dev.blinkim.android.RomBrand

@Immutable
data class BlinkKeepAliveStrings(
    val batteryExemptOk: String,
    val batteryRestricted: String,
    val notifEnabledOk: String,
    val notifDisabled: String,
    val openGuideButton: String,
    val guideTitle: String,
    val guideSubtitle: String,
    val batteryActionButton: String,
    val notifActionButton: String,
    val romAutoStartButton: String,
    val romStepsHeader: (String) -> String,
    val romSteps: (RomBrand) -> List<String>,
    val keepAliveOnlineBody: (Int) -> String,
    val actionQuickReply: String,
    val replyHint: String,
    val actionMarkRead: String,
    val notifGroupSummary: (Int) -> String,
    val notifChannelQuickDrop: String,
    val notifChannelQuickDropDesc: String,
    val notifQuickDropTitle: String,
    val notifQuickDropBody: (String, Int) -> String,
)

internal val BlinkKeepAliveStringsZh = BlinkKeepAliveStrings(
    batteryExemptOk = "电池优化已豁免",
    batteryRestricted = "受系统省电限制",
    notifEnabledOk = "通知权限正常",
    notifDisabled = "通知权限未开启",
    openGuideButton = "保活引导",
    guideTitle = "后台保活与通知诊断",
    guideSubtitle = "允许不受电池限制并开启自启动，可显著减少息屏或切后台后的局域网断连。",
    batteryActionButton = "申请电池优化白名单",
    notifActionButton = "打开系统通知设置",
    romAutoStartButton = "打开厂商后台 / 自启动设置",
    romStepsHeader = { brand -> "$brand 建议配置步骤" },
    romSteps = { brand ->
        when (brand) {
            RomBrand.XIAOMI -> listOf(
                "1. 点击下方「申请电池优化白名单」，在省电策略中选择「无限制」。",
                "2. 在自启动管理中允许 BlinkIM 自启动。",
                "3. 在多任务最近任务界面下拉或长按 BlinkIM 卡片并加锁。",
            )
            RomBrand.HUAWEI -> listOf(
                "1. 在「应用启动管理」中关闭 BlinkIM 的自动管理，手动开启「允许自启动」「允许后台活动」。",
                "2. 点击下方「申请电池优化白名单」，设为「不允许」电池优化。",
            )
            RomBrand.OPPO -> listOf(
                "1. 在应用信息 → 耗电管理中开启「允许完全后台行为」与「允许应用自启动」。",
                "2. 在最近任务界面锁定 BlinkIM 卡片，避免一键清理。",
            )
            RomBrand.VIVO -> listOf(
                "1. 在「后台高耗电」中允许 BlinkIM 后台运行。",
                "2. 在「自启动」权限中开启 BlinkIM。",
            )
            RomBrand.SAMSUNG -> listOf(
                "1. 在应用信息 → 电池中选择「不受限制」。",
                "2. 在「电池和设备维护」中将 BlinkIM 加入「从不自动休眠的应用」。",
            )
            RomBrand.GENERIC -> listOf(
                "1. 点击下方「申请电池优化白名单」，将电池用量设为「不受限制」。",
                "2. 确保系统通知权限已开启，以便前台保活与新消息提醒正常显示。",
            )
        }
    },
    keepAliveOnlineBody = { peers ->
        if (peers <= 0) "局域网加密连接保活中 · 正在搜索附近设备"
        else "局域网加密连接保活中 · $peers 台设备在线"
    },
    actionQuickReply = "快速回复",
    replyHint = "输入回复内容…",
    actionMarkRead = "标为已读",
    notifGroupSummary = { count -> "收到 $count 条局域网新消息" },
    notifChannelQuickDrop = "局域网快传提醒",
    notifChannelQuickDropDesc = "后台收到其他设备的快传文件请求时提醒",
    notifQuickDropTitle = "收到局域网快传请求",
    notifQuickDropBody = { peer, count -> "$peer 请求向你快传 $count 个文件" },
)

internal val BlinkKeepAliveStringsEn = BlinkKeepAliveStrings(
    batteryExemptOk = "Battery unrestricted",
    batteryRestricted = "Battery restricted",
    notifEnabledOk = "Notifications on",
    notifDisabled = "Notifications off",
    openGuideButton = "Keep-Alive Guide",
    guideTitle = "Background Keep-Alive & Alerts",
    guideSubtitle = "Exempting BlinkIM from battery restrictions helps keep your encrypted LAN link active in the background.",
    batteryActionButton = "Allow Unrestricted Battery",
    notifActionButton = "Open Notification Settings",
    romAutoStartButton = "Open Manufacturer Auto-Start",
    romStepsHeader = { brand -> "Recommended steps for $brand" },
    romSteps = { brand ->
        when (brand) {
            RomBrand.XIAOMI -> listOf(
                "1. Tap Allow Unrestricted Battery and choose No restrictions in Battery saver.",
                "2. Enable Autostart for BlinkIM in system security settings.",
                "3. Lock the BlinkIM card in Recents to prevent clearing.",
            )
            RomBrand.HUAWEI -> listOf(
                "1. In App Launch, switch BlinkIM to Manage manually and enable Auto-launch & Run in background.",
                "2. Exempt BlinkIM from Battery optimization below.",
            )
            RomBrand.OPPO -> listOf(
                "1. In App Info → Battery usage, enable Allow background activity and Allow auto-launch.",
                "2. Lock BlinkIM in Recents so system cleanup keeps it running.",
            )
            RomBrand.VIVO -> listOf(
                "1. Allow BlinkIM in High background power consumption.",
                "2. Enable Autostart for BlinkIM in system manager.",
            )
            RomBrand.SAMSUNG -> listOf(
                "1. In App Info → Battery, select Unrestricted.",
                "2. Add BlinkIM to Never auto sleeping apps in Device Care.",
            )
            RomBrand.GENERIC -> listOf(
                "1. Tap Allow Unrestricted Battery so Android Doze does not suspend LAN sockets.",
                "2. Keep notifications enabled for the ongoing keep-alive service and message alerts.",
            )
        }
    },
    keepAliveOnlineBody = { peers ->
        when {
            peers <= 0 -> "Encrypted LAN link active · Searching nearby"
            peers == 1 -> "Encrypted LAN link active · 1 device online"
            else -> "Encrypted LAN link active · $peers devices online"
        }
    },
    actionQuickReply = "Reply",
    replyHint = "Type a reply…",
    actionMarkRead = "Mark read",
    notifGroupSummary = { count -> "$count new encrypted messages" },
    notifChannelQuickDrop = "Quick Drop Offers",
    notifChannelQuickDropDesc = "Alerts when a nearby device sends a Quick Drop file offer in the background",
    notifQuickDropTitle = "Incoming Quick Drop",
    notifQuickDropBody = { peer, count ->
        if (count == 1) "$peer wants to send 1 file" else "$peer wants to send $count files"
    },
)

internal val BlinkKeepAliveStringsJa = BlinkKeepAliveStrings(
    batteryExemptOk = "バッテリー制限なし",
    batteryRestricted = "省電力の制限あり",
    notifEnabledOk = "通知許可済み",
    notifDisabled = "通知が無効",
    openGuideButton = "維持ガイド",
    guideTitle = "バックグラウンド維持と通知診断",
    guideSubtitle = "バッテリー最適化から除外すると、バックグラウンドでも暗号化 LAN 接続が安定します。",
    batteryActionButton = "バッテリー最適化を除外",
    notifActionButton = "システム通知設定を開く",
    romAutoStartButton = "端末メーカーの自動起動設定",
    romStepsHeader = { brand -> "$brand 端末の推奨設定" },
    romSteps = { brand ->
        when (brand) {
            RomBrand.XIAOMI -> listOf(
                "1. バッテリーセーバーで「制限なし」を選択します。",
                "2. セキュリティ設定で BlinkIM の自動起動を許可します。",
                "3. 最近のアプリ一覧で BlinkIM をロックします。",
            )
            RomBrand.HUAWEI -> listOf(
                "1. 「アプリ起動」で BlinkIM を手動管理にし、自動起動とバックグラウンド実行を許可します。",
                "2. 下のボタンからバッテリー最適化を除外します。",
            )
            RomBrand.OPPO -> listOf(
                "1. アプリ情報 → バッテリー使用量でバックグラウンド動作と自動起動を許可します。",
                "2. 最近のアプリ画面で BlinkIM をロックします。",
            )
            RomBrand.VIVO -> listOf(
                "1. バックグラウンドでの高消費電力実行で BlinkIM を許可します。",
                "2. 自動起動権限で BlinkIM をオンにします。",
            )
            RomBrand.SAMSUNG -> listOf(
                "1. アプリ情報 → バッテリーで「制限なし」を選択します。",
                "2. デバイスケアの「自動スリープ対象外アプリ」に追加します。",
            )
            RomBrand.GENERIC -> listOf(
                "1. 下のボタンからバッテリー使用量を「制限なし」に設定してください。",
                "2. 常駐サービスとメッセージ通知のため、通知権限を許可してください。",
            )
        }
    },
    keepAliveOnlineBody = { peers ->
        if (peers <= 0) "暗号化 LAN 接続を維持中 · 近くの端末を検索中"
        else "暗号化 LAN 接続を維持中 · ${peers} 台オンライン"
    },
    actionQuickReply = "返信",
    replyHint = "返信を入力…",
    actionMarkRead = "既読にする",
    notifGroupSummary = { count -> "${count} 件の新着メッセージ" },
    notifChannelQuickDrop = "クイック転送の受信",
    notifChannelQuickDropDesc = "バックグラウンドでクイック転送リクエストを受信したときの通知",
    notifQuickDropTitle = "クイック転送を受信",
    notifQuickDropBody = { peer, count -> "$peer から ${count} 件のファイル送信リクエスト" },
)

internal val BlinkKeepAliveStringsKo = BlinkKeepAliveStrings(
    batteryExemptOk = "배터리 제한 없음",
    batteryRestricted = "배터리 절전 제한됨",
    notifEnabledOk = "알림 권한 허용됨",
    notifDisabled = "알림 권한 꺼짐",
    openGuideButton = "연결 유지 가이드",
    guideTitle = "백그라운드 연결 유지 및 알림 진단",
    guideSubtitle = "배터리 최적화에서 제외하면 화면이 꺼지거나 백그라운드에서도 LAN 연결이 안정적으로 유지됩니다.",
    batteryActionButton = "배터리 최적화 제외 설정",
    notifActionButton = "시스템 알림 설정 열기",
    romAutoStartButton = "제조사 자동 실행 설정 열기",
    romStepsHeader = { brand -> "$brand 기기 권장 설정" },
    romSteps = { brand ->
        when (brand) {
            RomBrand.XIAOMI -> listOf(
                "1. 배터리 절약 설정에서 BlinkIM을 '제한 없음'으로 선택하세요.",
                "2. 보안 앱에서 BlinkIM 자동 실행을 허용하세요.",
                "3. 최근 앱 목록에서 BlinkIM 카드를 잠금 설정하세요.",
            )
            RomBrand.HUAWEI -> listOf(
                "1. 앱 실행 관리에서 BlinkIM을 수동 관리로 전환하고 자동 실행 및 백그라운드 실행을 허용하세요.",
                "2. 아래 버튼으로 배터리 최적화 제외를 설정하세요.",
            )
            RomBrand.OPPO -> listOf(
                "1. 앱 정보 → 배터리 사용량에서 백그라운드 활동 및 자동 실행을 허용하세요.",
                "2. 최근 앱 화면에서 BlinkIM을 잠금 처리하세요.",
            )
            RomBrand.VIVO -> listOf(
                "1. 백그라운드 높은 전력 소모 허용 목록에 BlinkIM을 추가하세요.",
                "2. 자동 실행 권한에서 BlinkIM을 켜세요.",
            )
            RomBrand.SAMSUNG -> listOf(
                "1. 앱 정보 → 배터리에서 '제한 없음'을 선택하세요.",
                "2. 디바이스 케어의 '절전 상태가 되지 않는 앱'에 BlinkIM을 추가하세요.",
            )
            RomBrand.GENERIC -> listOf(
                "1. 아래 버튼으로 배터리 사용량을 '제한 없음'으로 설정하세요.",
                "2. 백그라운드 유지 및 메시지 알림을 위해 알림 권한을 켜 두세요.",
            )
        }
    },
    keepAliveOnlineBody = { peers ->
        if (peers <= 0) "암호화 LAN 연결 유지 중 · 주변 기기 검색 중"
        else "암호화 LAN 연결 유지 중 · ${peers}대 온라인"
    },
    actionQuickReply = "답장",
    replyHint = "답장 입력…",
    actionMarkRead = "읽음 표시",
    notifGroupSummary = { count -> "새 암호화 메시지 ${count}개" },
    notifChannelQuickDrop = "퀵 드롭 수신 알림",
    notifChannelQuickDropDesc = "백그라운드에서 다른 기기의 퀵 드롭 전송 요청을 받았을 때 알림",
    notifQuickDropTitle = "퀵 드롭 요청 수신",
    notifQuickDropBody = { peer, count -> "${peer}에서 파일 ${count}개 전송 요청" },
)
