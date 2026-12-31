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

## 界面与演示

### 全功能演示 — 配对 · 消息 · 群组 · 快传 · 2FA · 剪贴板 · 桌面 WebDAV

<p align="center">
  <img src="assets/screenshots/demo-overview.gif" alt="BlinkIM 跨端全功能实机演示：配对、消息、群组、快传、2FA 同步、剪贴板与桌面 WebDAV" width="100%">
</p>

### 桌面端（macOS · Windows · Linux）

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/desktop-chat-dark.png">
    <img src="assets/screenshots/desktop-chat-light.png" alt="BlinkIM 桌面端端到端加密会话" width="100%">
  </picture>
</p>

<details>
  <summary>查看更多桌面端截图（深色 2FA 验证器 · 局域网 WebDAV 共享）</summary>
  <p align="center">
    <img src="assets/screenshots/desktop-totp-dark.png" alt="BlinkIM 桌面端 2FA 验证器（深色模式）" width="100%">
  </p>
  <p align="center">
    <img src="assets/screenshots/desktop-webdav.png" alt="BlinkIM 桌面端局域网 WebDAV 文件共享" width="100%">
  </p>
</details>

### 移动端（Android · iOS）

<table align="center">
  <tr>
    <td align="center" width="25%"><img src="assets/screenshots/android-chat.png" width="210" alt="Android 端到端加密聊天"><br><sub>Android · 端到端加密会话</sub></td>
    <td align="center" width="25%"><img src="assets/screenshots/android-quickdrop.png" width="210" alt="Android 局域网快传"><br><sub>Android · 局域网快传</sub></td>
    <td align="center" width="25%"><img src="assets/screenshots/ios-messages.png" width="210" alt="iOS 消息列表"><br><sub>iOS · 消息列表</sub></td>
    <td align="center" width="25%"><img src="assets/screenshots/ios-toolbox.png" width="210" alt="iOS 工具箱与 2FA"><br><sub>iOS · 工具箱与 2FA</sub></td>
  </tr>
</table>

## 概述

BlinkIM 是一款零中心服务器、端到端加密的局域网即时通讯与多设备效率工具。共享 Rust 核心引擎（UniFFI）驱动 macOS、Windows、Linux（`cpui`）、Android（Jetpack Compose）与 iOS（SwiftUI）五端原生客户端——无需注册账号，不经云端中转，明文不落盘。

| 维度 | 核心亮点 |
| --- | --- |
| **零服务器身份** | 本地 Ed25519 设备即身份、6 位口令 SPAKE2 配对、`SelfCluster` 自有设备自动互认 |
| **局域网直连传输** | 控制与大文件分离的 QUIC 通道，支持 mDNS/UDP 自动发现与手动 `IP:Port` 直连 |
| **全密文本地存储** | 消息、元数据与 2FA 密钥全部加密落盘至 SQLite WAL，配合纯内存 FTS5 全文搜索 |
| **五端原生统一** | 统一 Floating Mist Glass 设计语言（日夜模式 / 6 主题色 / 4 语言）与跨端加密备份 |

## 功能

| 功能 | 说明 |
| --- | --- |
| **即时通讯** | 1v1 端到端加密会话与「我的设备」自有通道，支持引用回复、表情回应、撤回、转发、搜索、草稿与图片预览 |
| **加密群组** | 局域网端到端加密群聊，支持成员邀请/移除与 Epoch 群密钥自动轮换 |
| **设备发现与配对** | mDNS / UDP 自动发现（支持绕过 TUN 代理、UDP 单播应答与 iOS Bonjour）、跨网段手动 `IP:Port` 直连、6 位 SPAKE2 与扫码一键配对、`SelfCluster` 信任簇 |
| **分片文件传输** | 断点续传与 BLAKE3 完整性校验，支持随时取消与小文件静默自动下载 |
| **局域网快传** | 免进会话直传文件、照片与文件夹至 `Downloads/BlinkIM`，零聊天库污染；支持桌面拖拽、系统右键直传、Android 系统分享与 iOS Share Extension |
| **2FA 验证器** | RFC 6238 动态口令，支持扫码与 Google Authenticator 迁移，仅在 `SelfCluster` 内加密同步（含防截屏与剪贴板保护） |
| **跨端剪贴板** | 文本与 PNG 图片跨设备历史与一键推送，内置 BLAKE3 防回环保护，支持按需开启自有设备自动同步 |
| **桌面局域网 WebDAV** | 内置轻量 WebDAV 文件服务（`blink-webdav`），支持 Basic 鉴权、目录沙盒共享、只读/读写切换与流式播放 |
| **加密备份与存储** | 跨端通用 `.blinkbackup` 口令加密导出/恢复（支持合并导入与整机替换）及缓存配额自动清理 |
| **原生体验** | Floating Mist Glass 界面（支持 iOS 渐进式 Liquid Glass 与 Android 悬浮侧滑卡片）、桌面 `Cmd/Ctrl+K` 命令面板、系统托盘、签名自动更新，以及 Android 保活与通知栏快速回复 |

## 平台支持

| 平台 | 技术栈 | 构建 / 打包方式 |
| --- | --- | --- |
| **macOS** | Rust + `cpui 0.4.3` + Lucide 图标 | `./scripts/build-macos.sh` → `dist/BlinkIM.app`（本地临时签名） |
| **Windows** | Rust + `cpui 0.4.3` + `Shell_NotifyIconW` 托盘 | `.\scripts\build-windows.ps1` → Inno Setup `dist/BlinkIM-<版本>-windows-x86_64-setup.exe` |
| **Linux** | Rust + `cpui 0.4.3` + `ksni` 托盘 | `./scripts/build-linux-appimage.sh` → `dist/BlinkIM-<版本>-linux-<架构>.AppImage`（及 `.tar.gz`） |
| **Android** | Kotlin + Jetpack Compose + Material 3 + UniFFI | `./scripts/build-android-jni.sh` + `gradle -p mobile/android :app:assembleDebug` |
| **iOS** | SwiftUI（渐进式 Liquid Glass）+ Share Extension + `BlinkFFI.xcframework` | `./mobile/ios/scripts/build-xcframework.sh` + `xcodegen generate` |

## 从源代码构建

### 桌面端

```bash
# 启动原生桌面客户端
cargo run -p blink

# 在 macOS 上构建 Release 应用包（dist/BlinkIM.app）
./scripts/build-macos.sh

# 在 Linux 上构建 AppImage（产出 dist/BlinkIM-<版本>-linux-<架构>.AppImage）
./scripts/build-linux-appimage.sh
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
| `mobile/ios` | SwiftUI iOS 客户端（`BlinkFFI.xcframework`、XcodeGen）、`ShareExtension`（App Group 交接）与 `XCTest` Store 单元测试 |
| `packaging/linux` | FreeDesktop `.desktop` 应用入口（`blinkim.desktop`），供 Linux AppImage 与 `.tar.gz` 打包复用 |
| `website` | 中英双语静态官网（通过 `./scripts/build-website.sh` 结合 `assets/` 组装发布） |
| `xtask` | CI 门禁（`check-loc` / `check-bindings` / `clippy` / `test`）、绑定与图标生成脚本 |

## 相关文档

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — 分层架构、协议 v2、端到端加密、QUIC 拆分通道、SQLite v2 + 内存 FTS5 与 `BLINKBK2` 备份设计
- [docs/ENGINEERING_SPEC.md](docs/ENGINEERING_SPEC.md) — 工程化规范、`≤ 500` 行单文件门禁、模块边界与 SDD+TDD 流程
- [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md) — 三端统一 Floating Mist Glass 60-30-10 设计令牌与组件规范
- [docs/specs/](docs/specs/) — 功能设计规范（[PC 局域网 WebDAV](docs/specs/2026-12-21-pc-webdav-server.md)、[应用级加密备份](docs/specs/2026-12-23-app-encrypted-backup.md)、[签名自动更新](docs/specs/2026-12-25-auto-update.md)、[桌面系统分享与 Android 保活](docs/specs/2026-12-25-desktop-share-and-android-keepalive.md)）
- [AGENTS.md](AGENTS.md) — AI 编程助手与贡献者开发约定

## 致谢

- 界面视觉层次、玻璃拟态与 6 套低饱和主题配色体系参考了 **dsh-Go**。
- 桌面端渲染基于 **CPUI**（`cpui 0.4.3`），应用内图标基于 **Lucide**。

## 许可证

BlinkIM 采用 Apache License 2.0 授权，详见 [LICENSE](LICENSE)。
