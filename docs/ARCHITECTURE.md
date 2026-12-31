# BlinkIM 架构与数据设计文档

本文档描述 BlinkIM 当前代码库（v0.2，协议版本 `PROTOCOL_VERSION = 2`，数据库结构 `SCHEMA_VERSION = 2`）的分层架构、端到端加密与信任机制、QUIC 传输与分片引擎、本地加密存储与缓存治理、跨平台 UI 结构以及性能基准测试体系。工程规范与单文件体量/SDD+TDD 门禁详见 [docs/ENGINEERING_SPEC.md](./ENGINEERING_SPEC.md) 与根目录 [AGENTS.md](../AGENTS.md)。

---

## 1. 工作区分层架构

BlinkIM 采用纯 Rust 核心引擎 + 跨语言 UniFFI 绑定 + 平台原生 UI 的分层设计：

```text
+-------------------------------------------------------------------+
| 表现层                                                             |
|  - blink / blink-app (Rust, cpui 0.4.3 桌面端 + blink-webdav)      |
|  - mobile/android (Kotlin, Jetpack Compose + Material 3)          |
|  - mobile/ios (SwiftUI 原生客户端 + BlinkFFI.xcframework)         |
+-------------------------------------------------------------------+
                                  |
                     UniFFI 0.28 (`blink-ffi`)
                                  |
+-------------------------------------------------------------------+
| 引擎层 (`blink-sdk`: `BlinkClient`)                                |
|  - 会话/群组状态机、离线待发队列与 Gossip 补发                      |
|  - 双向 SPAKE2 配对、无 PIN 升级、SelfCluster 互认与撤销同步        |
|  - 1 MiB 流水线分片传输、断点续传、取消下载与自动配额 GC            |
|  - 局域网快传（Quick Drop）：零聊天记录占用的文件/文件夹直传        |
|  - 2FA TOTP 保险库、应用级加密备份（BLINKBK2）与剪贴板同步          |
+-------------------------------------------------------------------+
      |                 |                 |                 |
+------------+   +-------------+   +-------------+   +-------------+
| blink-net  |   | blink-store |   | blink-crypto|   |blink-clip.. |
| QUIC+mDNS  |   | SQLite WAL  |   | Ed25519/AEAD|   | 剪贴板读写   |
| 拆分通道    |   | + 内存 FTS5  |   | SPAKE2/TOTP |   | 防回环缓存   |
+------------+   +-------------+   +-------------+   +-------------+
                                  |
+-------------------------------------------------------------------+
| 领域基础层 (`blink-core`, `blink-i18n`)                            |
|  - 协议帧、DeviceId/ConversationId/MessageId、64 位 HLC 时钟       |
+-------------------------------------------------------------------+
```

独立功能与辅助工具 crate：
- `crates/blink-webdav`：PC 桌面端内置局域网 WebDAV 文件共享服务器（Basic 鉴权、只读/读写热切、路径穿越与符号链接沙盒、Range 流式播放）。
- `crates/blink-bench`：覆盖 5 个架构层的可复现性能基准与回归门禁。
- `xtask`：工作区测试/检查、UniFFI 绑定生成、Android/iOS 编译、Lucide 图标集与 Windows 图标生成。

---

## 2. 身份、加密与信任体系

### 2.1 Device-as-Identity 与因果时钟
- **设备标识**：每台设备首次启动时生成 Ed25519（签名）与 X25519（密钥协商）密钥对，全局唯一 `DeviceId = BLAKE3(ed25519_pub)`，界面展示前 4 字节短指纹（如 `A7F3-92C1`）。桌面端密钥以 `0600` 权限存于数据目录 `device_identity.key`，Android 端通过 `AndroidKeyStore` 保护，iOS 端通过 Keychain 保护（未签名模拟器构建在 `#if targetEnvironment(simulator)` 下安全回退为 `0600` 权限文件 `sim_identity_secret.key`）。
- **会话标识**：
  - 1v1 直聊：`BLAKE3("chat" || sort(device_a, device_b))`，双端确定性一致。
  - 群聊：基于 UUIDv7 派生 32 字节 `ConversationId`。
  - Self 设备簇：`BLAKE3("self_cluster" || self_device_id)`，收包时将对端的 `self_cluster(peer_id)` 映射到本地统一的「我的设备」会话。
- **64 位 HLC（Hybrid Logical Clock）**：高 48 位为物理毫秒时间戳，低 16 位为单调逻辑计数器；接收远端时间戳时限制最大超前漂移 `MAX_DRIFT_MS = 3_600_000`（1 小时），并保证编码值始终落在 SQLite 有符号 `i64` 非负范围内。

### 2.2 双向 SPAKE2 配对与无 PIN 升级
- **信任等级（`TrustLevel`）**：`Unverified (0)` -> `Verified (1)` -> `SelfCluster (2)`。
- **v2 双向 SPAKE2 握手**：发起方生成 6 位一次性 PIN 发送 `PairingStart`；响应方输入 PIN 回复携带角色 MAC 的 `PairingProof`；发起方核验后返回 `PairingFinish`，仅当双方均同意 `mark_as_self` 时才升级为 `SelfCluster`，任意阶段超时（120 秒）、取消或 PIN 错误均不提升信任。
- **已验证设备无 PIN 升级**：已处于 `Verified` 的设备之间支持通过 `SelfUpgradeRequest` / `SelfUpgradeResponse`（携带 16 字节随机 nonce 与固定 Ed25519 签名）在双端确认后直接升级为 `SelfCluster`，无需再次输入 PIN。

### 2.3 SelfCluster 成员自动互认与撤销同步
- 设备簇维护 `self_cluster_roster` 表（单帧最多交换 `MAX_SELF_CLUSTER_ROSTER_ENTRIES = 128` 条）。
- 当设备 A 已与 B 属于 `SelfCluster`，随后 B 与 C 建立 `SelfCluster` 时，B 会通过签名的 `SelfClusterRoster` 凭证帧向 A 与 C 同步成员公钥与地址，使 A 与 C 自动完成 `SelfCluster` 互认，并触发 `SelfClusterAutoLinked` 事件。
- 任意成员移除某台设备时写入 `revoked = true` 的 HLC 墓碑并广播；冲突消解采用 `(updated_hlc, revoked)` LWW 规则（同 HLC 下 `revoked = true` 优先），防止离线旧节点重连后导致已撤销设备复活；若之后手动重新配对，新 HLC 严格大于墓碑即可重新加入。

### 2.4 端到端加密与群 Epoch 轮换
- **1v1 与 SelfCluster**：通过 X25519 ECDH 派生共享密钥，使用 AEAD（关联数据为 `conv_id`）加密 `MessageView`，并附带发送方 Ed25519 签名。
- **群组 Epoch 密钥**：建群、邀请新成员、移除成员或手动轮换时递增 `epoch` 并通过 1v1 E2EE 通道发送签名的 `GroupKeyDist`。
- **离线自愈与边界**：离线成员的群密钥分发记录在 `pending_group_keys`，重连后优先于离线消息补发；若收到未知 Epoch 的群消息，触发带冷却时间的 `GroupKeySyncRequest` 拉取最新密钥。本地每个群最多保留 `MAX_RETAINED_GROUP_EPOCHS = 16` 个历史 Epoch 密钥以平衡跨网段解密与前向安全窗口。

### 2.5 2FA TOTP 保险库（RFC 6238）
- 支持 SHA1 / SHA256 / SHA512、6/8 位验证码、自定义周期与 `otpauth://totp/` 解析。
- **Fail-Closed 存储与同步**：未启用本地存储加密时拒绝一切 TOTP 读写；同步帧（`TotpVaultSyncReq` / `TotpVaultSync`）仅在 `SelfCluster` 成员间传输，按 `(updated_hlc, updated_by)` LWW CRDT 合并；删除操作写入 `deleted = 1` 墓碑并立即清空密钥字节。

---

## 3. QUIC 传输与分片文件引擎

### 3.1 局域网发现与 QUIC 拆分通道（`blink-net`）
- **节点发现与代理绕过**：默认开启 mDNS（`_blinkim._udp.local.`）与 UDP 兜底广播，并对网卡枚举做 TUN/虚拟代理网卡过滤、子网精确匹配、UDP 单播即时应答与已知设备并发探测（iOS 端同步配合原生 Bonjour 发现）；同时支持通过 `connect_manual_address("IP:Port")` 跨 NAT / 模拟器网段直连（通过签名 `Heartbeat` 交换端口与公钥并建立双向回程路由）。
- **TLS 显式 Provider 与并发建连保护**：`tls.rs` 显式传入 `ring` provider 通过 `builder_with_provider` 构建 QUIC `ServerConfig` 并校验 `quic_initial_suite`（适配 `quinn-proto >= 0.11.18` / `rustls >= 0.23.49`）；`accept` 与 `get_or_connect` 在同地址已有存活连接时不再覆盖槽位，避免双方并发建连时清空已认证的 `heartbeat_peer`。
- **控制面与数据面隔离**：入站分发拆分为独立的 `control_tx`（承载 `ControlFrame` 与 `EncryptedMessageEnvelope`）和 `blob_tx`（承载 `BlobFrame`），并由 `MAX_CONCURRENT_BLOB_TASKS = 8` 信号量限制并发 Blob 任务，避免大文件分片拥塞心跳、输入状态、消息收发与配对信令。

### 3.2 1 MiB 流水线分片传输与断点续传（`blink-sdk/src/transfer/`）
- **分片规格**：默认分片大小 `DEFAULT_CHUNK_SIZE = 1 MiB`（`1,048,576` 字节），文件密钥为随机 32 字节 `file_key`，每个分片经 `FileChunkCipher`（XChaCha20-Poly1305）原地加解密，避免额外内存拷贝。
- **原始帧封装**：发送端读取文件（LRU 缓存最多 `MAX_OPEN_SEND_FILES = 8` 个文件句柄）、在 `spawn_blocking` 中通过深度 `SEND_PIPELINE_DEPTH = 4` 的通道流水线加密，并以 `StreamKind::BlobChunkRaw` 二进制直出，避免 bincode 序列化大字节数组的额外开销。
- **批量调度与窗口控制**：接收端以 `MAX_CONCURRENT_CHUNK_REQUESTS = 16` 滑动窗口调度缺失分片，单帧最多批量请求 `MAX_REQUEST_CHUNKS_PER_FRAME = 64` 个分片索引（`BlobFrame::RequestChunks`），分片超时 5 秒自动重发，空闲 30 秒超时落盘位图。
- **跨重启断点续传**：下载过程定位写入 `<dest_path>.blinkpart`，每 500 ms 将 `received_bitmap` 持久化到 SQLite `blobs.chunk_bitmap`。重启或重新发起下载时若 `.blinkpart` 大小与位图校验通过，直接跳过已收分片。
- **取消下载与完整性校验**：调用 `cancel_download(hash, keep_partial)` 可即时中断下载并向发送方发送 `BlobFrame::Cancel`（发送方写入 30 秒取消墓碑并驱逐文件句柄缓存）；全部分片收齐后在阻塞线程池校验全量 BLAKE3 哈希，匹配后原子重命名为目标文件并清空 `chunk_bitmap`。
- **自动下载阈值**：小于等于 `DEFAULT_AUTO_DOWNLOAD_LIMIT = 5 MiB` 的入站文件自动触发下载；剪贴板内容超过 `CLIPBOARD_INLINE_LIMIT = 10 MiB` 自动降级为按需拉取的文件卡片。
- **Android 沙盒适配**：发送本地文件缓存至 `blobs/` 时，桌面端优先尝试 `hard_link` 零拷贝再回退 `copy`；Android 端直接走 `copy` 以避免触发 SELinux `avc: denied { link }` 审计日志。

### 3.3 局域网快传（Quick Drop，`blink-sdk/src/quick_drop/`）
- **零聊天库污染直传**：复用 1 MiB `FileChunkCipher`（XChaCha20-Poly1305）与 `StreamKind::BlobChunkRaw` 传输通道，但不写入 `blobs/` 托管缓存、IM `messages` 或内存 `FTS5`，默认落盘至系统下载目录（`Downloads/BlinkIM` / `Download/BlinkIM`）。
- **签名控制信令与接收策略**：Offer / Response / Cancel / Complete 均带独立域分隔符与 Ed25519 签名；支持 `AutoAcceptSelf`、`AutoAcceptAll`、`AlwaysAsk` 三种接收策略，并保留最近 `QUICK_DROP_MAX_HISTORY = 30` 条会话历史。
- **边界与流式大文件策略**：单次会话最多 `5,000` 个文件、目录最大深度 `32`、并发文件传输数 `2`、进度事件节流 `100 ms`；超过 `QUICK_DROP_PREHASH_LIMIT_BYTES = 256 MiB` 的文件跳过发送前预哈希，降低大文件准备延迟。

---

## 4. 本地数据架构与缓存治理（`blink-store`）

### 4.1 SQLite WAL 配置与加密方案
- **数据库路径**：`<data_dir>/blinkim.db`（macOS 为 `~/Library/Application Support/BlinkIM`，Windows 为 `%LOCALAPPDATA%\BlinkIM`，Linux 为 `$XDG_DATA_HOME/blinkim`）。
- **核心 PRAGMA**：
  - `journal_mode = WAL`、`synchronous = NORMAL`、`foreign_keys = ON`、`busy_timeout = 5000`
  - `auto_vacuum = INCREMENTAL`、`cache_size = -16000`（16 MiB）、`temp_store = MEMORY`、`mmap_size = 67108864`（64 MiB）
- **落盘二进制密封（`SCHEMA_VERSION = 2`）**：
  - 存储密钥由本地设备 Ed25519 私钥经 `BLAKE3::derive_key("blinkim-local-storage-v1", ...)` 派生。
  - 密文列采用紧凑二进制格式 `[tag(1B) | nonce(12B) | ciphertext | poly1305_tag(16B)]`（`0x01` 表示 ChaCha20-Poly1305，`0x00` 仅用于测试明文模式），替代旧版 v1 的 `enc:v1:<hex>:<hex>` 文本编码并在打开旧库时自动完成原地事务迁移。

### 4.2 核心数据表概览

| 数据表 | 职责与关键设计 |
| --- | --- |
| `devices` / `local_device_names` | 设备公钥、信任等级、最近地址与本地自定义备注名 |
| `conversations` | 会话元数据；包含反范式加密字段 `last_preview`，列表查询无需关联消息表 |
| `conversation_members` | 会话成员、角色与已读 HLC 游标；成员删除触发器自动清理待发消息与待发群密钥 |
| `group_keys` / `pending_group_keys` | 群 Epoch 密钥（复合主键 `(conv_id, epoch)`，每群上限 16 个）与离线待补发队列 |
| `messages` | 加密正文 `body_blob`、HLC 索引 `(conv_id, hlc_ts DESC)`、部分索引 `blob_hash`（供 GC 快速判定引用） |
| `pending_deliveries` | 逐接收方待投递队列，`ON DELETE CASCADE` 关联 `messages` |
| `message_reactions` | 表情回应，`ON DELETE CASCADE` 关联 `messages` |
| `blobs` | 内容寻址文件元数据，包含 `chunk_bitmap`、`last_accessed_at`、`is_managed`、`thumb_path` |
| `clipboard_items` | 加密剪贴板历史，每次插入后自动裁剪保留最新 `MAX_CLIPBOARD_ITEMS = 500` 条 |
| `totp_entries` | Fail-closed 加密 TOTP 条目与 LWW 版本/墓碑元数据 |
| `self_cluster_roster` | 设备簇成员与撤销墓碑表（HLC LWW） |

### 4.3 内存 FTS5 与异步水合
- 全文检索虚表 `messages_fts`（`unicode61` 分词器）仅创建在独立内存 SQLite 连接中，绝不将明文索引写入磁盘。
- 打开数据库时统计活跃消息数：
  - `<= 5,000` 条（`ASYNC_FTS_THRESHOLD`）：同步水合，启动即就绪。
  - `> 5,000` 条：主流程立即返回，后台线程 `blink-fts-hydrate` 使用只读连接异步解密构建索引；水合期间的增量插入/撤回/删会话操作暂存至 `FtsState.pending`，构建完成后原子回放并唤醒等待中的搜索请求。
- 搜索语法对含标点/引号的输入自动回退为双引号短语转义，避免 FTS5 语法错误。

### 4.4 托管缓存 GC 与空间统计
- **托管与外部隔离**：`blobs.is_managed = 1` 表示位于 `<data_dir>/blobs/` 或 `<data_dir>/thumbs/` 的应用托管缓存；用户主动选择下载到外部目录或发送源路径的文件标记为 `is_managed = 0`，GC 流程永远不会删除外部文件。
- **三阶段 GC（`run_blob_gc(max_managed_bytes, min_orphan_age_secs)`）**：
  1. 删除未被 `messages.blob_hash` 或 `clipboard_items.blob_hash` 引用且超过最小留存时间的托管孤儿文件及其缩略图、`.blinkpart`。
  2. 若托管缓存总字节数超出配额，按 `last_accessed_at ASC`（LRU）逐出最旧的托管本地副本与缩略图，同时保留 `blobs` 元数据记录以便后续按需重新拉取。
  3. 扫描清理 `blobs/` 与 `downloads/` 下超期的残留 `.blinkpart` 文件（跳过活跃下载），并在产生回收时执行 `PRAGMA incremental_vacuum(64)` 归还数据库空闲页。
- **自动触发与手动清理**：客户端启动 5 秒后在后台自动以默认配额（`DEFAULT_MANAGED_BLOB_QUOTA_BYTES = 1 GiB`、`DEFAULT_ORPHAN_MIN_AGE_SECS = 24h`）执行一次 GC；桌面端与 Android 端设置页均可查看 `BlobStorageStats` 并触发一键清理（`min_orphan_age_secs = 0`）。

### 4.5 应用级全量加密备份与恢复（`BLINKBK2` / `.blinkbackup`）
- **流式分块容器（`crates/blink-crypto/src/backup_v2/`）**：采用 48 字节头部（作为 Manifest AEAD 的 AAD）+ 1 MiB 分块 `XChaCha20-Poly1305` 流式加密 + 尾部加密 Manifest（支持 `O(1)` 预览摘要）+ 全流 `BLAKE3` 校验；主密钥由 `PBKDF2-HMAC-SHA256`（`600,000` 次迭代，强制 ≥ 8 个 Unicode 字符口令）派生。已移除旧版 `BLINKBK1` 格式及独立 TOTP 加密备份，2FA 专项迁移统一使用 `otpauth://` 与 Google Authenticator URI。
- **跨密钥逻辑重密封（`crates/blink-store/src/backup/`）**：导出时使用源设备 `storage_cipher` 解密各业务表写入加密流，跳过瞬态表（`pending_deliveries`、`pending_group_keys`）与内存 FTS5，附件仅打包托管副本（`is_managed = 1`）；导入时按目标设备密钥重新密封并重建内存 FTS5。
- **双模式安全恢复（`crates/blink-sdk/src/backup/`）**：
  - **`MergeIntoCurrent`**：保留当前设备身份，单事务合并设备备注、会话、消息、表情回应、TOTP（去重）与可选托管附件，禁止对已存在低信任设备静默提权，完成后广播 `BlinkEvent::AppBackupRestored`。
  - **`ReplaceIdentity`**：三端均在 `shutdown()` 前预校验归档、口令与身份字段；离线阶段在 `.restore_staging_<uuid>/` 构建新库与附件，写入恢复私钥失败时自动回滚 `.pre_restore_bak_<uuid>/`；桌面端替换完成后自动热重载 `BlinkClient`，移动端提示重启应用。

---

## 5. 跨平台 UI 与 FFI 架构

- **UniFFI 边界（`crates/blink-ffi`）**：按 `enums.rs`（强类型 `uniffi::Enum`）、`records.rs`、`mappers.rs`、`events.rs` 与 `client/{mod,chat,devices,totp,quick_drop,backup}.rs` 模块化组织，通过 UniFFI 0.28 将 `BlinkClient` 暴露为线程安全的对象接口与事件回调，支持分页消息读取（批量关联 `blobs` 避免 N+1）、文件下载/取消、缓存统计/GC、TOTP 完整 CRUD、SelfCluster 管理、剪贴板操作以及应用级加密备份导出/预览/合并与离线替换身份；由 `cargo run -p xtask -- check-bindings` 校验 Kotlin 与 Swift 生成绑定一致性。
- **桌面端（`crates/blink-app`）**：基于 `cpui 0.4.3` 构建，采用 `state/`（含 `app_backup.rs`）、`components/`、`views/chat/`、`views/quick_drop/`、`views/webdav/`、`views/{devices,clipboard,totp,settings}`、`dialogs/`（含 `app_backup.rs` 掩码口令、破坏性确认与热重载）、`toolbox.rs`、`palette.rs`（平台自适应 `Cmd+K` / `Ctrl+K`）、`desktop_os/{mod,macos,windows,windows_tray,linux_tray,share_ipc,share_menu,updater}.rs`（macOS/Windows/Linux 通知、Windows `Shell_NotifyIconW` / Linux `ksni` 系统托盘、`close_to_background` 常驻、系统右键快传与签名自更新，且 Linux 端已对 `$APPIMAGE` 运行路径与 `_NET_WM_ICON` 窗口图标做原生适配）、聊天回到底部浮动胶囊（`views/chat/system_row.rs`）及磁盘缓存 JPEG 缩略图；Linux 分发支持 `scripts/build-linux-appimage.sh`（基于 Ubuntu 22.04 / GLIBC 2.35 与 `packaging/linux/blinkim.desktop`）打包 AppImage 与 `.tar.gz`。
- **Android 端（`mobile/android`）**：基于 Jetpack Compose + Material 3，采用 `BlinkEngineGateway` 抽象 + 6 个分域控制器（`ChatController`、`DevicesController`、`TotpController`、`QuickDropController`、`ClipboardController`、`AppBackupController`）与薄 `BlinkViewModel.kt` 聚合根，并配套纯 JVM 协程单测 `BlinkControllersTest`；`MainActivity.kt` 管理四主标签（`ChatListScreen`、`DevicesScreen`、`ToolboxScreen`、`SettingsScreen` 含应用级加密备份弹窗 `AppBackupDialog` 与 SAF 读写）及全屏叠层（`ChatDetailScreen` 含 `ChatJumpToBottomPill`、`ToolboxDetailScreen`、图片全屏预览），并通过 `.QuickDropShareActivity` + `QuickDropShareDialog.kt` 支持系统分享直达快传。
  - **可扩展工具箱设计**：`ToolboxScreen.kt` 通过 `ToolboxRegistry` 以 2 列功能卡片网格呈现工具入口，点击后以独立全屏叠层打开对应详情页（`ui/screens/quickdrop/`、`ui/screens/totp/`、`ClipboardScreen`），便于后续平滑扩展新工具。
  - **Mist Glass 60-30-10 视觉系统**：`BlinkTheme.kt`（`DshPalette`）维护 L0 语义令牌，`ui/components/`（`GlassSurface.kt`、`GlassHeader.kt`、`GlassInputs.kt`、`GlassDialog.kt`、`StatusBadge.kt` 等）提供 L1 原子组件；主页面与子页面统一使用无边框悬浮顶栏，筛选胶囊与分段控件统一使用 `controlTrack` 轨道底色；全量 `GlassDialog` 配备右上角圆形关闭按钮与 50/50 等宽 `CircleShape` 胶囊底栏。
  - **无障碍与隐私保护**：当全屏叠层处于前景时自动屏蔽底层标签页的无障碍语义节点；打开 2FA 验证器详情页时自动设置 `WindowManager.LayoutParams.FLAG_SECURE` 防止截屏与最近任务缩略图泄露。
- **iOS 端（`mobile/ios`）**：基于 SwiftUI + `BlinkFFI.xcframework`（通过 `mobile/ios/scripts/build-xcframework.sh` 与 `project.yml` 构建），采用 `Engine/BlinkEngineGateway` 协议 + 6 个分域 `Stores/`（`ChatStore`、`DevicesStore`、`TotpStore`、`QuickDropStore`、`ClipboardStore`、`AppBackupStore`，其中备份 PBKDF2/I/O 在后台线程执行）与薄 `BlinkViewModel.swift`，并配套 `Tests/BlinkIMTests/`（`MockBlinkEngineGateway`）；设置页集成 `AppBackupSheet.swift`（`ShareLink` / `UIDocumentPicker`）；`ChatDetailView.swift` 已集成底部哨兵追踪与智能自动滚动的回到底部浮动胶囊（含新消息未读计数）；`I18n/` 按 `zh-CN` / `en-US` / `ja-JP` / `ko-KR` 分文件维护。
  - **视图与系统分享扩展**：`RootTabView` 托管悬浮玻璃底部四标签（`ChatListView`、`DevicesView`、`ToolboxView`、`SettingsView`，在 iOS 26+ 渐进采用原生 Liquid Glass）；`Views/Toolbox/BlinkToolboxRegistry.swift` 声明式管理工具箱入口并推入 `QuickDropView`、`TotpView`、`ClipboardView`；`Views/Chat/` 拆分为 `ChatDetailView`、`MessageBubbleView`、`ChatComposerView`、`ChatAttachmentCard` 等模块；新增 `ShareExtension/` 独立目标，通过 App Group（`group.dev.blinkim.ios`）与 `Share/BlinkShareHandoff.swift` 将系统分享菜单中的图片、视频、文件与文本安全暂存并交接给主 App `ShareHandoffSheet` 直达聊天或局域网快传。
  - **双端一致的组件与主题**：`Theme/BlinkPalette.swift` 维护 L0 语义令牌与 6 套强调色（日夜双模式），`Components/`（`BlinkGlassCard.swift`、`BlinkBackdrop.swift`、`BlinkControls.swift`、`BlinkSheetScaffold.swift`、`BlinkStatusBadge.swift` 等）提供 L1 原子组件。
  - **调试与验收钩子**：`#if DEBUG` 下支持通过 `SIMCTL_CHILD_BLINK_TAB`、`SIMCTL_CHILD_BLINK_TOOL`、`SIMCTL_CHILD_BLINK_SHEET`、`SIMCTL_CHILD_BLINK_THEME` 环境变量在模拟器直达指定页签、子页面、抽屉与浅/深色主题。已验证与 Android 模拟器的局域网 QUIC 握手与端到端加密消息互通。

---

## 6. 性能基准测试体系（`blink-bench`）

`crates/blink-bench` 提供 5 层端到端微基准与系统基准，供本地按需运行（CI 工作流不运行性能基准门禁，仅执行 `rust-test` 与 `android-build-and-test`）。通过 `./scripts/run-benchmarks.sh` 运行，支持 `--quick`、`--full`、`--filter <pat>`、`--json <path>`、`--markdown <path>` 及 `--compare <baseline.json> --threshold <pct>`（默认回归阈值 `15.0%`，超阈值返回退出码 `2`）：

| 层级 | 覆盖场景 |
| --- | --- |
| `crypto/*` | 64 MiB BLAKE3 哈希、1 MiB 分片原地加密/解密 vs 分配拷贝对比、256B 消息 AEAD + Ed25519 封装 |
| `store/*` | 1 万条加密消息写入、1 万条冷启动非阻塞打开 vs FTS 就绪耗时、百会话列表、带表情回应的分页查询、FTS5 常规/标点检索、批量 vs 逐条 Blob 查询、4 线程并发读写检索、1,000 孤儿 Blob GC |
| `net/*` | 64 MiB QUIC `BlobChunkRaw` 原始帧 vs `bincode` 吞吐对比、64 MiB 大文件传输负载下的控制帧延迟 |
| `sdk/*` & `ffi/*` | 16 MiB / 64 MiB 端到端文件传输、32 MiB 50% 断点续传、10 成员群扇出、FFI 100 条文件消息列表 |
| `app/*` | 4K PNG（3840x2160）冷缩略图生成 vs 768x432 磁盘 JPEG 缓存热读 |
