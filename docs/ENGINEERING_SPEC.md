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

### 全仓零超标基线（Zero-Legacy Ratchet）
所有历史超大文件已完成重构清零，`xtask/loc_baseline.txt` 当前为 **0 条历史豁免项**，全仓库所有手写 `.rs` / `.kt` / `.swift` 文件均严格满足 `≤ 500` 行红线：
1. **新建与修改文件**一律严格限制 `≤ 500` 行，禁止向 `xtask/loc_baseline.txt` 重新引入豁免条目。
2. 每次提交前须通过 `cargo run -p xtask -- check-loc` 校验。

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
                  blink-ffi     blink-app (+ blink-i18n, blink-webdav)
                 (UniFFI桥接)   (桌面端 cpui 0.4.3 UI)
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
- `backup.rs`：`AppBackupScope`、`AppRestoreMode`、`AppBackupSummary`、`AppRestoreReport` 与默认备份文件名
- `protocol.rs`：`ControlFrame`、`BlinkEvent`（含 `AppBackupRestored`）

#### B. `crates/blink-crypto/src/`、`crates/blink-net/src/`、`crates/blink-store/src/` 与工具 crate
- `blink-crypto/src/`：`lib.rs`（设备身份/ECDH/SPAKE2 门面）、`group.rs`（群 Epoch 密钥管理）、`chunk.rs`（`FileChunkCipher` 与流式哈希）、`backup_v2/{mod.rs, writer.rs, reader.rs, tests.rs}`（`BLINKBK2` 流式 AEAD 编解码）、`totp/{mod.rs, otpauth.rs, migration.rs, tests.rs}`
- `blink-net/src/`：`lib.rs`（QUIC 端点与节点管理）、`stream.rs`（拆分通道流编解码）、`discovery.rs`（mDNS + UDP 广播发现）、`tls.rs`（自签证书与校验）、`tests.rs`
- `blink-store/src/`：`lib.rs`（初始化、二进制静态加密与事务辅助）、`schema.rs` & `migrations.rs`、`fts.rs`（内存 FTS5 + 异步水合）、`backup/`（跨密钥逻辑导出与事务重密封导入）、`devices.rs` / `conversations.rs` / `messages.rs` / `blobs.rs` / `clipboard.rs` / `totp.rs` / `self_cluster.rs`
- `blink-bench/src/`：`main.rs`、`harness.rs`、`bench_crypto.rs`、`bench_store.rs`、`bench_store_fixture.rs`、`bench_net.rs`、`bench_sdk.rs`、`bench_app.rs`
- `xtask/src/`：`main.rs`、`check_loc.rs`、`check_bindings.rs`、`lucide_icons/{mod.rs, render_rust.rs, render_kotlin.rs}`

#### C. `crates/blink-sdk/src/`
- `lib.rs`：薄门面 `BlinkClient`、`BlinkConfig`、`start()`/`shutdown()` 与 `pub use`（目标 < 400 行）
- `discovery.rs`：mDNS 发现、直连地址记忆、LAN IP 优选
- `pairing/`：SPAKE2 双向配对、QR 一键直连配对
- `messaging.rs`：单聊/群聊消息收发、Gossip 补齐、已读/撤回/反应
- `group.rs`：群成员管理、Epoch 密钥轮换与分发
- `clipboard.rs`：剪贴板自动同步与防回环调度
- `dispatch/`：`NetInbound` 控制帧与消息帧总路由
- `transfer/`：`mod.rs`、`sender.rs`、`receiver.rs`、`gc.rs`（将 1,472 行拆分为 4 个 300–400 行文件）
- `quick_drop/`：`mod.rs`、`sender.rs`、`receiver.rs`、`protocol.rs`、`path_guard.rs`（将 1,653 行拆分为 5 个 250–400 行文件）
- `totp/`：`mod.rs`、`sync.rs`（2FA TOTP 与 SelfCluster 同步）
- `backup/`：`mod.rs`、`blob_io.rs`、`restore_replace.rs`、`tests.rs`（应用级加密备份导出、预览、合并与离线替换）
- `self_cluster/`：`mod.rs`、`roster.rs`、`voucher.rs`
- `crates/blink-sdk/tests/`：独立集成测试目录（`common/mod.rs` + 按域拆分的 `*_test.rs`）

#### D. `crates/blink-ffi/src/`
- `lib.rs`：UniFFI scaffolding 入口
- `enums.rs`：强类型 `#[derive(uniffi::Enum)]`（替代所有裸 `u8` 状态码）
- `records.rs`：`Ffi*` Record 定义
- `mappers.rs`：`blink-core` ↔ `Ffi*` 双向转换与测试
- `events.rs`：`FfiBlinkEvent` 与 `ListenerBridge`
- `client/`：`mod.rs`、`chat.rs`、`devices.rs`、`totp.rs`、`quick_drop.rs`、`backup.rs`

#### E. `crates/blink-app/src/`（桌面端）
- `lib.rs` & `app_shell.rs`：窗口宿主、快捷键、全局路由、托盘集成与拖拽入口
- `toolbox.rs` & `desktop_prefs.rs`：桌面端工具箱声明式注册表与本地偏好（含 `close_to_background`、`last_backup_dir`）
- `desktop_os/`：`mod.rs`、`macos.rs`、`windows.rs`、`windows_tray.rs`、`linux_tray.rs`、`share_ipc.rs`、`share_menu.rs`、`updater.rs`、`tests.rs`（Linux 端支持 `$APPIMAGE` 路径解析与安全更新回退）
- Linux 打包资产：`packaging/linux/blinkim.desktop` 与 `scripts/build-linux-appimage.sh`（支持 AppImage 与 `.tar.gz` 发布）
- `state/`：`mod.rs`、`chat.rs`、`events.rs`、`media.rs`、`quick_drop_and_qr.rs`、`webdav.rs`、`app_backup.rs`、`formatters.rs`、`os_helpers.rs`、`tests.rs`
- `components/`：桌面端可复用 UI 组件库（见第 5 节）
- `views/chat/`：`mod.rs`、`sidebar.rs`、`message_list.rs`、`bubble.rs`、`composer.rs`、`drawer.rs`、`context_menu.rs`、`system_row.rs`（含回到底部未读角标胶囊）
- `views/quick_drop/`、`views/totp/`、`views/webdav/`、`views/settings/`
- `views/devices.rs`、`views/clipboard.rs`
- `dialogs/`：`mod.rs`、`group_and_chat.rs`、`pairing_and_backup.rs`、`app_backup.rs`、`image_preview.rs`、`totp.rs`

#### F. `mobile/android/app/src/main/java/dev/blinkim/android/`
- `BlinkEngineGateway.kt`（抽象接口 + `FfiBlinkEngineGateway` 实现）与薄 `BlinkViewModel.kt`
- 领域控制器：`ChatController.kt`、`DevicesController.kt`、`TotpController.kt`、`QuickDropController.kt`、`ClipboardController.kt`、`AppBackupController.kt`
- `BlinkUiModels.kt` & `BlinkEventCoordinator.kt`：状态快照与事件分发
- `ui/i18n/`：`BlinkI18n.kt` + `BlinkStringsZh.kt` / `BlinkStringsEn.kt` / `BlinkStringsJa.kt` / `BlinkStringsKo.kt`
- `ui/components/`：按组件职责拆分原子与复合组件（见第 5 节）
- `ui/screens/`：`ChatDetailScreen`、`TotpScreen`、`QuickDropScreen`、`SettingsScreen`、`AppBackupDialog.kt` 等

#### G. `mobile/ios/Sources/BlinkIM/` & `mobile/ios/Tests/BlinkIMTests/`（iOS SwiftUI）
- `Engine/`：`BlinkEngineGateway.swift`（`protocol BlinkEngineGateway: Sendable`）+ `UniFfiBlinkGateway` + `BlinkIosBridge.swift`（Keychain / Pasteboard 适配器）
- `Stores/`：薄聚合根 `Models/BlinkViewModel.swift` + 分域 Store：`ChatStore.swift`、`DevicesStore.swift`、`TotpStore.swift`、`QuickDropStore.swift`、`ClipboardStore.swift`、`AppBackupStore.swift`
- `Theme/`：仅保留 L0 Design Tokens（`BlinkPalette.swift`、`BlinkTypography.swift`，将原 775 行 `BlinkTheme.swift` 中的视觉组件剥离至 `Components/`）
- `Components/`：L1 原子组件（`BlinkGlassCard.swift`、`BlinkBackdrop.swift`、`BlinkStatusBadge.swift`、`BlinkAvatar.swift`、`BlinkSheetHeader.swift`）
- `I18n/`：将 532 行 `BlinkStrings.swift` 拆分为协议/键定义 `BlinkStrings.swift` + 按语种分文件 `StringsZhCn.swift` / `StringsEnUs.swift` / `StringsJaJp.swift` / `StringsKoKr.swift`
- `Views/Chat/`：将 850 行 `ChatDetailView.swift` 拆分为 `ChatDetailView.swift`、`MessageBubbleView.swift`、`ChatComposerView.swift`、`ChatAttachmentCard.swift`
- `Views/Toolbox/`：`ToolboxRegistry.swift`（与 Desktop / Android 对齐的声明式注册表）+ `ToolboxView.swift`
- `Views/`：`ChatListView.swift`、`DevicesView.swift`、`QuickDropView.swift`、`TotpView.swift`、`ClipboardView.swift`、`SettingsView.swift`、`RootTabView.swift`、`Helpers/`
- `Share/` & `ShareExtension/`：App Group（`group.dev.blinkim.ios`）共享队列与偏好同步（`BlinkShareHandoff.swift`）、主 App `ShareHandoffSheet.swift` 及独立 `BlinkIMShareExtension` 扩展目标
- `Tests/BlinkIMTests/`：新增 SwiftPM / XcodeGen `BlinkIMTests` 单元测试目标，通过 `MockBlinkEngineGateway` 覆盖各 Store 状态流转与纯函数逻辑

#### H. `website/`（静态官网与文档发布）
- 中英双语静态站点（`website/index.html`、`website/zh/index.html`、`website/llms.txt`），通过 `scripts/build-website.sh` 复用 `assets/screenshots/` 与 `assets/` 图标单一数据源生成 `_site/` 并经 GitHub Pages 部署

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

### 6.1 `xtask` 工程脚本命令
`xtask/` 统一封装以下工程检查与代码生成任务：
- `cargo run -p xtask -- ci`：本地一键运行完整 Rust 门禁（`check-loc` + `check-bindings` + `cargo clippy --workspace --all-targets -- -D warnings` + `cargo test --workspace`）。
- `cargo run -p xtask -- check-loc`（可选 `--update-baseline`）：扫描所有手写 `.rs` / `.kt` / `.swift` 文件，校验 `≤ 500` 行上限（当前基线为 0 豁免）。
- `cargo run -p xtask -- check-bindings` / `gen-bindings`：校验或重新生成 `mobile/android/generated/uniffi/blink_ffi/blink_ffi.kt` 与 `mobile/ios/generated/blink_ffi.swift`，防止双端 FFI 漂移。
- `cargo run -p xtask -- gen-icons`：统一生成 Lucide Rust / Kotlin 图标绑定。

### 6.2 CI 门禁流水线与本地验证
1. **静态与规范门禁**：`cargo run -p xtask -- ci`（涵盖 `check-loc`、`check-bindings`、`clippy -D warnings`、Rust 全量测试）。
2. **Android 构建与单测**：`gradle -p mobile/android :app:testDebugUnitTest :app:assembleDebug`。
3. **iOS 构建与单测（macOS，无签名）**：`xcodebuild test -project mobile/ios/BlinkIM.xcodeproj -scheme BlinkIM -destination 'platform=iOS Simulator,name=iPhone 16' CODE_SIGNING_ALLOWED=NO`（在受限沙盒环境构建测试目标时可使用 `build-for-testing` 并按需附加 `OTHER_SWIFT_FLAGS='$(inherited) -Xfrontend -disable-sandbox'`）。
4. **性能回归卡点（本地按需）**：`./scripts/run-benchmarks.sh --compare <baseline.json> --threshold 15`。

---

## 7. 重构实施路线图与完成状态（M0–M5 + 历史文件清零全部完成）

| 阶段 | 状态 | 目标范围 | 核心产出与验收 |
|---|---|---|---| 
| **M0 基建先行** | ✅ 已完成 | `xtask/`、`docs/specs/`、`.github/workflows/ci.yml` | 落地 `xtask check-loc`（覆盖 `.rs`/`.kt`/`.swift`）与 Spec 模板，CI 接入行数与 clippy 门禁 |
| **M1 Rust 引擎与存储拆分** | ✅ 已完成 | `blink-core`、`blink-store`、`blink-sdk` | 拆分 `blink-core/src/*`、`blink-store/src/*`、`blink-sdk/src/*` 与 `blink-sdk/tests/*`；单文件全部 ≤ 500 行 |
| **M2 FFI 强类型接口化** | ✅ 已完成 | `blink-ffi`、`mobile/android/generated/`、`mobile/ios/generated/` | `blink-ffi` 拆分并全面升级 `uniffi::Enum` + 结构化错误；同步重新生成 Kotlin & Swift 绑定；落地 `xtask check-bindings` |
| **M3 桌面端状态与组件化** | ✅ 已完成 | `crates/blink-app` | 拆分 `state/*`、`components/*`、`views/chat/*`、`views/quick_drop/*`、`dialogs/*`，引入桌面端 `toolbox.rs` |
| **M4 Android Controller 与 UI 组件化** | ✅ 已完成 | `mobile/android/app` | 抽离 `BlinkEngineGateway` + 5 个 `Controller` + 分域 `UiState`；拆分 `ChatDetailScreen`、`TotpScreen`、`BlinkI18n`、`ui/components/`；补齐 `BlinkControllersTest` 协程单测 |
| **M5 iOS Gateway/Store 与 UI 组件化** | ✅ 已完成 | `mobile/ios/` | 抽离 `BlinkEngineGateway` 协议 + 5 个分域 `Stores/`；拆分 `Views/Chat/`、`Theme/BlinkPalette.swift` + `Components/`、`I18n/`；引入 `BlinkToolboxRegistry`；补齐 `Tests/BlinkIMTests/` 与无签名 Simulator `build-for-testing` |
| **历史文件清零** | ✅ 已完成 | `blink-crypto`、`blink-net`、`blink-bench`、`xtask` | 拆分最后 5 个底层历史超标文件，`xtask/loc_baseline.txt` 归零，新增 `AGENTS.md` |
