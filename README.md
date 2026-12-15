# BlinkIM

Apache-2.0 开源的局域网优先（LAN-first）、本地优先（Local-first）、端到端加密（E2EE）跨平台即时通讯应用与多语言 SDK。

## 核心特性（v0.2）

### 1. 原生桌面工作台（`cpui 0.3` + `cpui-icons`）
- **四视图悬浮毛玻璃工作台**：消息会话（4 区布局）、局域网设备与配对、跨端剪贴板中心、系统设置。
- **会话与群组管理**：支持点对点加密会话、Self 设备簇通道、加密群组创建/删除与邀请设备加入，支持会话删除、引用回复、表情回应与消息撤回。
- **图片与文件直览**：支持拖拽或粘贴文件/截图发送；会话气泡与剪贴板中心内直接展示图片文件与剪贴板图片的内联缩略图，点击可打开大图预览弹窗并一键写入本机剪贴板或定位文件。
- **主题与多语言**：内置 6 套低饱和主题色（雾蓝 / 黛青 / 暮紫 / 松石 / 琥珀 / 石墨）与日夜双模式，支持简体中文、English、日本語、한국어 实时切换，以及 `Cmd/Ctrl+K` 全局命令面板。

### 2. 局域网传输与端到端安全
- **零中心服务器**：基于 mDNS 主动广播与 UDP 兜底发现局域网节点，支持手动 `IP:Port` 直连，采用 QUIC 单连接多流复用传输控制帧、消息帧与分片文件流。
- **Device-as-Identity 与双向 SPAKE2 配对**：以 Ed25519 / X25519 公钥标识设备身份，通过 6 位一次性 SPAKE2 口令双向交换并核验 `PairingStart` / `PairingProof` / `PairingFinish` 后建立信任或加入 Self 设备簇。
- **定向投递与离线补发**：消息、群密钥分发（`GroupKeyDist`）、撤回与回应仅向会话成员加密投递并附带 Ed25519 签名；结合 HLC 因果时钟与逐设备待投递队列，节点重连后自动补发并去重。
- **分片传输与秒传去重**：文件与大体积剪贴板内容通过 512 KiB `ChaCha20-Poly1305` 加密分片传输，落盘后校验全量 BLAKE3 哈希并缓存至 `blobs/` 实现局域网去重。

### 3. 跨端剪贴板同步
- **文本与图片双支持**：支持系统剪贴板文本与 PNG 截图捕获、缓存、跨端分片拉取与回写；超过 10 MiB 的内容自动降级为按需文件卡片。
- **防回环保护**：内置 16 条 BLAKE3 摘要环形缓存（`ClipboardAntiLoopGuard`），防止多端同步广播风暴；自动同步默认关闭，开启后仅自动回写 Self 设备簇内的剪贴板快照。

### 4. 本地加密存储与跨平台生态
- **落盘加密 + 内存全文检索**：SQLite WAL 对消息正文与剪贴板预览使用 `ChaCha20-Poly1305` 加密存储，FTS5（`unicode61`）索引仅驻留内存，明文不落盘。
- **UniFFI 跨语言绑定与移动端**：`blink-ffi`（UniFFI 0.28）导出完整的会话、消息、群聊、文件、剪贴板、配对与事件流接口；`mobile/android` 提供 Jetpack Compose + Material 3 原生客户端（集成 `AndroidKeyStore`、`WifiManager.MulticastLock` 与内联图片预览），`mobile/ios` 提供 Swift Package 桥接层。

## 工作区结构

```text
blinkim/
├── crates/
│   ├── blink-core/       # 协议消息体、设备标识、HLC 时钟与统一错误类型
│   ├── blink-crypto/     # Ed25519 / X25519、SPAKE2、对称棘轮、分片与群 Epoch 密钥
│   ├── blink-store/      # SQLite WAL 加密存储与内存 FTS5 全文检索
│   ├── blink-net/        # QUIC 传输层与 mDNS 局域网发现
│   ├── blink-clipboard/  # 跨平台剪贴板读写（文本 / PNG 图片）与防回环缓存
│   ├── blink-sdk/        # 核心客户端引擎（会话、配对、分片传输、自动同步、离线补发）
│   ├── blink-ffi/        # UniFFI 0.28 导出层与 uniffi-bindgen 工具
│   ├── blink-i18n/       # Fluent 多语言本地化（zh-CN / en-US / ja-JP / ko-KR）
│   ├── blink-app/        # 原生桌面端 UI（cpui 0.3）
│   └── blink/            # 桌面端可执行入口
├── mobile/
│   ├── android/          # Jetpack Compose Android 客户端工程
│   └── ios/              # Swift Package 与 UniFFI 生成绑定
├── scripts/              # Windows、macOS 桌面打包与 Android JNI 构建脚本
├── assets/               # 应用图标资源
└── xtask/                # 测试、检查、绑定生成与移动端构建自动化任务
```

## 快速开始

### 运行测试与检查

```bash
# 检查整个工作区
cargo check --workspace

# 运行全量单元与端到端集成测试
cargo test --workspace
# 或通过 xtask 运行
cargo run -p xtask -- test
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

Windows 构建会从与 macOS 相同的 SVG 生成安装程序、可执行文件和任务栏图标。安装包默认安装到当前用户目录；卸载不会删除 `%LOCALAPPDATA%\BlinkIM` 中的用户数据。生成的安装包未签名。
如需临时覆盖 Cargo 的配置（例如镜像地址），可通过 `-CargoConfig` 传入 Cargo 的 `--config` 配置项。

### 移动端绑定与构建

```bash
# 重新生成 Android (Kotlin) 与 iOS (Swift) UniFFI 绑定
cargo run -p xtask -- gen-bindings

# 构建 Android JNI 动态库并打包 Debug APK（需安装 cargo-ndk、JDK、Android SDK 与 NDK）
cargo install cargo-ndk --locked
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
./scripts/build-android-jni.sh
gradle -p mobile/android :app:assembleDebug
# 输出位于 mobile/android/app/build/outputs/apk/debug/app-debug.apk

# 构建 iOS 静态库（真机与模拟器）
cargo run -p xtask -- build-ios
```

## 参考与致谢

- 界面视觉规范、玻璃拟态层次与 6 套低饱和主题配色体系参考了 **dsh-Go** 仓库的设计风格。

## 许可证

Apache-2.0（详见 `LICENSE`）。
