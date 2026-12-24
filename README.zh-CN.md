<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/blinkim-icon-dark.svg">
  <img src="assets/blinkim-icon.svg" alt="BlinkIM" width="84" height="84">
</picture>

# BlinkIM

局域网优先（LAN-first）、本地优先（Local-first）、端到端加密（E2EE）跨平台即时通讯应用与多设备效率套件。

[English](README.md) | **简体中文**

[许可证：Apache-2.0](LICENSE) · Rust · 基于 CPUI 0.4.3 · macOS · Windows · Linux · Android · iOS

</div>

## 概述

BlinkIM 是一款零中心服务器、端到端加密的跨平台即时通讯与多设备协同工作台，由共享 Rust 核心引擎、UniFFI 跨语言绑定，以及桌面端（`cpui 0.4.3`）、Android（Jetpack Compose）与 iOS（SwiftUI）原生客户端构成。

每台设备在本地生成独立加密身份（`BLAKE3(Ed25519_pub)`），通过 mDNS / UDP 广播或手动 `IP:Port` 发现局域网节点，经由控制与数据分离的 QUIC 通道通信，并将全部本地数据以二进制密文落盘至 SQLite WAL，配合纯内存全文检索。

| 维度 | 核心设计 |
| --- | --- |
| 身份与信任 | 零注册 `Device-as-Identity`、双向 6 位 SPAKE2 配对、`SelfCluster` 自动互认与撤销墓碑 |
| 传输层 | QUIC 拆分通道（`Control/Message` 与 `BlobChunkRaw` 隔离）、mDNS（`_blinkim._udp.local.`）+ UDP 兜底 + 手动 `IP:Port` |
| 分片传输 | 1 MiB 原地 XChaCha20-Poly1305 分片流、发送端 4 级流水线、`.blinkpart` 跨重启断点续传与取消下载 |
| 本地存储 | SQLite WAL v2 二进制 ChaCha20-Poly1305 密封落盘、内存 `FTS5` 异步水合（`> 5,000` 条消息）、默认 1 GiB 自动配额 GC |
| 加密备份 | 跨端统一 `.blinkbackup`（`BLINKBK2`）1 MiB 流式 AEAD 归档、`O(1)` 摘要预览、合并导入与整机替换恢复 |

## 功能

| 领域 | 能力 |
| --- | --- |
| **即时通讯** | 1v1 端到端加密会话、Self 设备簇通道、加密群组与 Epoch 密钥轮换（保留 16 个历史 Epoch 窗口）；支持会话置顶、引用回复、表情回应、撤回、转发、会话内搜索、输入状态提示、草稿持久化、分页加载、三端悬浮回到底部未读角标胶囊，以及图片内联缩略图与全屏预览 |
| **发现与信任** | 零中心服务器；mDNS + UDP 兜底发现与跨网段手动 `IP:Port` 直连；6 位一次性口令双向 SPAKE2 配对（`Verified` / `SelfCluster`）；已验证设备 Ed25519 签名无 PIN 升级 `SelfCluster`；基于 HLC 版本的 `SelfClusterRoster` 自动互认与撤销墓碑防复活 |
| **分片文件传输** | 1 MiB（`DEFAULT_CHUNK_SIZE`）原始分片流（`StreamKind::BlobChunkRaw`）与原地 `FileChunkCipher` 加密，单帧最多批量请求 64 分片；`.blinkpart` + 每 500 ms 持久化 `chunk_bitmap` 跨重启续传；支持随时取消下载（`BlobFrame::Cancel`）、全量 BLAKE3 校验，≤ 5 MiB 自动下载 |
| **局域网快传** | 免进会话向局域网在线设备直传单/多文件、照片与文件夹，不写入 `blobs/`、聊天 `messages` 或内存 `FTS5`；桌面端支持拖拽投递，Android 支持系统分享菜单（`.QuickDropShareActivity`）；支持接收策略（`我的设备自动` / `全部自动` / `每次询问`）、超过 256 MiB 自动跳过预哈希，直存系统下载目录（`Downloads/BlinkIM`） |
| **PC 局域网 WebDAV** | 桌面端内置轻量局域网 WebDAV 共享服务端（`blink-webdav`），支持按目录共享、只读/读写热切、Basic 鉴权、路径穿越与符号链接沙盒、Range 流式播放与访问日志 |
| **2FA 验证器** | RFC 6238 TOTP（SHA1 / SHA256 / SHA512，6/8 位动态码）、`otpauth://totp/` 扫码、Google Authenticator 迁移 URI 导入/导出、重复检测、置顶与备注；本地 fail-closed 加密存储，仅在 `SelfCluster` 内 LWW CRDT 同步；Android 启用 `FLAG_SECURE` 防截屏，复制时自动屏蔽剪贴板广播 |
| **跨端剪贴板** | 文本与 PNG 图片捕获、分片拉取与回写（超过 10 MiB 自动降级为按需文件卡片），内置 16 条 BLAKE3 防回环环形缓存与本地 500 条历史自动裁剪；自动同步默认关闭且仅在 `SelfCluster` 内回写 |
| **应用级加密备份** | 桌面端、Android 与 iOS 统一的 `.blinkbackup`（`BLINKBK2`）1 MiB 流式 AEAD 加密归档（`PBKDF2-HMAC-SHA256` 600,000 次迭代，≥ 8 字符口令），尾部加密 Manifest 支持 `O(1)` 摘要预览与全流 BLAKE3 校验；支持**合并导入（`MergeIntoCurrent`）**（不静默提权）与**整机替换恢复（`ReplaceIdentity`）**（关闭引擎前预校验、暂存目录原子替换与失败回滚、桌面端热重载） |
| **加密存储与检索** | SQLite WAL v2 二进制密封列（明文不触盘）；纯内存 `FTS5`（`unicode61`）在超过 5,000 条消息时自动后台异步水合；严格隔离托管缓存（`is_managed = 1`）与用户外部文件，启动自动配额 GC（默认 1 GiB）并支持设置页一键清理 |
| **界面与本地化** | 桌面、Android、iOS 统一采用 **Floating Mist Glass 60-30-10** 视觉体系；6 套低饱和主题色与日夜双模式、4 种语言（简体中文 / English / 日本語 / 한국어）实时切换、桌面端 `Cmd/Ctrl+K` 命令面板、macOS / Windows 系统通知，以及 Windows / Linux 系统托盘（`close_to_background`） |

## 平台支持

| 平台 | 技术栈 | 构建 / 打包方式 |
| --- | --- | --- |
| **macOS** | Rust + `cpui 0.4.3` + Lucide 图标 | `./scripts/build-macos.sh` → `dist/BlinkIM.app`（本地临时签名） |
| **Windows** | Rust + `cpui 0.4.3` + `Shell_NotifyIconW` 托盘 | `.\scripts\build-windows.ps1` → Inno Setup `dist/BlinkIM-<版本>-windows-x86_64-setup.exe` |
| **Linux** | Rust + `cpui 0.4.3` + `ksni` 托盘 | `cargo build --release -p blink` |
| **Android** | Kotlin + Jetpack Compose + Material 3 + UniFFI | `./scripts/build-android-jni.sh` + `gradle -p mobile/android :app:assembleDebug` |
| **iOS** | SwiftUI + `BlinkFFI.xcframework` + XcodeGen | `./mobile/ios/scripts/build-xcframework.sh` + `xcodegen generate` |

## 从源代码构建

### 桌面端

```bash
# 启动原生桌面客户端
cargo run -p blink

# 在 macOS 上构建 Release 应用包（dist/BlinkIM.app）
./scripts/build-macos.sh
```

在 Windows x64 上安装 Rust MSVC 工具链、Windows SDK 和 Inno Setup 6，然后运行：

```powershell
.\scripts\build-windows.ps1
```

安装包默认安装到当前用户目录，卸载不会删除 `%LOCALAPPDATA%\BlinkIM` 中的用户数据；生成的安装包未签名。如需覆盖 Cargo `--config`（如镜像源），可传入 `-CargoConfig`。

### Android

需要安装 `cargo-ndk`、JDK 17、Android SDK 与 NDK：

```bash
cargo install cargo-ndk --locked
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android

./scripts/build-android-jni.sh
gradle -p mobile/android :app:assembleDebug
# 输出：mobile/android/app/build/outputs/apk/debug/app-debug.apk
```

### iOS

需要完整版 Xcode、XcodeGen 与 Rust iOS 目标（`aarch64-apple-ios`、`aarch64-apple-ios-sim`）：

```bash
./mobile/ios/scripts/build-xcframework.sh
cd mobile/ios && xcodegen generate
# 或仅构建 Rust iOS 静态库：
cargo run -p xtask -- build-ios
```

## 开发与验证

```bash
# 运行本地完整 Rust CI 门禁（check-loc + check-bindings + clippy -D warnings + 全量测试）
cargo run -p xtask -- ci

# 单项门禁与代码生成
cargo run -p xtask -- check-loc       # 校验全仓手写 .rs/.kt/.swift 文件 ≤ 500 行
cargo run -p xtask -- check-bindings  # 校验 Kotlin / Swift UniFFI 绑定与 blink-ffi 一致
cargo run -p xtask -- gen-bindings    # 重新生成 Kotlin / Swift UniFFI 绑定
cargo run -p xtask -- gen-icons       # 重新生成 Rust / Kotlin Lucide 图标绑定
cargo test --workspace                # 运行 Rust 全量单元与端到端集成测试

# Android 单元测试与 Debug APK 构建
gradle -p mobile/android :app:testDebugUnitTest :app:assembleDebug

# iOS 无签名 Simulator 编译与单元测试
xcodebuild test -project mobile/ios/BlinkIM.xcodeproj -scheme BlinkIM \
  -destination 'platform=iOS Simulator,name=iPhone 16' CODE_SIGNING_ALLOWED=NO

# 一键跨平台全量验证（Rust CI + Android + iOS；加 --live 联调已启动模拟器）
./scripts/e2e-cross-platform.sh

# 本地 5 层性能基准（按需运行；--compare <baseline.json> 启用默认 15% 回归门禁）
./scripts/run-benchmarks.sh --quick
./scripts/run-benchmarks.sh --full --json target/bench.json --markdown target/bench.md
```

### 工作区结构

| Crate / 目录 | 职责 |
| --- | --- |
| `crates/blink-core` | 协议帧（v2）、设备/会话/消息标识、64 位 HLC 时钟、TOTP、备份模型与统一错误类型 |
| `crates/blink-crypto` | Ed25519 / X25519、SPAKE2、`FileChunkCipher`、`BLINKBK2` 流式备份编解码、群 Epoch 密钥与 RFC 6238 TOTP |
| `crates/blink-store` | SQLite WAL v2 二进制密封存储、内存 `FTS5`（支持异步水合）、备份导出/导入重密封与 Blob GC |
| `crates/blink-net` | QUIC 拆分通道传输层（`Control/Message` vs `BlobChunkRaw`）与 mDNS / UDP 发现 |
| `crates/blink-clipboard` | 跨平台文本 / PNG 剪贴板读写与 BLAKE3 防回环环形缓存 |
| `crates/blink-sdk` | 无头 `BlinkClient` 引擎：消息、配对、`SelfCluster`、分片传输、快传、TOTP、备份与缓存 GC |
| `crates/blink-ffi` | UniFFI 0.28 强类型枚举/记录/事件导出层与 `uniffi-bindgen` 工具 |
| `crates/blink-i18n` | Fluent 多语言本地化（`zh-CN` / `en-US` / `ja-JP` / `ko-KR`） |
| `crates/blink-webdav` | 桌面端内置局域网 WebDAV 文件共享服务端 |
| `crates/blink-app` | 原生桌面端 UI（`cpui 0.4.3`）、状态、弹窗、系统通知与系统托盘 |
| `crates/blink` | 桌面端可执行入口 |
| `crates/blink-bench` | 5 层性能基准测试套件（`crypto` / `store` / `net` / `sdk+ffi` / `app`） |
| `mobile/android` | Jetpack Compose + Material 3 Android 客户端与 JVM Controller 单元测试 |
| `mobile/ios` | SwiftUI iOS 客户端（`BlinkFFI.xcframework`、XcodeGen）与 `XCTest` Store 单元测试 |
| `xtask` | CI 门禁（`check-loc` / `check-bindings` / `clippy` / `test`）、绑定与图标生成脚本 |

## 相关文档

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — 分层架构、协议 v2、端到端加密、QUIC 拆分通道、SQLite v2 + 内存 FTS5 与 `BLINKBK2` 备份设计
- [docs/ENGINEERING_SPEC.md](docs/ENGINEERING_SPEC.md) — 工程化规范、`≤ 500` 行单文件门禁、模块边界与 SDD+TDD 流程
- [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md) — 三端统一 Floating Mist Glass 60-30-10 设计令牌与组件规范
- [docs/specs/](docs/specs/) — 功能设计规范（含 [PC 局域网 WebDAV](docs/specs/2026-12-21-pc-webdav-server.md)、[应用级加密备份](docs/specs/2026-12-23-app-encrypted-backup.md)）
- [AGENTS.md](AGENTS.md) — AI 编程助手与贡献者开发约定

## 致谢

- 界面视觉层次、玻璃拟态与 6 套低饱和主题配色体系参考了 **dsh-Go**。
- 桌面端渲染基于 **CPUI**（`cpui 0.4.3`），应用内图标基于 **Lucide**。

## 许可证

BlinkIM 采用 Apache License 2.0 授权，详见 [LICENSE](LICENSE)。
