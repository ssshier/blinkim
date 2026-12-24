# Feature Spec: 应用级全量加密数据备份与恢复（`.blinkbackup` v2）

- **日期**：2026-12-23
- **状态**：Implemented（桌面端 / Android / iOS 全端已落地；后续于 `f1a47d8` 移除旧版 `BLINKBK1` 兼容及独立 TOTP 加密备份，口令下限统一提升至 8 个 Unicode 字符）
- **关联 Milestone / Issue**：`v0.3.0`（数据安全与换机能力）

---

## 1. 目标与非目标（Goals / Non-Goals）

### Goals
- 提供**跨平台统一的应用级加密备份与恢复能力**（Desktop / Android / iOS），以单个用户口令保护的 `.blinkbackup`（`BLINKBK2`）文件承载全量应用状态。
- 覆盖核心本地数据：设备身份私钥（`StoredIdentitySecret`，可选）、已配对与 `SelfCluster` 设备名册（`devices` / `local_device_names` / `self_cluster_roster`）、会话与成员（`conversations` / `conversation_members`）、群 Epoch 密钥（`group_keys`）、消息与表情回应（`messages` / `message_reactions`）、2FA TOTP 库（`totp_entries`）、剪贴板历史（`clipboard_items`），以及**可选的受管附件与缩略图**（`blobs` 中 `is_managed = 1` 的文件）。
- 采用**流式分块 AEAD 加密（1 MiB/块）**，避免大库或含附件备份在移动端触发 OOM；在恢复前提供**仅解开 Manifest 的快速校验与摘要预览**。
- 明确区分两种恢复模式：
  1. **整机替换恢复（`ReplaceIdentity`）**：恢复设备私钥与全量数据，用于换机/重装系统。
  2. **合并导入（`MergeIntoCurrent`）**：保留当前设备身份，增量合并 TOTP、历史会话/消息、联系人备注与可选附件。
- 向后兼容读取既有 `BLINKBK1`（TOTP / Identity）备份文件。
- 零新增第三方 C/原生压缩依赖，保持 Android NDK 与 iOS XCFramework 跨平台编译零阻力（Header 预留 `flags` 位供后续扩展压缩）。

### Non-Goals
- **不做**云端托管、自动上传网盘或中心服务器同步（严格坚持 Local-first / 零服务器原则）。
- **不做**实时局域网直连换机向导（本 Spec 产出的 `BLINKBK2` 流式编码器将为后续 QUIC 直连换机复用，但不在此期实现）。
- **不打包**用户外部路径文件（`blobs.is_managed = 0` 的原始文件路径仅保留元信息，不读取外部原文件，避免跨 OS 路径失效与越权读取）。
- **不备份**临时下载半成品（`.blinkpart`）、内存 FTS5 索引（恢复后自动重建）、桌面端窗口几何/WebDAV 本机共享路径（OS 强相关，不跨端迁移）。

---

## 2. 领域模型与协议契约

### 2.1 `.blinkbackup` v2（`BLINKBK2`）容器格式（`blink-crypto`）

```text
+-------------------------------------------------------------------+
| Plaintext Header (48 bytes, used as AAD for Manifest AEAD)        |
|  [0..8]   MAGIC            = b"BLINKBK2"                          |
|  [8..12]  format_version   = 2u32 (big-endian)                    |
|  [12..16] flags            = 0u32 (bit0 reserved for compression) |
|  [16..20] kdf_iters        = 600_000u32 BE (10_000..=5_000_000)   |
|  [20..36] salt             = 16B random (OsRng)                   |
|  [36..44] manifest_offset  = u64 BE (byte offset after last chunk)|
|  [44..48] manifest_ct_len  = u32 BE (max 1 MiB, incl. 16B tag)    |
+-------------------------------------------------------------------+
| Encrypted Chunk Stream (starts at offset 48, 0..total_chunks)     |
|  stream_key = blake3::derive_key("blinkim-backup-v2-stream",      |
|                                  &master_key)                     |
|  Per chunk:                                                       |
|    chunk_index : u32 BE (0, 1, 2, ...)                            |
|    plain_len   : u32 BE (1..=DEFAULT_CHUNK_SIZE)                  |
|    is_final    : u8     (0 or 1; only last chunk is 1)            |
|    nonce       : 24B random (OsRng)                               |
|    ciphertext  : plain_len + 16B Poly1305 tag                     |
|    AAD         = b"BLINKBK2" || salt || chunk_index_be            |
|                  || plain_len_be || is_final                      |
+-------------------------------------------------------------------+
| Encrypted Manifest Footer (at manifest_offset)                    |
|  manifest_nonce : 24B random (OsRng)                              |
|  manifest_ct    : manifest_ct_len bytes                           |
|  XChaCha20-Poly1305(key = master_key, nonce = manifest_nonce,     |
|                     aad = header[0..48], plain = JSON Manifest)   |
+-------------------------------------------------------------------+
```

> 将加密 Manifest 置于文件尾、并在 48 字节头部记录 `manifest_offset`，既保证写入端严格单遍流式落盘（`O(1 MiB)` 内存，写完全部块后只需 seek 回 0 填头），又保证读取端 `inspect` 只需 seek 一次即可 `O(1)` 预览任意大小归档的摘要。

- **密钥派生**：`master_key = PBKDF2-HMAC-SHA256(passphrase, salt, kdf_iters)`（与 `BLINKBK1` 一致，口令长度下限 `MIN_BACKUP_PASSPHRASE_LEN = 6`，UI 层建议 10+ 字符强口令提示）。
- **防截断/防重排校验**：
  - 每个分块绑定 `chunk_index` 与 `is_final` 到 AEAD AAD。
  - 解密完成后，校验解密流总块数 `== manifest.total_chunks`、最后一块 `is_final == 1`，且全流明文 `BLAKE3` 哈希 `== manifest.payload_blake3`。
- **流内记录帧（Plaintext Record Stream）**：
  - 统一帧格式：`[record_tag: u8][payload_len: u32 BE][payload_bytes]`（单帧上限 `4 MiB`）。
  - `0x01 Identity`：`StoredIdentitySecret`（JSON，仅当 `include_identity = true`）。
  - `0x02 CoreTables`：`devices`、`local_device_names`、`self_cluster_roster`、`conversations`、`conversation_members`、`group_keys`、`totp_entries`、`clipboard_items`（按表分帧，单帧不超过 500 条）。
  - `0x03 MessageBatch`：每批最多 500 条已解密 `MessageBackupRow` + 关联 `message_reactions`。
  - `0x04 BlobMetaBatch`：`blobs` 表元数据（保留 `is_managed`、`blake3_hash`、`file_name`、`size_bytes`、`mime_type`）。
  - `0x05 BlobFileSlice`：`{ blake3_hash: [u8; 32], kind: Main | Thumb, offset: u64, data: Vec<u8> }`（仅当 `include_blobs = true` 且 `is_managed == 1`，按 512 KiB 切片写入）。
  - `0xFF EndOfStream`：流结束标记。

### 2.2 新增领域类型（`blink-core`）

新增 `crates/blink-core/src/backup.rs` 并在 `lib.rs` 导出：

- `AppBackupScope`：
  - `include_identity: bool`（默认 `true`）
  - `include_blobs: bool`（默认 `false`，即轻量化核心备份）
  - `include_clipboard: bool`（默认 `true`）
- `AppBackupMode` / `AppRestoreMode`：
  - `ReplaceIdentity`（换机/重装：替换本机身份与全量库，要求备份内含身份私钥）
  - `MergeIntoCurrent`（保留当前设备身份：合并 TOTP、会话/消息/反应、设备备注与可选附件）
- `AppBackupSummary`（预览与导出结果）：
  - `format_version: u32`（`1` 或 `2`）
  - `exported_at_ms: u64`
  - `source_device_id: Option<DeviceId>`
  - `source_nickname: Option<String>`
  - `source_os: Option<PlatformOs>`
  - `includes_identity: bool`
  - `includes_blobs: bool`
  - `device_count: u32`
  - `conversation_count: u32`
  - `message_count: u32`
  - `totp_count: u32`
  - `clipboard_count: u32`
  - `blob_count: u32`
  - `blob_total_bytes: u64`
  - `archive_size_bytes: u64`
- `AppRestoreReport`：
  - `mode: AppRestoreMode`
  - `identity_replaced: bool`
  - `devices_imported: u32`
  - `conversations_imported: u32`
  - `messages_imported: u32`
  - `totp_imported: u32`
  - `totp_skipped_duplicates: u32`
  - `clipboard_imported: u32`
  - `blobs_restored: u32`
  - `restart_required: bool`（`ReplaceIdentity` 离线恢复后由宿主重启 `BlinkClient`）

### 2.3 协议帧与事件变更（`blink-core`）
- **网络 `ControlFrame`**：无变更（纯本地导入/导出，不产生新网络协议帧）。
- **`BlinkEvent`**（末尾追加）：
  - `AppBackupRestored { report: AppRestoreReport }`（用于 `MergeIntoCurrent` 完成后通知 UI 刷新会话、设备、TOTP、剪贴板列表）。

### 2.4 FFI 契约变更（`blink-ffi`）
- 新增 `#[derive(uniffi::Enum)]`：`FfiAppRestoreMode`（`ReplaceIdentity`、`MergeIntoCurrent`）。
- 新增 `#[derive(uniffi::Record)]`：`FfiAppBackupOptions`、`FfiAppBackupSummary`、`FfiAppRestoreReport`。
- 新增 `FfiBlinkClient` 方法：
  - `export_app_backup_to_file(&self, output_path: String, passphrase: String, options: FfiAppBackupOptions) -> Result<FfiAppBackupSummary, FfiBlinkError>`
  - `inspect_app_backup_file(&self, input_path: String, passphrase: String) -> Result<FfiAppBackupSummary, FfiBlinkError>`
  - `merge_app_backup_file(&self, input_path: String, passphrase: String) -> Result<FfiAppRestoreReport, FfiBlinkError>`
- 新增顶层静态 FFI 函数（供客户端在 `shutdown()` 之后、`start()` 之前执行原子换机恢复）：
  - `restore_app_backup_replace_identity(data_dir: String, archive_path: String, passphrase: String, adapters: Arc<dyn FfiPlatformAdapters>) -> Result<FfiAppRestoreReport, FfiBlinkError>`
- 执行 `cargo run -p xtask -- gen-bindings` 同步更新 Kotlin 与 Swift 绑定，并通过 `check-bindings` 门禁。

---

## 3. 存储与生命周期

### 3.1 SQLite Schema 与加密重密封
- **Schema 版本**：无需变更 `SCHEMA_VERSION`（沿用 v2 表结构）。
- **静态加密处理**：
  - 导出时，`BlinkStore` 使用当前设备的 `storage_cipher` 解密 `messages.body_blob`、`conversations.last_preview`、`group_keys.sealed_key`、`clipboard_items.preview_blob`、`totp_entries.sealed_payload`，以逻辑结构写入加密流；**绝不**直接拷贝密文行（避免更换 `DeviceIdentity` 后无法解密）。
  - 导入时，使用目标设备的 `storage_cipher`（`ReplaceIdentity` 为备份内恢复出的私钥派生密钥；`MergeIntoCurrent` 为当前设备私钥派生密钥）重新密封入库。
- **不导出/恢复时清空的瞬态表**：
  - `pending_deliveries`、`pending_group_keys` 不写入备份；恢复后不保留过期的待重发队列，避免旧设备历史队列对局域网设备触发风暴重发。
  - 内存 FTS5 不写入备份；恢复完成后走现有 `BlinkStore` 启动逻辑（超过 `ASYNC_FTS_THRESHOLD` 自动后台水合，否则同步构建）。

### 3.2 受管附件（`blobs/`）处理
- 导出仅包含 `blobs` 表中 `is_managed = 1` 且本地文件可读的附件与 `thumb_path` 缩略图。
- 恢复时写入 `<data_dir>/blobs/<hex_blake3>`（缩略图写入 `<data_dir>/blobs/thumbs/<hex_blake3>.webp` 或原扩展名），并在 `blobs` 表中将 `local_path` / `thumb_path` 重写为当前目标设备的实际路径，且校验落盘文件 `BLAKE3 == blake3_hash`；校验不通过则拒绝写入并回滚。

### 3.3 默认命名规则、目录记忆与原子落盘
- **默认文件名**（`blink_core::backup::default_backup_filename`）：
  - 有设备名时：`blinkim-backup-<sanitized-device>-<YYYYMMDD-HHMMSS>.blinkbackup`（UTC 时间戳格式化，清洗路径非法字符，设备名最多保留 24 字符）。
  - 无设备名时：`blinkim-backup-<YYYYMMDD-HHMMSS>.blinkbackup`。
  - 每次导出均生成独立全量加密快照，天然支持多次备份并存不覆盖。
- **备份位置选择与目录记忆**：
  - PC 端弹出原生另存为/打开文件框，并将上次成功导出/导入的父目录持久化到 `desktop_prefs.json`（`last_backup_dir: Option<String>`），下次打开默认定位该目录（若目录已不存在则回退系统下载/文档目录）。
  - Android 端通过系统 SAF（`CreateDocument` / `OpenDocument`），iOS 端通过系统 `fileExporter` / `UIDocumentPicker` 选择任意本机/外接/网盘目录。
- **导出原子性**：先写入 `<output_path>.blinktmp`，全部流分块与 Manifest 写完并 `sync_all()` 后再原子 `rename` 到 `<output_path>`；任何失败立即删除 `.blinktmp`。
- **`MergeIntoCurrent` 恢复**：所有 SQLite 写入包裹在单个 `TRANSACTION` 内；附件先落盘校验哈希再提交事务，失败时事务回滚并清理本次新写入的临时附件。
- **`ReplaceIdentity` 恢复（离线原子替换）**：
  1. 先完整流式解密并校验 `payload_blake3` 与 `identity.is_some()`，不通过直接报错，**不触碰**现有数据和 Keychain/KeyStore。
  2. 在 `<data_dir>/.restore_staging_<uuid>/` 下创建新 `blinkim.db` 与 `blobs/`，事务导入全部记录并 `PRAGMA wal_checkpoint(TRUNCATE)` 关闭连接。
  3. 将现有 `blinkim.db`（及 `-wal`/`-shm`）和 `blobs/` 备份移动至 `<data_dir>/.pre_restore_bak_<uuid>/`。
  4. 调用 `adapters.save_identity_secret(...)` 写入恢复后的私钥；若失败则还原 `.pre_restore_bak_*` 并报错。
  5. 原子移入新 `blinkim.db` 与 `blobs/`，删除 `.restore_staging_*` 与 `.pre_restore_bak_*`。
  6. 若宿主启动时发现残留 `.restore_staging_*` 目录，自动清理。

---

## 4. 状态机与边界条件

### 4.1 备份与恢复状态流转

```text
[Export]
Idle -> SelectingOptions -> WritingTmp(progress) -> AtomicRename -> Done
                               | (error/cancel)
                               v
                         CleanupTmp -> Failed

[Restore]
Idle -> PickFile -> EnterPassphrase -> InspectManifest
                                           |
                    +----------------------+----------------------+
                    | (bad passphrase / tamper)                   | (ok: show summary)
                    v                                             v
              AuthFailed                                  ConfirmMode & Warning
                                                            |               |
                                               (MergeIntoCurrent)     (ReplaceIdentity)
                                                            |               |
                                                            v               v
                                                  TxImport + Rebuild   ShutdownClient
                                                  Caches & FTS5        -> StagingBuild
                                                            |          -> SwapIdentity&DB
                                                            v          -> RestartClient
                                                          Done               |
                                                                             v
                                                                           Done
```

### 4.2 异常与安全边界
- **口令错误 / 文件篡改 / 截断**：`inspect` 阶段即校验 Manifest AEAD；`restore` 阶段逐块校验 AAD + 最终全流 `BLAKE3`，任一字节篡改均直接 fail-closed，绝不部分导入。
- **空口令或弱口令**：导出强制要求 `passphrase.trim().len() >= 6`（与 `BLINKBK1` 保持一致），UI 层展示口令强度提示与二次确认输入，明确告知「口令丢失无法找回」。
- **`ReplaceIdentity` 身份冲突警告**：
  - 若备份不含 `identity`（例如仅 TOTP 备份或导出时取消勾选身份），UI 禁用「整机替换恢复」选项，服务端亦返回 `InvalidArgument`。
  - 勾选「整机替换恢复」时，弹窗二次确认提醒用户：**恢复后请勿让旧设备同时在同一局域网以旧身份运行**。
- **`MergeIntoCurrent` 信任与权限边界（禁止静默提权）**：
  - 绝不覆盖当前设备自身的 `devices` 记录和 `SelfCluster` 主身份。
  - 对于当前库中已存在且信任等级更低的设备，合并导入时**不得静默提权**为 `SelfCluster`（仅导入本地未见过的设备或保留现有较高/明确状态，且不导入备份中的旧 `SelfCluster` 身份私钥）。
  - `SelfCluster` 会话合并时，将备份中的原 `self_cluster(old_id)` 会话按目标策略映射为独立归档历史或合并进当前 `self_cluster(current_id)`（默认保留原 `conv_id` 作为只读历史会话，避免污染当前设备簇同步状态）。
- **单帧 / 磁盘空间保护**：
  - Manifest 上限 `1 MiB`，单条记录帧上限 `4 MiB`，防止恶意构造超大长度头引发 OOM。
  - `blobs` 写入严格使用 `hex(blake3_hash)` 作为文件名，杜绝备份元数据中 `file_name` 带来的路径穿越（`../`）。
- **并发与重入**：
  - `BlinkClient` 内部使用 `backup_op_lock: Mutex<()>` 串行化导出与合并恢复，防止并发多次点击导致临时文件冲突或锁争用。
- **v1 向后兼容**：
  - `inspect_app_backup_file` 与 `merge_app_backup_file` 检测到 `BLINKBK1` 魔数时，自动调用 `open_backup()` 构造等价的 `AppBackupSummary`（`format_version = 1`）并导入 TOTP 条目；`restore_app_backup_replace_identity` 若遇到含身份的 `BLINKBK1` 亦可恢复身份与 TOTP。

---

## 5. 模块归属与文件预算（≤ 500 行/文件）

| 端侧 / Crate | 文件路径（新增或修改） | 职责说明 | 预计行数 |
|---|---|---|---:|
| `blink-core` | `crates/blink-core/src/backup.rs`（新增） | `AppBackupScope`、`AppRestoreMode`、`AppBackupSummary`、`AppRestoreReport` | ~140 |
| `blink-core` | `crates/blink-core/src/protocol.rs`（修改） | `BlinkEvent::AppBackupRestored` 变体 | +5 |
| `blink-crypto` | `crates/blink-crypto/src/backup_v2.rs`（新增） | `BLINKBK2` 头/Manifest/流式分块 AEAD 编解码器与 `BLAKE3` 校验 | ~360 |
| `blink-crypto` | `crates/blink-crypto/src/backup.rs`（修改） | 复用 KDF 常量与 `BLINKBK1` 检测辅助 | +25 |
| `blink-store` | `crates/blink-store/src/backup_export.rs`（新增） | 解密导出各表逻辑快照与分批读取消息/附件元数据 | ~320 |
| `blink-store` | `crates/blink-store/src/backup_import.rs`（新增） | 事务化全量写入与 `MergeIntoCurrent` 合并逻辑、重建 FTS5 入口 | ~380 |
| `blink-sdk` | `crates/blink-sdk/src/backup/mod.rs`（新增） | 导出/预览/合并门面与并发锁 | ~260 |
| `blink-sdk` | `crates/blink-sdk/src/backup/restore_replace.rs`（新增） | `ReplaceIdentity` 离线暂存构建、原子替换与回滚 | ~320 |
| `blink-ffi` | `crates/blink-ffi/src/client/backup.rs`（新增） | FFI 导出、预览、合并与离线替换绑定及 Mapper | ~220 |
| `blink-i18n` | `crates/blink-i18n/locales/{zh-CN,en-US,ja-JP,ko-KR}.ftl`（修改） | 4 语备份/恢复文案、风险提示与错误提示 | +40/语 |
| Desktop | `crates/blink-app/src/dialogs/app_backup.rs`（新增） | 设置页「数据与备份」导出/预览/恢复弹窗 | ~340 |
| Desktop | `crates/blink-app/src/views/settings/storage.rs`（修改） | 在存储与数据分组挂载应用级备份/恢复入口 | +35 |
| Android | `mobile/android/.../controllers/BackupController.kt`（新增） | 备份导出、SAF 文件读写、预览与恢复重启编排 | ~240 |
| Android | `mobile/android/.../ui/screens/settings/AppBackupSheet.kt`（新增） | Mist Glass 风格备份/恢复底部抽屉与摘要确认 | ~280 |
| iOS | `mobile/ios/Sources/BlinkIM/Stores/BackupStore.swift`（新增） | `UIDocumentPicker` / `fileExporter` 桥接与恢复重启编排 | ~230 |
| iOS | `mobile/ios/Sources/BlinkIM/Views/AppBackupSheet.swift`（新增） | `BlinkSheetScaffold` 风格备份/恢复抽屉与 4 语词条 | ~260 |

---

## 6. 验收测试矩阵（Acceptance Matrix → TDD 用例）

| 编号 | 层级 | 测试场景与前置条件 | 期望断言 |
|---|---|---|---|
| T1 | L1 (`blink-crypto`) | `BLINKBK2` 写入多块流（> 2 MiB，跨 3 个分块）后正确解密；密文不含任何明文子串 | 解密结果逐字节一致，`payload_blake3` 匹配；错误口令报错 |
| T2 | L1 (`blink-crypto`) | 篡改 Header、Manifest、任意分块密文、交换两个分块顺序、截断最后一块（缺失 `is_final=1`） | 全部被 AEAD / 流校验拒绝，返回 `BlinkError::Crypto` |
| T3 | L1 (`blink-crypto`) | `BLINKBK1` 旧格式文件交给 v2 预览/打开入口 | 正确识别 `format_version = 1` 并解析 TOTP 与可选 Identity |
| T4 | L2 (`blink-store`) | 使用密钥 A 写入设备、群聊、群密钥、消息、反应、TOTP、剪贴板，导出逻辑快照后用密钥 B 导入新库 | 新库用密钥 B 正常解密全部记录，内存 FTS5 可检索到导入的中文/英文消息 |
| T5 | L3 (`blink-sdk`) | 端到端全量导出（含 `include_blobs = true`）→ 新目录调用 `restore_app_backup_replace_identity` → 启动新 `BlinkClient` | `self_device_id()` 与原设备一致；所有会话、群密钥、消息、TOTP、受管附件（`BLAKE3` 一致）完整可读写；`pending_deliveries` 为空 |
| T6 | L3 (`blink-sdk`) | 设备 B 已有部分 TOTP 和会话，对设备 A 的备份执行 `merge_app_backup_file` | 设备 B `self_device_id()` 不变；重复 TOTP 自动去重，新增 TOTP/消息入库，已存在低信任设备未被静默提权 |
| T7 | L3 (`blink-sdk`) | 模拟 `ReplaceIdentity` 过程中 `adapters.save_identity_secret` 失败 | 原 `blinkim.db` 与 `blobs/` 完整回滚，残留 staging 目录已清理，重启旧客户端数据无损 |
| T8 | L3 (`blink-sdk`) | 导出不含身份的备份，尝试执行 `ReplaceIdentity` | 返回 `BlinkError::InvalidArgument`，原目录零修改 |
| T9 | L2 (`blink-ffi`) | `xtask check-bindings`、`xtask check-loc`、Android `BackupController` Fake 单测、iOS `BackupStore` Mock 单测 | 绑定零漂移，全仓文件 ≤ 500 行，三端单测全绿 |
