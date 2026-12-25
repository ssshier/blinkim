# Feature Spec: 跨平台应用自动更新（Desktop & Android）

- **日期**：2026-12-25
- **状态**：Implemented（Desktop / Android / FFI / xtask / CI 全链路已实现并通过三端自动化测试；首次正式发布前需运行 `cargo run -p xtask -- gen-update-key` 生成生产签名密钥并写入 `BUILTIN_TRUSTED_UPDATE_KEYS` 与 CI Secret `UPDATE_SIGNING_KEY_HEX`）
- **关联 Milestone / Issue**：`v0.3.0`（桌面端与 Android 分发升级体验）

---

## 1. 目标与非目标（Goals / Non-Goals）

### Goals
- 为 **Windows（x86_64）、macOS（arm64）、Linux（x86_64）与 Android（Universal APK）** 提供一套统一、轻量、安全可控的应用内更新机制。
- **核心逻辑下沉共享**：在 `blink-sdk/src/updater/` 实现统一的更新状态机、`latest.json` Ed25519 验签、HTTPS 异步分片下载、SHA-256 完整性校验、`updates/pending.json` 暂存与防死循环熔断，并通过 `blink-ffi` 暴露给 Android 复用。
- **端到端防篡改与防降级**：
  - 使用独立签名文件 `latest.json.sig` 对 `latest.json` 原始字节执行 Ed25519 验签（公钥硬编码进二进制，预留 `key_id` 支持轮换）。
  - 下载完成与真正执行安装前执行**两次 SHA-256 校验**（防 TOCTOU 篡改），并强制校验目标版本严格大于当前版本（防降级攻击）。
- **无打扰体验与局域网友好**：
  - 发现新版仅在设置入口展示轻量红点/提示横幅，绝不弹窗抢焦点。
  - 后台异步下载，支持取消，不阻塞聊天与文件传输。
  - 点击「立即重启」立刻退出并安装后拉起新版；点击「稍后」仅在**正常退出时**静默安装（启动时绝不强行打断用户进入主界面）。
  - 纯局域网/离线环境下自动检查静默失败；不发送任何设备指纹、账号或遥测数据。

### Non-Goals
- **不做** iOS 自下载/自安装（受限于苹果沙盒与分发政策，iOS 端隐藏自更新安装能力，最多仅提供只读版本检查或跳转 Releases 页面）。
- **不做** 后台静默强制安装（不经用户点击「更新」绝不主动下载安装包；Android 严格遵守系统安装器一次确认机制）。
- **不做** 二进制差分补丁（bsdiff / zstd delta），首期统一使用全量发行包，保证跨平台复杂度可控。
- **不引入** OpenSSL 等原生 C/TLS 依赖（HTTP 客户端必须复用 `rustls` + `ring`，保证 Android NDK 与多端交叉编译零阻力）。

---

## 2. 领域模型、清单格式与 FFI 契约

### 2.1 远端更新清单（`latest.json` + `latest.json.sig`）

发布流水线在 `publish-release` 阶段按实际构建产物动态生成 `latest.json`，并用离线/CI Secret 保管的 Ed25519 私钥对 **`latest.json` 原始 UTF-8 字节**生成 Base64 编码的独立签名 `latest.json.sig`（避免 JSON 重序列化差异）：

```json
{
  "schema_version": 1,
  "key_id": "blinkim-release-2026-01",
  "version": "0.3.0",
  "published_at": "2026-12-30T10:00:00Z",
  "release_notes": {
    "zh-CN": "支持应用内自动更新与多项跨端体验优化。",
    "en-US": "Adds in-app auto-update and cross-platform polish.",
    "ja-JP": "アプリ内自動アップデートと各プラットフォームの改善を追加しました。",
    "ko-KR": "인앱 자동 업데이트 및 크로스 플랫폼 개선 사항을 추가했습니다."
  },
  "platforms": {
    "windows-x86_64": {
      "url": "https://github.com/ssshier/blinkim/releases/download/v0.3.0/BlinkIM-0.3.0-windows-x86_64-setup.exe",
      "sha256": "<64-hex>",
      "size_bytes": 18245120,
      "min_version": "0.2.0"
    },
    "macos-arm64": {
      "url": "https://github.com/ssshier/blinkim/releases/download/v0.3.0/BlinkIM-0.3.0-macos-arm64.zip",
      "sha256": "<64-hex>",
      "size_bytes": 11520400,
      "min_version": "0.2.0"
    },
    "linux-x86_64": {
      "url": "https://github.com/ssshier/blinkim/releases/download/v0.3.0/BlinkIM-0.3.0-linux-x86_64.tar.gz",
      "sha256": "<64-hex>",
      "size_bytes": 10840200,
      "min_version": "0.2.0"
    },
    "android-universal": {
      "url": "https://github.com/ssshier/blinkim/releases/download/v0.3.0/BlinkIM-0.3.0-android-universal.apk",
      "sha256": "<64-hex>",
      "size_bytes": 51200000,
      "version_code": 3,
      "min_version": "0.2.0"
    }
  }
}
```

> **约束**：
> - `platforms` 仅包含该次 Release 实际产出的目标平台（例如当前 `release.yml` 暂时关闭 macOS 时不写入 `macos-arm64`，避免空链接）。
> - 所有下载 `url` 必须为 `https://`（仅在自定义内网更新源显式允许时才可放宽测试，正式默认强制 HTTPS）。
> - 单文件大小上限硬限制 `MAX_UPDATE_ARTIFACT_BYTES = 256 MiB`。

### 2.2 新增领域类型（`blink-core/src/updater.rs`）

- `UpdatePlatform`：`WindowsX64 | MacosArm64 | LinuxX64 | AndroidUniversal`
- `UpdateReleaseInfo`：
  - `version: String`（SemVer，例如 `"0.3.0"`）
  - `published_at: String`
  - `release_notes: String`（已按当前语言选取，回退顺序：当前 locale → `en-US` → 首个条目）
  - `download_url: String`
  - `sha256_hex: String`
  - `size_bytes: u64`
  - `version_code: Option<u32>`（Android 专用）
- `PendingUpdateRecord`（序列化至 `updates/pending.json`）：
  - `version: String`
  - `version_code: Option<u32>`
  - `platform: UpdatePlatform`
  - `artifact_path: String`
  - `sha256_hex: String`
  - `size_bytes: u64`
  - `attempts: u32`（每次尝试安装前原子 +1，达到 `MAX_INSTALL_ATTEMPTS = 2` 后熔断跳过）
  - `created_at_ms: u64`
  - `last_error: Option<String>`
- `UpdateStatus`（核心 6 态，对外展示可折叠 `Checking` 为按钮加载态）：
  - `Idle`
  - `Checking { manual: bool }`
  - `Available { info: UpdateReleaseInfo }`
  - `Downloading { info: UpdateReleaseInfo, downloaded_bytes: u64, total_bytes: u64 }`
  - `ReadyToInstall { info: UpdateReleaseInfo, pending: PendingUpdateRecord }`
  - `Failed { manual: bool, message: String }`

### 2.3 事件与 FFI 契约变更

- **`BlinkEvent`**（严格追加至枚举末尾，保持 `bincode` 兼容）：
  - `UpdateStatusChanged { status: UpdateStatus }`
- **`blink-ffi`**（强类型 UniFFI 导出，禁止原始 `u8`）：
  - 新增 `#[derive(uniffi::Enum)]`：`FfiUpdatePlatform`、`FfiUpdateStateKind`（`Idle | Checking | Available | Downloading | ReadyToInstall | Failed`）。
  - 新增 `#[derive(uniffi::Record)]`：`FfiUpdateReleaseInfo`、`FfiPendingUpdate`、`FfiUpdateStatusSnapshot`。
  - `FfiBlinkClient` 新增方法：
    - `get_update_status() -> FfiUpdateStatusSnapshot`
    - `check_for_updates(manual: bool, current_version: String, current_version_code: Option<u32>) -> Result<(), FfiBlinkError>`
    - `start_update_download() -> Result<(), FfiBlinkError>`
    - `cancel_update_download()`
    - `prepare_verified_install() -> Result<FfiPendingUpdate, FfiBlinkError>`（执行安装前二次 SHA-256 校验、防降级校验与 `attempts += 1` 原子落盘）
    - `cleanup_updates_on_startup(current_version: String, current_version_code: Option<u32>)`
    - `set_update_manifest_url(url: Option<String>)`（可选自定义内网源）
  - 变更后运行 `cargo run -p xtask -- gen-bindings` 同步 Kotlin / Swift 绑定，并通过 `check-bindings` 校验。

---

## 3. 存储与生命周期

- **不修改 SQLite Schema**：更新元数据与暂存包全部独立落在 `<data_dir>/updates/`，与加密聊天库和受管 `blobs/` 严格隔离，不会被现有 Blob 配额 GC 误删。
- **目录文件布局**：
  - `<data_dir>/updates/<version>-<filename>.part`：下载中临时文件。
  - `<data_dir>/updates/<version>-<filename>`：通过 SHA-256 校验后由 `.part` 原子 `rename` 生成的最终安装包。
  - `<data_dir>/updates/pending.json`：通过写 `pending.json.tmp` → `fsync` → 原子 `rename` 落盘的待安装状态文件。
- **启动自清理（`cleanup_updates_on_startup`）**：
  1. 读取 `pending.json`（若 JSON 损坏直接删除并清空目录内孤立文件）。
  2. 若 `pending.version <= current_version`（Android 同时校验 `version_code <= current_version_code`），判定更新已生效，删除安装包与 `pending.json`。
  3. 若 `pending.attempts >= MAX_INSTALL_ATTEMPTS` 或目标安装包丢失，标记跳过并清理损坏暂存，保证主程序正常进入界面。
  4. 清理 `updates/` 中未被当前有效 `pending.json` 引用的残留 `.part` 或历史旧包。
- **取消/失败清理**：用户取消下载或网络校验失败时立即删除 `.part`，避免占用磁盘；若下载中断时保留 `.part`，下次同版本重试可按需支持 HTTP `Range` 续传或直接重下。

---

## 4. 状态机、安全边界与各端安装执行

### 4.1 状态流转

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Checking: 启动自动检查 / 手动检查
    Checking --> Idle: 无新版 或 自动检查网络失败(静默)
    Checking --> Failed: 手动检查失败(网络/验签/格式)
    Checking --> Available: 发现新版(验签通过且 version > current)
    Available --> Downloading: 点击「更新」
    Downloading --> Available: 用户取消下载(清理 .part)
    Downloading --> Failed: 下载中断 / 大小超限 / SHA-256 失败
    Downloading --> ReadyToInstall: 校验通过 & 原子写入 pending.json
    ReadyToInstall --> Idle: 启动检测到已升级完成 / 熔断清理
    Failed --> Checking: 点击「重试」
```

> **并发与重入保护**：
> - `UpdaterManager` 内部通过 `Mutex` + `CancellationToken` 保证同一时刻最多只有 1 个检查或下载任务在运行，重复点击直接幂等返回。
> - HTTP 请求头固定为通用最小集合（如 `User-Agent: BlinkIM-Updater`），**严禁携带 `device_id`、指纹、主机名或任意用户数据**。

### 4.2 触发时机策略（不打断启动）

- **点击「立即重启」**：
  1. 调用 `prepare_verified_install()`（二次校验 SHA-256、防降级、`attempts += 1`）。
  2. 先执行 `BlinkClient::shutdown()`（刷新 SQLite WAL、关闭 QUIC 套接字与 WebDAV 服务），再拉起平台安装器并带「安装后重启」标记，随后当前进程退出。
- **点击「稍后」**：
  - 仅在用户**正常退出应用**时（如托盘「退出」或关闭主窗口退出）检测存在有效 `pending.json` 且 `attempts == 0`，再执行静默安装（不自动拉起新版）。
  - **启动时不强行劫持退出**：若上次进程异常终止未完成安装，下次启动正常进入主界面，并在顶栏保留「新版本 vX.Y.Z 已就绪 · 立即重启」轻量横幅。

### 4.3 各端安装执行机制（OS 逻辑留在 UI / `desktop_os/`，不进入 `blink-sdk`）

| 平台 | 安装产物 | 执行策略与安全/回滚保障 |
| --- | --- | --- |
| **Windows (`x86_64`)** | `BlinkIM-<ver>-windows-x86_64-setup.exe` | 修改 [windows-installer.iss](file:///Users/zekee/mywork/blinkim/scripts/windows-installer.iss)：在 `[Run]` 新增条件项 `Check: ShouldAutoStart`（检测参数 `/AUTOSTART=1`，不加 `skipifsilent`）。BlinkIM 优雅退出前直接 `spawn`：`Setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /AUTOSTART=1`（退出时静默安装则不传 `/AUTOSTART=1`）。**禁止经由隐藏 `cmd.exe` 脚本中转**，避免杀软误报且自动适配用户自定义安装目录 `{app}`。 |
| **macOS (`arm64`)** | `BlinkIM-<ver>-macos-arm64.zip`（CI 与 `.dmg` 并行产出） | 由 `current_exe()` 反推当前 `.app` Bundle 路径（禁止硬编码 `/Applications/BlinkIM.app`）；先检测父目录写权限，不可写则降级打开下载目录提示手动覆盖。可写时拉起脱离父进程的短 shell 脚本：等待当前 PID 退出（超时保护 15s）→ `ditto -x -k` 解压到同目录 `BlinkIM.app.new` → `xattr -cr BlinkIM.app.new` → 原子切换 `mv BlinkIM.app BlinkIM.app.old && mv BlinkIM.app.new BlinkIM.app && rm -rf BlinkIM.app.old`（任何一步失败则回滚 `BlinkIM.app.old`）→ 若为「立即重启」则 `open` 拉起新版。 |
| **Linux (`x86_64`)** | `BlinkIM-<ver>-linux-x86_64.tar.gz` | 检测 `current_exe().parent()` 可写性（只读目录如 `/usr/local/bin` 则降级提示手动替换）。防 ZipSlip 校验后仅提取 `blink` 单文件至同目录 `.blink.update.tmp` 并设 `0755` → 原子 `rename` 覆盖原二进制 → 完成 `BlinkClient::shutdown()` 后拉起新进程并退出旧进程。 |
| **Android** | `BlinkIM-<ver>-android-universal.apk` | 在 [AndroidManifest.xml](file:///Users/zekee/mywork/blinkim/mobile/android/app/src/main/AndroidManifest.xml) 新增 `REQUEST_INSTALL_PACKAGES` 权限与仅暴露 `updates/` 子目录的 `FileProvider`（`res/xml/update_file_paths.xml`，严禁暴露整个 `filesDir`）。用户点击「安装」时：先查 `packageManager.canRequestPackageInstalls()`（未授权则跳转 `Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES` 授权页，返回后继续）→ 调用 `prepare_verified_install()` → 通过 `FileProvider.getUriForFile` + `Intent(ACTION_VIEW)` + `FLAG_GRANT_READ_URI_PERMISSION | FLAG_ACTIVITY_NEW_TASK` 唤起系统安装器（同 keystore 覆盖安装，保留全部本地数据）。 |

---

## 5. 模块归属与文件预算（≤ 500 行/文件）

| 端侧 / Crate | 文件路径（新增或修改） | 职责说明 | 预计行数 |
| --- | --- | --- | ---: |
| `blink-core` | `crates/blink-core/src/updater.rs`（新增） | `UpdatePlatform`、`UpdateReleaseInfo`、`PendingUpdateRecord`、`UpdateStatus`、SemVer 比较 | ~160 |
| `blink-crypto` | `crates/blink-crypto/src/update_sig.rs`（新增） | Ed25519 独立签名校验与签名工具（复用 `ed25519-dalek`） | ~90 |
| `blink-sdk` | `crates/blink-sdk/src/updater/mod.rs`（新增） | 状态机、并发锁、启动自清理、二次校验与 `pending.json` 原子持久化 | ~300 |
| `blink-sdk` | `crates/blink-sdk/src/updater/http.rs`（新增） | `rustls` HTTPS 清单拉取、流式下载 `.part`、进度节流、取消与大小上限 | ~220 |
| `blink-sdk` | `crates/blink-sdk/src/updater/tests.rs`（新增） | 离线/签名/降级/TOCTOU/熔断/取消单元测试（本地 mock HTTP） | ~280 |
| `blink-ffi` | `crates/blink-ffi/src/updater.rs`（新增） | UniFFI 强类型映射与导出方法 | ~150 |
| `blink-i18n` | `crates/blink-i18n/locales/{zh-CN,en-US,ja-JP,ko-KR}/main.ftl` | 新增更新状态、弹窗、按钮与错误文案（4 语同步） | +40/语 |
| Desktop | `crates/blink-app/src/desktop_os/updater.rs`（新增） | Win/macOS/Linux 安装器拉起、权限预检、ZipSlip 防护与回滚脚本生成 | ~260 |
| Desktop | `crates/blink-app/src/state/updater.rs` & `views/settings/` | 桌面端状态订阅、顶栏/设置红点与更新详情横幅、自动检查开关 | ~220 |
| Android | `mobile/android/.../UpdateController.kt`（新增） | 桥接 `BlinkEngineGateway` 与 `canRequestPackageInstalls` / `FileProvider` 安装 | ~180 |
| Android | `mobile/android/.../ui/screens/UpdateBannerAndSheet.kt`（新增） | 设置入口红点、更新日志抽屉、下载进度与安装按钮（4 语同步） | ~220 |
| CI / Scripts | `scripts/windows-installer.iss`、`.github/workflows/release.yml`、`xtask/src/release_manifest.rs` | Inno Setup `/AUTOSTART=1`、CI 动态生成并签名 `latest.json` + `latest.json.sig` | ~200 |

> **新增依赖约束**：在根 [Cargo.toml](file:///Users/zekee/mywork/blinkim/Cargo.toml) 引入 `reqwest = { version = "0.12", default-features = false, features = ["rustls-tls-webpki-roots", "stream"] }`（或 `ureq`），严格禁止默认特性引入 `native-tls` / `openssl`。

---

## 6. 验收测试矩阵（Acceptance Matrix → TDD 用例）

| 编号 | 层级 | 测试场景与前置条件 | 期望断言 |
| --- | --- | --- | --- |
| T1 | L1 单元测试 | `latest.json` 正常 Ed25519 验签、篡改 1 字节、错误公钥、缺失 `key_id` | 合法清单通过；任意篡改或错误密钥返回签名校验错误，不进入 `Available` |
| T2 | L1 单元测试 | SemVer 与 Android `version_code` 防降级检查（同版本、更低版本、预发布版本） | 仅严格更高版本进入 `Available`；同版/低版返回 `Idle` 且不触发下载 |
| T3 | L1 单元测试 | 离线/超时下自动检查（`manual = false`）与手动检查（`manual = true`） | 自动检查回落 `Idle` 且无报错；手动检查进入 `Failed` 并给出本地化错误提示 |
| T4 | L1 单元测试 | 并发触发两次下载 & 下载途中取消 | 第二次调用幂等/拒绝并发；取消后状态回到 `Available` 且 `.part` 立即删除 |
| T5 | L1 单元测试 | 下载完成后模拟文件被篡改（TOCTOU），再调用 `prepare_verified_install()` | 二次 SHA-256 校验失败，拒绝返回可执行路径并清理/标记异常 |
| T6 | L1 单元测试 | `pending.json` 原子写入、`attempts` 达到上限（2 次）及损坏 JSON 恢复 | 达到上限后 `cleanup_updates_on_startup` 跳过并清理，主程序正常启动不死循环 |
| T7 | L1 单元测试 | 新版启动清理：`pending.version <= current_version` 与孤立 `.part` 文件 | 自动删除暂存安装包、`pending.json` 与过期 `.part`，不触碰 `blobs/` |
| T8 | L1 单元测试 | Linux `tar.gz` 解压 ZipSlip 恶意条目（`../evil`）与只读安装目录检测 | ZipSlip 被拒绝；只读目录返回降级信号而非崩溃 |
| T9 | L1 单元测试 | `blink-sdk` HTTP 请求头隐私检查（本地 mock server 抓包） | 请求头与 URL 不包含任何 `device_id`、指纹或本机昵称 |
| T10 | L2 契约测试 | `cargo run -p xtask -- check-bindings` + Android JVM `UpdateControllerTest` | Kotlin / Swift UniFFI 绑定一致，Android 权限未授与已授两条安装分支通过单测 |
| T11 | L3 手工/实机 | Windows Inno Setup `/VERYSILENT /AUTOSTART=1` 覆盖安装（托盘驻留中） | 旧托盘优雅退出、无 UAC 弹窗、数据目录保留、安装完成自动拉起新版 |
| T12 | L3 手工/实机 | Android 真机下载同签名新版 APK → 授权未知来源 → `FileProvider` 安装 | 覆盖安装保留全部聊天/设备/TOTP 数据，新版启动后自动清理 `updates/` |
