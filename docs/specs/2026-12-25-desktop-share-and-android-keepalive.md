# Feature Spec: Desktop OS Context-Menu Quick Drop & Android Keep-Alive / Notification Enhancement

- **日期**：2026-12-25
- **状态**：Implemented
- **关联 Milestone / Issue**：`v0.2.2`

---

## 1. 目标与非目标（Goals / Non-Goals）

### Goals
1. **桌面系统右键 / 分享直传（Desktop OS Quick Drop）**：
   - 支持命令行参数 `blink --quick-drop <path1> [path2 ...]`（及位置文件路径参数），由系统右键菜单 / Finder 快速操作 / Windows SendTo / Linux 文件管理器触发。
   - 实现基于本机回环随机令牌的单实例 IPC 转发（`<data_dir>/share_ipc.json`）：若 BlinkIM 已在运行（含托盘常驻），新拉起进程将路径安全转发给主进程并立即退出，主进程自动唤起窗口并弹出 Mist Glass 快速发送目标选择框；若未运行则冷启动并直接展示该选择框。
   - 在 Windows Inno Setup 安装器与桌面端设置页中提供一键开启/关闭系统右键直传（Windows `HKCU\Software\Classes\*\shell` + `Directory\shell` + `SendTo`；macOS `~/Library/Services/Send with BlinkIM.workflow`；Linux `~/.local/share/applications/blinkim-quickdrop.desktop`）。
2. **Android 后台保活与通知增强**：
   - 识别电池优化白名单状态（`PowerManager.isIgnoringBatteryOptimizations`）、通知权限状态及常见国产 ROM 品牌（Xiaomi/MIUI、Huawei/Honor、OPPO/Realme/OnePlus、vivo/iQOO、Samsung、Generic），在设置页提供状态胶囊与一键跳转系统设置/白名单引导弹窗（含安全回退链，绝不崩溃）。
   - 为可选前台保活服务 `BlinkKeepAliveService` 补充开机自启广播接收器（仅在用户已开启保活时生效）及动态在线设备数状态文案。
   - 增强 Android 通知能力：
     - 消息通知支持 **通知栏快捷回复（`RemoteInput`）** 与 **标为已读（`ACTION_MARK_READ`）**，通过 `BroadcastReceiver` 直连活跃引擎，不强制拉起主界面。
     - 多会话通知按 `GROUP_KEY_MESSAGES` 分组并自动维护汇总通知。
     - 新增 **Quick Drop 收到传输请求** 高优先级通知渠道（`CHANNEL_QUICK_DROP`），后台收到快传不再静默丢失，点击直达 Quick Drop 页面。

### Non-Goals
- 不引入任何公网中继服务器或推送服务（保持 100% LAN-first / local-first）。
- 不新增临时 QR / 手动 IP Quick Drop 目标（遵循既有 Quick Drop 边界）。
- 不新增代码签名或修改既有 `ControlFrame` / `BlinkEvent` / UniFFI 二进制协议。

---

## 2. 领域模型与协议契约

- **`blink-core` / `blink-ffi`**：无协议帧与 FFI 破坏性变更（桌面单实例 IPC 仅限本机回环 JSON，Android 通知快捷回复直接复用既有 `sendText` / `markConversationRead` 引擎接口）。
- **本机回环 IPC 协议**（`crates/blink-app/src/desktop_os/share_ipc.rs`）：
  - 发现文件：`<data_dir>/share_ipc.json` -> `{"port": u16, "token": "<64-hex>"}`（Unix 下权限 `0600`）。
  - 请求体：单行 JSON `{"token": "<64-hex>", "paths": ["..."]}\n`。
  - 响应体：`OK\n` 或 `ERR\n`。

---

## 3. 存储与生命周期

- **桌面端**：
  - `share_ipc.json` 仅在主进程运行期间存在，退出时通过 `ShareIpcGuard::drop` 自动删除；启动转发若连接失败自动回退冷启动，避免陈旧文件阻塞。
  - 直传文件完全走既有 Quick Drop 管线，不写入聊天 SQLite / FTS5 / `blobs/`。
- **Android 端**：
  - 复用 `PREFS_UI` 中的 `KEY_KEEP_ALIVE`；`BlinkBootReceiver` 仅在 `KEY_KEEP_ALIVE == true` 时启动 `BlinkKeepAliveService`。
  - 通知操作通过全局弱/强生命周期可控的 `BlinkEngineBridge` 路由至活跃 `BlinkEngineGateway`，若进程已销毁则静默忽略并引导点击打开主界面。

---

## 4. 状态机与边界条件

- **桌面端单实例转发**：
  - 令牌不匹配直接拒绝并关闭连接；单次转发路径上限 256 项，过滤不存在路径并去重。
  - 若当前无在线设备，Quick Drop 弹窗显示友好空态提示并允许点击刷新/取消。
- **Android 保活与通知**：
  - 所有厂商隐式/显式 `Intent` 均通过 `PackageManager` 校验与 `runCatching` 逐级回退至应用详情页，避免 `ActivityNotFoundException` 或 `SecurityException`。
  - `RemoteInput` 快捷回复空文本自动忽略；发送成功后立即取消该会话通知并同步刷新会话列表。
  - Quick Drop 通知仅在应用处于后台时触发，前台仍沿用既有 Mist Glass 悬浮提示。

---

## 5. 模块归属与文件预算（≤ 500 行/文件）

| 端侧 / Crate | 文件路径（新增或修改） | 职责说明 | 预计行数 |
|---|---|---|---:|
| Desktop | `crates/blink-app/src/desktop_os/share_ipc.rs` | CLI 参数解析、单实例回环 IPC、Win/macOS/Linux 系统菜单注册 | ~340 |
| Desktop | `crates/blink-app/src/dialogs/quick_drop_share.rs` | Mist Glass 系统分享直传目标选择弹窗 | ~190 |
| Desktop | `crates/blink-app/src/desktop_os/mod.rs` | 挂接 `share_ipc` 与 `PENDING_OS_SHARE` 队列 | ~390 |
| Desktop | `crates/blink-app/src/lib.rs` / `crates/blink/src/main.rs` | 冷启动参数与单实例转发入口 | ~90 / ~60 |
| Desktop | `crates/blink-app/src/views/settings/transport_identity.rs` | 系统右键直传开关行 | ~445 |
| Installer | `scripts/windows-installer.iss` | Explorer 右键菜单与 `SendTo` 快捷方式 | ~120 |
| Android | `mobile/android/.../AndroidKeepAliveHelper.kt` | ROM 识别、电池优化与厂商白名单 Intent 回退链 | ~180 |
| Android | `mobile/android/.../BlinkNotificationActionReceiver.kt` | 通知栏快捷回复、标为已读广播接收器与引擎桥接 | ~140 |
| Android | `mobile/android/.../BlinkBootReceiver.kt` | 可选开机自启保活广播接收器 | ~35 |
| Android | `mobile/android/.../ui/screens/SettingsKeepAliveDialog.kt` | Mist Glass 后台保活健康度卡片与国产 ROM 引导弹窗 | ~240 |
| Android | `mobile/android/.../BlinkNotifications.kt` | 快捷回复、标为已读、分组汇总与 Quick Drop 通知渠道 | ~320 |
| Android | `mobile/android/.../BlinkKeepAliveService.kt` | 动态在线设备数保活通知刷新 | ~110 |

---

## 6. 验收测试矩阵（Acceptance Matrix → TDD 用例）

| 编号 | 层级 | 测试场景与前置条件 | 期望断言 |
|---|---|---|---|
| T1 | L1 单元测试 | `parse_quick_drop_args` 解析 `--quick-drop`、位置路径、去重、过滤无效路径 | 仅返回存在的规范路径且无重复 |
| T2 | L2 契约测试 | `share_ipc` 回环监听 + 正确令牌转发 / 错误令牌拒绝 / 停止后转发返回 false | 正确令牌入队并唤醒，错误令牌拒绝 |
| T3 | L1 单元测试 | macOS `.workflow` 与 Linux `.desktop` 生成内容校验 | 包含 `--quick-drop` 与正确路径转义 |
| T4 | L1 JVM 单元测试 | `detectRomBrand` 识别 Xiaomi/Redmi/Huawei/Honor/OPPO/OnePlus/vivo/iQOO/Samsung/Generic | 映射准确且大小写不敏感 |
| T5 | L1 JVM 单元测试 | `BlinkEventCoordinator` 后台收到 `QuickDropOffered` 时触发系统通知，前台仅弹 Toast | 后台回调 `onQuickDropNotify`，前台不发系统通知 |
| T6 | L1 JVM 单元测试 | `BlinkNotificationActionDispatcher` 处理快捷回复与标为已读（含空文本/未初始化引擎） | 正确调用 `sendText` / `markConversationRead` 并忽略空文本 |
