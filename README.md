# BlinkIM

局域网优先（LAN-first）、本地优先（Local-first）、端到端加密（E2EE）跨平台即时通讯应用与多语言 SDK。

> 详细的数据架构、加密与同步协议、分片传输引擎以及基准测试说明，请参阅 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)；工程化、单文件体量与 SDD+TDD 规范请参阅 [docs/ENGINEERING_SPEC.md](docs/ENGINEERING_SPEC.md)；跨端视觉与交互规范（PC / Android / iOS）请参阅 [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md)；AI 协作与开发约定请参阅 [AGENTS.md](AGENTS.md)。

## 核心特性（v0.2）

### 1. 原生桌面端与移动端工作台
- **桌面工作台（`cpui 0.4.3` + Lucide 图标集）**：悬浮毛玻璃界面，提供消息会话、局域网设备与配对、跨端剪贴板、局域网快传、2FA 验证器、WebDAV 共享、系统设置七大视图，支持 `Cmd/Ctrl+K` 全局命令面板、6 套低饱和主题色与日夜双模式、4 种语言（简体中文 / English / 日本語 / 한국어）实时切换、macOS / Windows 系统通知点击直达对应会话，以及 Windows（`Shell_NotifyIconW`）/ Linux（`ksni`）系统托盘与关闭到后台（`close_to_background`）。
- **Android 原生客户端（Jetpack Compose + Material 3）**：集成 `AndroidKeyStore`、`WifiManager.MulticastLock`、前台保活服务（`BlinkKeepAliveService`）与系统分享菜单直达快传入口（`.QuickDropShareActivity`）；底部四标签（消息 / 设备 / 工具箱 / 设置），其中「工具箱」采用可扩展的 2 列功能卡片入口，点击进入独立全屏功能页（局域网快传、2FA 验证器、跨端剪贴板）；与 iOS 统一采用 **Mist Glass 60-30-10** 配色与组件体系（无边框悬浮顶栏、`controlTrack` 筛选胶囊、晨雾渐变背景上的圆角玻璃卡片、50/50 等宽胶囊底栏弹窗与层次化底部抽屉）。
- **iOS 原生客户端（SwiftUI + `BlinkFFI.xcframework`）**：完整实现消息、设备与配对、工具箱（局域网快传、2FA 验证器、跨端剪贴板）及系统设置四大模块与 4 种语言本地化；内置 `Keychain` 身份密钥保护（`#if targetEnvironment(simulator)` 未签名模拟器环境自动降级为 `0600` 本地密钥文件）、原生二维码生成/扫描、文档与照片选择器，以及与 Android 完全对齐的 `BlinkPalette` 60-30-10 配色、`BlinkGlassCard`、`BlinkSegmentedControl`、`BlinkSheetScaffold` 主题化抽屉与悬浮胶囊输入栏。
- **日常通讯体验**：支持点对点加密会话、Self 设备簇通道、加密群组（创建、邀请、移除成员、退群与 Epoch 密钥轮换）；支持消息置顶、引用回复、表情回应、撤回、转发、会话内搜索、输入状态提示、未发草稿持久化、分页历史加载、三端悬浮回到底部未读角标胶囊，以及图片内联缩略图与全屏大图预览。

### 2. 局域网传输、信任体系与端到端安全
- **零中心服务器与 QUIC 拆分通道**：基于 mDNS（`_blinkim._udp.local.`）与 UDP 兜底发现局域网节点，支持手动 `IP:Port` 跨网段直连；QUIC 传输层将控制/消息通道与大文件 Blob 通道隔离，避免大文件传输阻塞消息与控制帧。
- **Device-as-Identity 与双向 SPAKE2 配对**：以 `BLAKE3(Ed25519_pub)` 标识设备身份，通过 6 位一次性 SPAKE2 口令双向校验 `PairingStart` / `PairingProof` / `PairingFinish` 建立 `Verified` 或 `SelfCluster` 信任关系。
- **SelfCluster 互认与无 PIN 升级**：已配对（`Verified`）设备支持基于固定 Ed25519 签名的无 PIN 升级为 `SelfCluster`；设备簇内支持基于 HLC 版本的成员名册（`SelfClusterRoster`）自动互认、跨设备撤销广播（防旧成员复活）与重启自恢复。
- **定向投递、群密钥自愈与离线补发**：消息、群密钥分发（`GroupKeyDist`）、撤回与回应仅向会话成员定向加密投递并附带 Ed25519 签名；结合 64 位 HLC 因果时钟、逐设备待投递队列与群 Epoch 历史密钥窗口（最多保留 16 个 Epoch），节点重连后自动补发并去重。

### 3. 高吞吐分片传输与断点续传
- **1 MiB 原始分片流与流水线加密**：文件与大体积剪贴板图片按 1 MiB（`DEFAULT_CHUNK_SIZE`）切分，通过 `FileChunkCipher`（XChaCha20-Poly1305）原地加解密并经 `StreamKind::BlobChunkRaw` 零冗余帧传输，支持最多 64 分片批量拉取（`RequestChunks`）与发送端 4 级流水线。
- **跨重启断点续传与取消下载**：下载过程写入 `.blinkpart` 临时文件并每 500 ms 持久化 `chunk_bitmap` 至 SQLite，重启后自动续传；聊天页支持随时取消正在下载的附件（发送 `BlobFrame::Cancel` 并清理半成品）；完成后校验全量 BLAKE3 哈希再原子落盘，实现局域网去重秒传。

### 4. 工具箱：局域网快传、WebDAV 共享、2FA 验证器与跨端剪贴板
- **局域网快传（Quick Drop）**：免进会话向同局域网在线设备直传单/多文件、照片与文件夹（桌面端支持拖拽投递，Android 支持系统分享菜单直达 `.QuickDropShareActivity`），复用 1 MiB 流水线加密分片引擎（`XChaCha20-Poly1305`），不写入 `blobs/` 托管缓存、IM `messages` 或内存 `FTS5`，实现零聊天记录占用；支持接收策略（`我的设备自动` / `全部自动` / `每次询问`）、大文件自动跳过预哈希（`> 256 MiB`）、实时进度与取消，接收文件直存系统下载目录（`Downloads/BlinkIM` / `Download/BlinkIM`）。
- **PC 局域网 WebDAV 共享（`blink-webdav`）**：桌面端内置轻量局域网 WebDAV 服务端，可按目录配置共享与只读/读写权限、账号认证与访问日志，便于手机/PC 文件管理器直连挂载（详见 [docs/specs/2026-12-21-pc-webdav-server.md](docs/specs/2026-12-21-pc-webdav-server.md)）。
- **2FA TOTP 验证器（RFC 6238）**：支持 SHA1 / SHA256 / SHA512、6/8 位动态码、二维码扫描（`otpauth://totp/`）与手动录入、重复条目检测、置顶与备注；密钥在本地加密库中采用 fail-closed 落盘加密，仅在 `SelfCluster` 设备簇内以 LWW CRDT 方式端到端加密同步；Android 端查看验证码时自动启用 `FLAG_SECURE` 防截屏，复制验证码自动屏蔽剪贴板广播。
- **跨端剪贴板中心**：支持文本与 PNG 图片捕获、缓存、分片拉取与回写，超过 10 MiB 自动降级为按需文件卡片；内置 16 条 BLAKE3 摘要环形防回环缓存（`ClipboardAntiLoopGuard`）与本地最多 500 条历史自动裁剪（`MAX_CLIPBOARD_ITEMS`），自动同步默认关闭且仅回写 `SelfCluster` 内设备。

### 5. 本地加密存储、异步检索与缓存治理
- **SQLite WAL v2 二进制密文存储**：消息正文、会话最新预览、群密钥、剪贴板预览与 TOTP 条目均使用 `ChaCha20-Poly1305` 二进制密封落盘，明文不触盘；支持从旧版 v1 十六进制格式自动迁移。
- **内存 FTS5 与异步水合**：全文检索（`unicode61`）仅驻留内存；活跃消息数超过 5,000 条时自动启用后台线程异步构建索引并暂存增量写操作，避免冷启动阻塞。
- **自动配额 GC 与空间管理**：区分 BlinkIM 托管缓存（`is_managed = 1`）与用户外部文件路径（永不误删）；客户端启动 5 秒后自动执行配额 GC（默认 1 GiB 托管缓存上限、24 小时孤儿回收与 `.blinkpart` / 缩略图清理 + `incremental_vacuum`），桌面端与 Android 端设置页均提供缓存占用统计与一键清理。

## 工作区结构

```text
blinkim/
├── crates/
│   ├── blink-core/       # 协议帧（v2）、设备/会话标识、64 位 HLC 时钟、TOTP 与统一错误类型
│   ├── blink-crypto/     # Ed25519 / X25519、SPAKE2、XChaCha20-Poly1305 原地分片加密、群 Epoch 密钥与 RFC 6238 TOTP
│   ├── blink-store/      # SQLite WAL v2 二进制加密存储、内存 FTS5（支持异步水合）、Blob 元数据与 GC 查询
│   ├── blink-net/        # QUIC 拆分通道传输层（Control/Message vs BlobChunkRaw）与 mDNS / UDP 发现
│   ├── blink-clipboard/  # 跨平台剪贴板读写（文本 / PNG 图片）与防回环缓存
│   ├── blink-sdk/        # 核心客户端引擎（会话、配对、SelfCluster 互认、TOTP 同步、分片传输与缓存 GC）
│   ├── blink-ffi/        # UniFFI 0.28 跨语言导出层与 uniffi-bindgen 工具
│   ├── blink-i18n/       # Fluent 多语言本地化（zh-CN / en-US / ja-JP / ko-KR）
│   ├── blink-webdav/     # PC 局域网 WebDAV 共享服务端
│   ├── blink-app/        # 原生桌面端 UI（cpui 0.4.3）
│   ├── blink/            # 桌面端可执行入口
│   └── blink-bench/      # 5 层全链路性能基准测试套件（crypto / store / net / sdk+ffi / app）
├── mobile/
│   ├── android/          # Jetpack Compose + Material 3 Android 客户端工程
│   └── ios/              # SwiftUI iOS 原生客户端工程（XcodeGen + XCFramework 脚本 + UniFFI 绑定）
├── docs/
│   ├── ARCHITECTURE.md      # 系统架构、协议与数据存储设计文档
│   ├── ENGINEERING_SPEC.md  # 工程化、单文件 ≤ 500 行、模块化与 SDD+TDD 规范
│   ├── DESIGN_SYSTEM.md     # 三端统一 Mist Glass 60-30-10 设计规范
│   └── specs/               # 新功能与重构 Spec 文档（含 TEMPLATE.md）
├── scripts/              # macOS / Windows 打包、Android JNI 构建与基准测试脚本
├── assets/               # 应用图标资源
├── xtask/                # CI 门禁（check-loc / check-bindings / clippy / test）、绑定与图标生成
└── AGENTS.md             # AI 编程助手与贡献者开发约定
```

## 快速开始

### 运行测试与检查

```bash
# 运行本地完整 CI 门禁（check-loc + check-bindings + clippy -D warnings + 全量测试）
cargo run -p xtask -- ci

# 单项检查
cargo run -p xtask -- check-loc       # 校验全仓手写 .rs/.kt/.swift 文件 ≤ 500 行
cargo run -p xtask -- check-bindings  # 校验 Kotlin / Swift UniFFI 绑定与 blink-ffi 一致
cargo test --workspace                # 运行 Rust 全量单元与端到端集成测试

# Android 单元测试与 Debug 构建
gradle -p mobile/android :app:testDebugUnitTest :app:assembleDebug

# iOS 无签名 Simulator 编译与单元测试（需 Xcode）
xcodebuild test -project mobile/ios/BlinkIM.xcodeproj -scheme BlinkIM \
  -destination 'platform=iOS Simulator,name=iPhone 16' CODE_SIGNING_ALLOWED=NO

# 一键端到端跨平台全量验证（Rust 全仓 CI + Android 单测/APK + iOS 无签名构建；加 --live 联调已启动模拟器）
./scripts/e2e-cross-platform.sh
```

### 运行性能基准测试（本地按需）

CI 工作流仅保留 Rust 全量检查/测试（`rust-test`）与 Android 单元测试及 R8 Release 构建（`android-build-and-test`）；性能基准套件可按需在本地手动运行：

```bash
# 快速冒烟基准（适合开发期快速验证）
./scripts/run-benchmarks.sh --quick

# 完整基准并输出 JSON / Markdown 报告（支持 --compare <baseline.json> 回归门禁，默认阈值 15%）
./scripts/run-benchmarks.sh --full --json target/bench.json --markdown target/bench.md
```

### 启动与打包桌面端

```bash
# 启动原生桌面客户端
cargo run -p blink

# 在 macOS 上构建 Release 应用包（输出 dist/BlinkIM.app，附带临时本地签名）
./scripts/build-macos.sh
```

在 Windows x64 上安装 Rust MSVC 工具链、Windows SDK 和 Inno Setup 6，然后运行：

```powershell
.\scripts\build-windows.ps1
# 输出 dist/BlinkIM-<版本>-windows-x86_64-setup.exe
```

Windows 构建会从与 macOS 相同的 SVG 生成安装程序、可执行文件和任务栏图标。安装包默认安装到当前用户目录；卸载不会删除 `%LOCALAPPDATA%\BlinkIM` 中的用户数据。生成的安装包未签名。如需临时覆盖 Cargo 的配置（例如镜像地址），可通过 `-CargoConfig` 传入 Cargo 的 `--config` 配置项。

### 移动端绑定、图标与构建

```bash
# 重新生成 Android (Kotlin) 与 iOS (Swift) UniFFI 绑定
cargo run -p xtask -- gen-bindings

# 重新生成 Lucide 图标集与 Rust / Kotlin 绑定
cargo run -p xtask -- gen-icons

# 构建 Android JNI 动态库并打包 Debug APK（需安装 cargo-ndk、JDK 17、Android SDK 与 NDK）
cargo install cargo-ndk --locked
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
./scripts/build-android-jni.sh
# 若系统默认 PATH 未包含 JDK 17，请显式指定 JAVA_HOME
gradle -p mobile/android :app:assembleDebug
# 输出位于 mobile/android/app/build/outputs/apk/debug/app-debug.apk

# 构建 iOS XCFramework（真机与模拟器）并生成 Xcode 工程
./mobile/ios/scripts/build-xcframework.sh
cd mobile/ios && xcodegen generate
# 或仅构建 Rust iOS 静态库
cargo run -p xtask -- build-ios
```

## 参考与致谢

- 界面视觉规范、玻璃拟态层次与 6 套低饱和主题配色体系参考了 **dsh-Go** 仓库的设计风格。
- 应用内图标集基于 **Lucide**（通过 `xtask gen-icons` 统一生成 Rust 与 Kotlin 绑定）。

## 许可证

Apache-2.0（详见 `LICENSE`）。
