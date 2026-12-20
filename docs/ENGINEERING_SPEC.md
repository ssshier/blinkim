# BlinkIM 工程化与技术架构规范（Engineering Specification）

> 本文档定义 BlinkIM 仓库（Rust Workspace + 桌面端 `cpui` + Android Compose + iOS SwiftUI）的代码组织、单文件体量、模块化、接口化、UI 组件化以及 **SDD + TDD** 研发流程规范。所有新增功能与存量重构均须遵循本规范。

---

## 1. 核心工程指标与单文件红线

为避免「上帝文件」与「上帝对象」导致编译变慢、心智负担陡增与回归风险，手写源码须遵守以下硬性约束：

| 维度 | 目标区间 | 硬性红线 | 说明与豁免 |
|---|---|---|---|
| **单文件有效行数** | **200–450 行** | **≤ 500 行** | 适用于所有手写 `.rs` / `.kt` / `.swift` 业务文件。自动生成文件（`icons.rs`、`BlinkIcons.kt`、`blink_ffi.kt`、`blink_ffi.swift`）及 `.ftl` 语言资源文件豁免。 |
| **单函数/方法行数** | 15–50 行 | ≤ 80 行 | 超过 60 行必须评估提取子函数或状态机步骤。 |
| **控制流嵌套深度** | 1–3 层 | ≤ 4 层 | 优先使用早返回（`let Some(...) = ... else { return }` / `guard`）。 |
| **结构体/状态类字段** | ≤ 12 个 | ≤ 15 个 | 超限时按业务域聚合成子结构体（如 `QuickDropUiState`、`TotpUiState` / `QuickDropStore`）。 |
| **编译告警** | 0 | 0 | Rust 启用 `cargo clippy --workspace --all-targets -- -D warnings`；Swift 启用 `-warnings-as-errors`（针对手写 target）。 |

### 存量超大文件「棘轮（Ratchet）」机制
对于重构前的历史超大文件（如 `blink-sdk/src/lib.rs`、`blink-store/src/lib.rs`、`BlinkViewModel.kt`、iOS `ChatDetailView.swift` / `BlinkViewModel.swift` / `BlinkTheme.swift` / `BlinkStrings.swift` 等），通过 `xtask check-loc` 维护基线白名单：
1. **新建文件**一律严格限制 `≤ 500` 行。
2. **白名单内的历史文件**只允许行数减少、不允许净增长；每完成一个重构 Milestone，即从白名单中移除对应文件。

---

## 2. SDD + TDD 研发闭环规范

所有新功能与跨层重构必须遵循 **先规范（SDD）→ 再测试（TDD）→ 后实现与重构** 的三段式工作流。

### 2.1 SDD（Spec-Driven Development，规范驱动开发）
1. **Spec 落盘位置**：`docs/specs/<YYYY-MM-DD>-<feature-slug>.md`（小型改动可在 PR 描述中内联同结构模板）。
2. **Spec 必备 6 要素**：
   - **目标与非目标（Goals / Non-Goals）**：明确边界，防止范围蔓延。
   - **领域模型与协议契约**：新增结构体、枚举、`ControlFrame` / `BlinkEvent` 变体（强调 bincode 末尾追加以保证向后兼容）、UniFFI 导出签名（同时覆盖 Kotlin 与 Swift 绑定）。
   - **存储与生命周期**：是否落 SQLite、是否进 `blobs/`、清理与回滚策略。
   - **状态机与边界条件**：正常路径、取消、拒绝、断网重连、并发竞态、路径/权限安全校验。
   - **模块归属与文件预算**：列出计划新增/修改的文件路径（Rust / Desktop / Android / iOS），确保每个文件预计在 200–500 行内。
   - **验收测试矩阵（Acceptance Matrix）**：直接对应 TDD 测试用例清单。

### 2.2 TDD（Test-Driven Development，测试驱动开发）
严格执行 **Red → Green → Refactor**：
1. **Red**：依据 Spec 的验收测试矩阵，先编写失败的单元测试 / 契约测试 / 集成测试（禁止先写完大段业务代码再补「走过场」测试）。
2. **Green**：编写最小必要实现让测试全部转绿。
3. **Refactor**：在测试全绿保护下拆分函数、提炼接口与公共组件，把单文件收敛至 200–500 行，并再次跑通全量测试。

### 2.3 四层测试金字塔

| 层级 | 位置 | 覆盖内容 | 运行耗时目标 |
|---|---|---|---|
| **L1 单元测试** | Rust 模块内 `#[cfg(test)]` / Android `src/test/` / iOS `Tests/BlinkIMTests/` (`XCTest`) | 纯函数、路径清洗、加密原语、排序/格式化、Android `Controller` 与 iOS `Store`/`Coordinator` 状态流（Fake/Mock 引擎） | < 1s |
| **L2 契约测试** | `blink-core` / `blink-store` / `blink-ffi` | 协议帧编解码兼容、SQLite Schema 迁移、FTS5 中文检索、FFI 强类型映射（Kotlin & Swift 绑定一致性） | < 2s |
| **L3 端到端集成测试** | `crates/blink-sdk/tests/` | 多节点真实 QUIC 传输、配对、群组轮换、TOTP 同步、Quick Drop 零存储与不提权断言 | < 10s |
| **L4 性能回归门禁** | `crates/blink-bench` | 加密、冷启动、16/64 MiB 传输、FTS5 延迟（阈值 `≤ 15%` 退化） | CI 定期/PR |

---

## 3. 分层架构与模块化规范

### 3.1 严格单向依赖图（禁止循环依赖）

```text
                ┌──────────────────────────┐
                │        blink-core        │  纯领域模型、ID、HLC、协议帧、错误
                └────┬─────┬──────┬────┬───┘
                     │     │      │    │
       ┌─────────────┘     │      │    └──────────────┐
       ▼                   ▼      ▼                   ▼
 blink-crypto         blink-store blink-net     blink-clipboard
 (密码学/TOTP/备份)   (SQLite/FTS) (QUIC/mDNS)   (剪贴板防回环)
       └─────────────┬─────┴──────┴────┬──────────────┘
                     ▼                 ▼
                ┌──────────────────────────┐
                │        blink-sdk         │  无头业务引擎、子服务编排、状态机
                └──────┬────────────┬──────┘
                       ▼            ▼
                  blink-ffi     blink-app (+ blink-i18n)
                 (UniFFI桥接)   (桌面端 cpui UI)
                 ┌─────┴─────┐
                 ▼           ▼
          mobile/android  mobile/ios
         (Kotlin Compose) (SwiftUI / SPM)
```

### 3.2 各 Crate 与端侧模块拆分标准（200–500 行/文件）

#### A. `crates/blink-core/src/`
- `lib.rs`：模块声明与 `pub use` 汇总（< 100 行）
- `error.rs`：`BlinkError` 与 `BlinkResult`
- `ids.rs`：`DeviceId`、`ConversationId`、`MessageId`、`HlcTimestamp`
- `device.rs`：`DeviceInfo`、`TrustLevel`、`PlatformOs`、`PairingQrPayload`
- `chat.rs`：`ConversationSummary`、`MessageBody`、`MessageView`、`SearchHit`
- `transfer.rs`：`BlobRecord`、`BlobStorageStats`、`BlobGcReport`
- `totp.rs`：`TotpEntry`、`TotpCodeView`、`TotpImportReport`
- `quick_drop.rs`：`QuickDrop*` 类型与状态枚举
- `protocol.rs`：`ControlFrame`、`BlinkEvent`

#### B. `crates/blink-store/src/`
- `lib.rs`：`BlinkStore` 初始化、静态加密加解密封装、事务辅助
- `schema.rs` & `migrations.rs`：DDL 与版本迁移
- `fts.rs`：内存 FTS5 + CJK bigram 索引与查询
- `devices.rs` / `conversations.rs` / `messages.rs` / `blobs.rs` / `clipboard.rs` / `totp.rs` / `self_cluster.rs`：按表域独立 DAO，单文件控制在 200–450 行

#### C. `crates/blink-sdk/src/`
- `lib.rs`：薄门面 `BlinkClient`、`BlinkConfig`、`start()`/`shutdown()` 与 `pub use`（目标 < 400 行）
- `discovery.rs`：mDNS 发现、直连地址记忆、LAN IP 优选
- `pairing.rs`：SPAKE2 双向配对、QR 一键直连配对
- `messaging.rs`：单聊/群聊消息收发、Gossip 补齐、已读/撤回/反应
- `group.rs`：群成员管理、Epoch 密钥轮换与分发
- `clipboard.rs`：剪贴板自动同步与防回环调度
- `dispatch.rs`：`NetInbound` 控制帧与消息帧总路由
- `transfer/`：`mod.rs`、`sender.rs`、`receiver.rs`、`gc.rs`（将 1,472 行拆分为 4 个 300–400 行文件）
- `quick_drop/`：`mod.rs`、`sender.rs`、`receiver.rs`、`protocol.rs`、`path_guard.rs`（将 1,653 行拆分为 5 个 250–400 行文件）
- `totp/`：`mod.rs`、`sync.rs`、`backup.rs`
- `self_cluster/`：`mod.rs`、`roster.rs`、`voucher.rs`
- `crates/blink-sdk/tests/`：独立集成测试目录（`common/mod.rs` + 按域拆分的 `*_test.rs`）

#### D. `crates/blink-ffi/src/`
- `lib.rs`：UniFFI scaffolding 入口
- `enums.rs`：强类型 `#[derive(uniffi::Enum)]`（替代所有裸 `u8` 状态码）
- `records.rs`：`Ffi*` Record 定义
- `mappers.rs`：`blink-core` ↔ `Ffi*` 双向转换与测试
- `events.rs`：`FfiBlinkEvent` 与 `ListenerBridge`
- `client/`：`mod.rs`、`chat.rs`、`devices.rs`、`totp.rs`、`quick_drop.rs`

#### E. `crates/blink-app/src/`（桌面端）
- `lib.rs`：窗口宿主、快捷键、全局路由与拖拽入口（< 450 行）
- `state/`：`mod.rs`、`chat_state.rs`、`totp_state.rs`、`quick_drop_state.rs`、`media_cache.rs`、`event_loop.rs`
- `components/`：桌面端可复用 UI 组件库（见第 5 节）
- `views/chat/`：`mod.rs`、`sidebar.rs`、`message_list.rs`、`bubble.rs`、`composer.rs`、`drawer.rs`、`context_menu.rs`
- `views/quick_drop/`：`mod.rs`、`peer_list.rs`、`transfer_list.rs`
- `views/devices.rs`、`views/clipboard.rs`、`views/totp.rs`、`views/settings/`
- `dialogs/`：`mod.rs`、`pairing.rs`、`group.rs`、`totp_backup.rs`、`preview.rs`

#### F. `mobile/android/app/src/main/java/dev/blinkim/android/`
- `engine/`：`BlinkEngineGateway.kt`（抽象接口）+ `UniFfiBlinkGateway.kt`（真实实现）
- `controllers/`：`ChatController.kt`、`DevicePairingController.kt`、`TotpController.kt`、`QuickDropController.kt`、`FileTransferController.kt`
- `state/`：`BlinkUiState.kt`（聚合 `ChatUiState`、`DevicesUiState`、`TotpUiState`、`QuickDropUiState`）
- `ui/i18n/`：`BlinkStrings.kt` + `StringsZhCn.kt` / `StringsEnUs.kt` / `StringsJaJp.kt` / `StringsKoKr.kt`
- `ui/components/`：按组件职责拆分原子与复合组件（见第 5 节）
- `ui/screens/chat/`：`ChatDetailScreen.kt`、`MessageBubble.kt`、`ChatComposer.kt`、`AttachmentCards.kt`
- `ui/screens/totp/`：`TotpScreen.kt`、`TotpEntryCard.kt`、`TotpBackupSheet.kt`、`TotpManualDialog.kt`
- `ui/screens/quickdrop/`：`QuickDropScreen.kt`、`QuickDropPeerRow.kt`、`QuickDropSessionCard.kt`

#### G. `mobile/ios/Sources/BlinkIM/` & `mobile/ios/Tests/BlinkIMTests/`（iOS SwiftUI）
- `Engine/`：`BlinkEngineGateway.swift`（`protocol BlinkEngineGateway: Sendable`）+ `UniFfiBlinkGateway.swift` + `BlinkIosBridge.swift`（Keychain / Pasteboard 适配器）
- `Stores/`：将现有 835 行 `BlinkViewModel.swift` 拆分为薄聚合根 `BlinkViewModel.swift`（≤ 250 行，负责生命周期与事件分发）+ 分域 Store/Controller：`ChatStore.swift`、`DevicesStore.swift`、`TotpStore.swift`、`QuickDropStore.swift`、`ClipboardStore.swift`
- `Theme/`：仅保留 L0 Design Tokens（`BlinkPalette.swift`、`BlinkTypography.swift`，将原 775 行 `BlinkTheme.swift` 中的视觉组件剥离至 `Components/`）
- `Components/`：L1 原子组件（`BlinkGlassCard.swift`、`BlinkBackdrop.swift`、`BlinkStatusBadge.swift`、`BlinkAvatar.swift`、`BlinkSheetHeader.swift`）
- `I18n/`：将 532 行 `BlinkStrings.swift` 拆分为协议/键定义 `BlinkStrings.swift` + 按语种分文件 `StringsZhCn.swift` / `StringsEnUs.swift` / `StringsJaJp.swift` / `StringsKoKr.swift`
- `Views/Chat/`：将 850 行 `ChatDetailView.swift` 拆分为 `ChatDetailView.swift`、`MessageBubbleView.swift`、`ChatComposerView.swift`、`ChatAttachmentCard.swift`
- `Views/Toolbox/`：`ToolboxRegistry.swift`（与 Desktop / Android 对齐的声明式注册表）+ `ToolboxView.swift`
- `Views/`：`ChatListView.swift`、`DevicesView.swift`、`QuickDropView.swift`、`TotpView.swift`、`ClipboardView.swift`、`SettingsView.swift`、`RootTabView.swift`、`Helpers/`
- `Tests/BlinkIMTests/`：新增 SwiftPM / XcodeGen `BlinkIMTests` 单元测试目标，通过 `MockBlinkEngineGateway` 覆盖各 Store 状态流转与纯函数逻辑

---

## 4. 接口化与契约规范

### 4.1 Rust 内部 Trait 隔离
- **存储接口（Repository Pattern）**：在 `blink-core` 或 `blink-sdk` 内部定义细粒度 Trait（`DeviceRepository`、`MessageRepository`、`BlobRepository`、`TotpRepository`），`BlinkStore` 实现它们。子服务只依赖所需 Repository，避免跨表耦合，同时允许 L1 单测注入内存 Fake。
- **平台适配器（`PlatformAdapters`）**：保持现有 `PlatformAdapters` Trait 负责身份私钥存储与系统剪贴板读写，严禁在 `blink-sdk` 内部散落 `#[cfg(target_os = ...)]` 绕过适配器直接操作平台特有 API。
- **工具箱子引擎统一接口**：所有独立工具（Clipboard、TOTP、QuickDrop 及未来 Snippets）统一收敛为自有状态与帧处理方法的子服务，由 `dispatch.rs` 路由调用，禁止再向 `BlinkClient` 顶层平铺业务私有锁和缓存字段。

### 4.2 跨端 FFI 强类型契约
- **消灭魔法数**：`TrustLevel`、`ConversationType`、`DeliveryState`、`QuickDropReceivePolicy`、`QuickDropDirection`、`QuickDropStatus`、`TotpAlgorithm` 全部导出为 `#[derive(uniffi::Enum)]`，同步生成强类型的 Kotlin 与 Swift 枚举。
- **结构化错误**：`FfiBlinkError` 按错误类别区分变体（`InvalidInput`、`PeerOffline`、`Unauthorized`、`Storage`、`Io`、`Cancelled`），便于三端精确做国际化错误提示，而非直接展示英文内部字符串。
- **兼容性纪律**：`ControlFrame` 新增变体只能追加到枚举末尾；`#[serde(default)]` 保护新增可选字段。

### 4.3 移动端（Android & iOS）接口化与可测试性
- **Android**：引入 `BlinkEngineGateway` 接口包裹 `FfiBlinkClient`，各 `Controller` 仅依赖 `BlinkEngineGateway` 与 `CoroutineDispatcher`；`src/test/` 使用 `FakeBlinkEngineGateway` + `kotlinx-coroutines-test` 编写秒级纯 JVM 单元测试。
- **iOS**：引入 `protocol BlinkEngineGateway: Sendable` 包裹 `FfiBlinkClient`（实现类 `UniFfiBlinkGateway`），各分域 `Store`（`@MainActor`）仅依赖协议接口；在 `Package.swift` 与 `project.yml` 中配置 `BlinkIMTests` target，使用 `MockBlinkEngineGateway` 编写纯 Swift `XCTest`（无需真机或签名即可在 macOS/模拟器跑通）。

---

## 5. UI 组件化规范（Desktop + Android + iOS）

桌面端（`cpui`）、Android（Compose）与 iOS（SwiftUI）统一实行 **三层原子化组件体系** + **单向数据流（UDF）**：

### 5.1 三层组件分层

| 层级 | Desktop (`crates/blink-app/src/`) | Android (`mobile/android/.../ui/`) | iOS (`mobile/ios/Sources/BlinkIM/`) | 职责约束 |
|---|---|---|---|---|
| **L0 Design Tokens** | `theme.rs` (`DshPalette`) | `theme/BlinkTheme.kt` (`DshPalette`) | `Theme/BlinkPalette.swift` (`BlinkPalette`) | 颜色、毛玻璃渐变、圆角、阴影、字号，禁止在视图中硬编码色值。 |
| **L1 Primitives（原子组件）** | `components/glass.rs`、`badge.rs`、`button.rs`、`empty_state.rs` | `components/GlassSurface.kt`、`GlassHeader.kt`、`StatusBadge.kt`、`GlassDialog.kt` | `Components/BlinkGlassCard.swift`、`BlinkBackdrop.swift`、`BlinkStatusBadge.swift`、`BlinkAvatar.swift` | 纯无状态视觉基元，单文件 ≤ 300 行，不含业务枚举判断。 |
| **L2 Feature Components（业务组件）** | `views/<domain>/<part>.rs` | `screens/<domain>/<Part>.kt` | `Views/<Domain>/<Part>View.swift` | 组合原子组件渲染单一业务卡片（如设备项、传输卡片、消息气泡、收件横幅），只接收不可变快照 + 回调函数。 |

### 5.2 UI 层严禁越界规则
1. **单向数据流（UDF）**：视图只消费只读状态快照（`&QuickDropUiState` / `QuickDropUiState` / SwiftUI `Store` 只读属性），通过回调/意图方法向上传递用户操作，禁止在渲染函数或 SwiftUI `body` 内直接读写文件、操作 Keychain/Pasteboard 或调用底层 FFI。
2. **三端一致的声明式工具箱注册表**：Android 沿用 `ToolboxRegistry`；Desktop 与 iOS 同步引入 `ToolboxRegistry` 描述符表统一管理图标、名称、在线角标与路由跳转，新增工具箱能力零侵入主路由。
3. **无障碍与多语言强制**：所有图标按钮必须配置 `tooltip`（桌面）、`contentDescription`（Android）或 `.accessibilityLabel(...)`（iOS）；禁止在 UI 中硬编码中文/英文文案，必须同步补齐 `zh-CN`、`en-US`、`ja-JP`、`ko-KR` 四语词条。

---

## 6. 工程化与 CI 质量门禁

### 6.1 `xtask` 工程脚本扩展
在现有 `xtask/`（目前含 `gen-icons`）中新增两项检查命令：
- `cargo run -p xtask -- check-loc`：扫描所有手写 `.rs` / `.kt` / `.swift` 文件，校验 `≤ 500` 行上限与存量文件棘轮基线。
- `cargo run -p xtask -- check-bindings`：校验 `mobile/android/generated/uniffi/blink_ffi/blink_ffi.kt` 与 `mobile/ios/generated/blink_ffi.swift` 均与当前 `crates/blink-ffi` 源码一致，防止双端 FFI 漂移。

### 6.2 CI 门禁流水线（`.github/workflows/ci.yml`）
每次 PR / Push 自动执行：
1. **静态与规范门禁**：`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo run -p xtask -- check-loc`、`cargo run -p xtask -- check-bindings`。
2. **Rust 全量测试**：`cargo test --workspace`（涵盖 L1 + L2 + L3）。
3. **Android 构建与单测**：`./gradlew :app:testDebugUnitTest :app:assembleDebug`（后续可接入 `ktlintCheck`）。
4. **iOS 构建与单测（macOS Runner，无签名）**：`xcodebuild test -project mobile/ios/BlinkIM.xcodeproj -scheme BlinkIM -destination 'platform=iOS Simulator,name=iPhone 16' CODE_SIGNING_ALLOWED=NO`（或纯逻辑 `swift test`）。
5. **性能回归卡点**：复用 `scripts/run-benchmarks.sh --compare <baseline.json> --threshold 15`。

---

## 7. 渐进式重构实施路线图（零破坏、分 PR 落地）

| 阶段 | 目标范围 | 核心产出 | 验收门禁 |
|---|---|---|---|
| **M0 基建先行** | `xtask/`、`docs/specs/`、`.github/workflows/ci.yml` | 落地 `xtask check-loc`（覆盖 `.rs`/`.kt`/`.swift` 与存量棘轮基线）与 Spec 模板 | CI 新增行数与 clippy 门禁通过 |
| **M1 Rust 引擎与存储拆分** | `blink-core`、`blink-store`、`blink-sdk` | 拆分 `blink-core/src/*`、`blink-store/src/*`、`blink-sdk/src/*` 与 `blink-sdk/tests/*`；单文件全部 ≤ 500 行 | `cargo test --workspace` 全绿，零告警 |
| **M2 FFI 强类型接口化** | `blink-ffi`、`mobile/android/generated/`、`mobile/ios/generated/` | `blink-ffi` 拆分并全面升级 `uniffi::Enum` + 结构化错误；同步重新生成 Kotlin & Swift 绑定；新增 `xtask check-bindings` | Rust + Android + iOS 消灭裸 `u8` 状态码，绑定一致 |
| **M3 桌面端状态与组件化** | `crates/blink-app` | 拆分 `state/*`、`components/*`、`views/chat/*`、`views/quick_drop/*`、`dialogs/*`，引入桌面端 `ToolboxRegistry` | `blink-app` 所有手写文件 ≤ 500 行，单测全绿 |
| **M4 Android Controller 与 UI 组件化** | `mobile/android/app` | 抽离 `BlinkEngineGateway` + 5 个 `Controller` + 分域 `UiState`；拆分 `ChatDetailScreen`、`TotpScreen`、`BlinkI18n`、`GlassComponents`；补齐 Controller 协程单测 | Android 所有手写文件 ≤ 500 行，`:app:testDebugUnitTest` + `:app:assembleDebug` 全绿 |
| **M5 iOS Gateway/Store 与 UI 组件化** | `mobile/ios/` | 抽离 `BlinkEngineGateway` 协议 + 5 个分域 `Store`；拆分 `ChatDetailView`、`BlinkTheme`（L0/L1 分离）、`BlinkStrings`；引入 `ToolboxRegistry`；在 `Package.swift`/`project.yml` 补齐 `BlinkIMTests` 单元测试目标 | iOS 所有手写 Swift 文件 ≤ 500 行，`BlinkIMTests` 全绿，无签名 Simulator 构建通过 |
