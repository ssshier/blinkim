# Feature Spec: PC 局域网 WebDAV 文件共享服务

- **日期**：2026-12-21
- **状态**：Implemented
- **关联 Milestone / Issue**：`LAN-first Desktop Toolbox`

---

## 1. 目标与非目标（Goals / Non-Goals）

### Goals
- 在桌面端（macOS / Windows / Linux）内置轻量级局域网 **WebDAV 服务**（独立 crate `crates/blink-webdav`），让手机/平板/其他电脑直接通过成熟客户端（CX 文件管理器、Infuse、VidHub、VLC、Obsidian、Finder、rclone 等）浏览 PC 共享目录并流畅串流播放数十 GB 4K 视频（含外挂字幕自动加载）。
- **默认关闭、强制鉴权、默认只读 + 一键热切换读写**：
  - 首次使用默认关闭服务，需用户显式开启并添加至少一个共享目录。
  - 强制 HTTP Basic Auth（默认生成高强度随机密码，常时间比较，支持自定义用户名/密码与一键重置）。
  - **访问模式默认只读**（`allow_write = false`），工具箱界面提供一键开关热切换至**读写模式**，无需重启服务或中断正在播放的视频流。
- **零内存堆积大文件传输**：`GET`/`HEAD` 完整支持 `Accept-Ranges: bytes`、`206 Partial Content`（单段与开放区间 `bytes=N-` 及后缀区间 `bytes=-N`）及 `416`；读写模式 `PUT` 支持 `Content-Length`、`Transfer-Encoding: chunked` 与 `Expect: 100-continue` 流式直写磁盘。
- **仅桌面端引入**：`crates/blink-webdav` 仅被 `crates/blink-app` 依赖，不进入 `blink-ffi`，Android / iOS 二进制体积零增长。
- **桌面端工具箱集成**：注册进 `ToolboxRegistry`，提供服务启停、端口配置、只读/读写热切换开关、局域网地址展示与一键复制、**一键 E2EE 发送连接信息到“我的设备”（SelfCluster）**、共享目录增删管理，并完整同步 4 国语言（`zh-CN`、`en-US`、`ja-JP`、`ko-KR`）。

### Non-Goals
- 不实现 SMB/CIFS 服务端或移动端内置视频播放器（如 `libmpv`）。
- 不支持公网穿透、中继转发、匿名免密访问或自签名 TLS 证书管理。
- 不修改 `blink-core` 协议帧、`blink-store` SQLite Schema 或 `blink-ffi` UniFFI 契约。
- 不将 WebDAV 共享文件导入 BlinkIM `blobs/` 受管缓存，始终直接映射用户选定的本地目录。

---

## 2. 领域模型与协议契约

- **新增独立 Crate**：`crates/blink-webdav`（加入根 `Cargo.toml` workspace，仅被 `crates/blink-app` 依赖；零新增第三方网络/HTTP 依赖，直接基于工作区已有的 `tokio`、`percent-encoding`、`rand`、`serde`、`thiserror`、`tracing` 实现）。
- **核心类型（`blink-webdav`）**：
  - `SharedFolder { alias: String, root_path: PathBuf }`：将本地目录挂载为虚拟根下的 `/<alias>`。
  - `WebDavConfig { bind_addr: SocketAddr, username: String, password: String, allow_write: bool, shares: Vec<SharedFolder> }`
  - `WebDavRuntimeState`：内部持有 `Arc<AtomicBool>`（`allow_write`）与 `Arc<RwLock<WebDavAuthAndShares>>`，支持运行期热切换 `allow_write` 与更新共享目录/凭证。
  - `WebDavServer`：持有后台 Tokio 监听任务与 `watch::Sender<bool>` 停机信号，`Drop` 时自动优雅停止并释放端口。
  - `WebDavError`：`BindFailed`、`InvalidConfig`、`Io`。
- **HTTP/1.1 + WebDAV 协议子集**：
  - **所有模式开放**：`OPTIONS`（返回 `DAV: 1, 2` 及随模式变化的 `Allow` 头）、`PROPFIND`（Depth `0` / `1`，XML 响应严格转义并对 `<D:href>` 进行 RFC 3986 百分号编码，确保中文与空格路径兼容）、`GET`（支持 `Range` / `206` / `416` / `ETag` / `Last-Modified`）、`HEAD`。
  - **只读模式（`allow_write == false`）**：`PUT`、`DELETE`、`MKCOL`、`MOVE`、`COPY`、`PROPPATCH`、`LOCK`、`UNLOCK` 均返回 `405 Method Not Allowed`。
  - **读写模式（`allow_write == true`）**：开放 `PUT`（流式写盘）、`MKCOL`（创建目录）、`DELETE`（删除文件或目录）、`MOVE`（支持 `Destination` 与 `Overwrite`）、`COPY`（文件/目录复制）、轻量内存 `LOCK` / `UNLOCK`（兼容 macOS Finder 读写挂载）。
- **SDK 辅助暴露（`blink-sdk`）**：
  - 在 `BlinkClient` 公开 `pub fn preferred_lan_ip(&self) -> std::net::IpAddr`（复用已有 `detect_local_lan_ip` 智能过滤 VPN/虚拟网卡逻辑），供桌面端拼装局域网访问 URL。
- **FFI / 协议帧变更**：无。

---

## 3. 存储与生命周期

- **配置持久化**：在 `crates/blink-app/src/desktop_prefs.rs` 的 `DesktopPrefs` 中新增 `webdav: WebDavPrefs`（带 `#[serde(default)]` 向后兼容旧配置文件），存储于 `<data_dir>/desktop_prefs.json`：
  - `enabled: bool`（默认 `false`）
  - `port: u16`（默认 `18080`）
  - `username: String`（默认 `"blink"`）
  - `password: String`（首次缺省时自动生成 12 位随机强密码）
  - `allow_write: bool`（默认 `false`，严格只读）
  - `shares: Vec<WebDavSharePref>`（`alias` + `path`）
- **SQLite / `blobs/`**：不写入 SQLite，不占用 `blobs/` 配额。
- **生命周期与清理**：
  - 应用启动时若 `webdav.enabled == true` 且非 `:memory:` 模式，自动按持久化配置启动监听；若端口冲突则回退为未运行并在界面展示明确错误提示。
  - `BlinkApp` 退出或用户关闭开关时，通知 `WebDavServer` 停机并释放 TCP 监听端口。
  - 读写模式 `PUT` 中途断连时不会残留半写临时文件（若采用临时文件或截断清理）或明确返回错误。

---

## 4. 状态机与边界条件

- **服务运行状态**：
  - `Stopped` →（用户开启开关，校验端口/凭证/目录）→ `Running { bound_port, allow_write }`
  - `Running` ↔（点击「写入权限」开关）→ 热更新 `allow_write`，不重启监听、不断开现有连接
  - `Running` →（修改端口）→ 重启监听，失败则回退 `Stopped` 并显示错误
  - `Running` →（增删共享目录 / 修改用户名密码）→ 热更新共享表与鉴权凭证
  - `Running` →（关闭开关 / 应用退出）→ `Stopped`
- **安全与异常边界**：
  - **强制 Basic Auth**：缺少或错误的 `Authorization: Basic ...` 一律返回 `401 Unauthorized` + `WWW-Authenticate: Basic realm="BlinkIM"`，凭证比对使用常时间比较（避免长度/前缀旁路）。
  - **路径穿越与符号链接逃逸拦截**：解码 URL 路径后拒绝 `..`、`\0`、`\` 注入；对存在路径执行 `canonicalize()` 校验是否位于对应 `SharedFolder` 的规范根路径之内；对写操作新建目标则校验其最近已存在祖先目录的 `canonicalize()`，越界一律返回 `403 Forbidden`。
  - **虚拟根 `/` 永远只读**：无论是否开启读写模式，禁止对 `/` 或挂载点顶层（如 `DELETE /Movies`、`MOVE /Movies`、`PUT /a.txt`、`MKCOL /new`）执行写操作，一律返回 `403 Forbidden`，仅允许操作挂载目录内部。
  - **双端沙箱校验**：`MOVE` / `COPY` 同时校验源路径与 `Destination` 目标路径，且均受虚拟根只读与符号链接逃逸限制。
  - **并发与大文件**：每个 TCP 连接由独立 Tokio task 处理，支持 HTTP/1.1 Keep-Alive；`GET` 与 `PUT` 均采用固定缓冲区流式拷贝，不将大文件载入内存。

---

## 5. 模块归属与文件预算（≤ 500 行/文件）

| 端侧 / Crate | 文件路径（新增或修改） | 职责说明 | 预计行数 |
|---|---|---|---:|
| `blink-webdav` | `crates/blink-webdav/Cargo.toml` | 独立 WebDAV crate 配置 | ~25 |
| `blink-webdav` | `crates/blink-webdav/src/lib.rs` | 公共配置、热更新句柄、`WebDavServer` 生命周期与密码生成 | ~220 |
| `blink-webdav` | `crates/blink-webdav/src/auth.rs` | Basic Auth 解析、Base64 解码与常时间比对 | ~110 |
| `blink-webdav` | `crates/blink-webdav/src/sandbox.rs` | 虚拟根挂载表、路径清洗、`canonicalize` 沙箱与写目标校验 | ~240 |
| `blink-webdav` | `crates/blink-webdav/src/http.rs` | HTTP/1.1 请求解析、分块/定长流式读写、Range 解析、MIME 与响应头 | ~320 |
| `blink-webdav` | `crates/blink-webdav/src/xml.rs` | `PROPFIND` 多状态 XML 生成（RFC 3986 编码/转义）与 `LOCK` 响应 | ~190 |
| `blink-webdav` | `crates/blink-webdav/src/handler.rs` | WebDAV 方法路由（只读 + 读写 + 内存锁） | ~350 |
| `blink-webdav` | `crates/blink-webdav/src/tests.rs` | 覆盖 T1–T12 的 L1/L2 真实回环 TCP 集成测试 | ~360 |
| `blink-sdk` | `crates/blink-sdk/src/pairing/mod.rs` | 暴露 `BlinkClient::preferred_lan_ip()` | +5 |
| `blink-app` | `crates/blink-app/src/desktop_prefs.rs` | `WebDavPrefs` 持久化结构与往返单测 | +50 |
| `blink-app` | `crates/blink-app/src/toolbox.rs` | 注册 `ToolId::WebDav`（`NavView::WebDav`） | +12 |
| `blink-app` | `crates/blink-app/src/state/webdav.rs` | 桌面端 WebDAV 控制器（启停、热切换、目录管理、发送到我的设备） | ~240 |
| `blink-app` | `crates/blink-app/src/views/webdav.rs` | Floating Mist Glass 2-Pane WebDAV 工具箱界面 | ~380 |
| `blink-i18n` | `crates/blink-i18n/locales/{zh-CN,en-US,ja-JP,ko-KR}/main.ftl` | 4 国语言 WebDAV 工具箱文案 | +45/文件 |

---

## 6. 验收测试矩阵（Acceptance Matrix → TDD 用例）

| 编号 | 层级（L1/L2/L3/L4） | 测试场景与前置条件 | 期望断言 |
|---|---|---|---|
| T1 | L2 集成测试 | 未携带或携带错误 Basic Auth 访问 `/` 与文件 | 返回 `401 Unauthorized` 且含 `WWW-Authenticate: Basic realm="BlinkIM"` |
| T2 | L2 集成测试 | 只读模式下发送 `OPTIONS` 与写方法（`PUT`/`DELETE`/`MKCOL`/`MOVE`/`COPY`/`PROPPATCH`） | `OPTIONS` 仅声明读方法；所有写方法均返回 `405 Method Not Allowed` 且磁盘无变化 |
| T3 | L2 集成测试 | 路径穿越（`/Movies/../secret.txt`、`%2e%2e`）及指向共享目录外的符号链接 | 统一返回 `403 Forbidden`，不泄露目标文件存在性或内容 |
| T4 | L2 集成测试 | `PROPFIND` Depth `0` 与 Depth `1` 请求虚拟根 `/` 及含中文/空格文件名子目录 | 返回 `207 Multi-Status` XML，`<D:href>` 正确百分号编码且列出所有挂载目录与子项 |
| T5 | L2 集成测试 | `GET` 全量、`HEAD`、`Range: bytes=0-9`、`Range: bytes=10-`、`Range: bytes=-5` 及越界 Range | 分别返回 `200`/`206`/`416`，`Content-Range` 与字节切片完全精确，含 `Accept-Ranges: bytes` |
| T6 | L2 集成测试 | 运行期热切换 `set_allow_write(true)` 后执行 `MKCOL`、`PUT`（定长与 `chunked`）、`MOVE`、`COPY`、`DELETE` | 全部成功生效，`OPTIONS` 动态更新 `Allow` 头；切回 `false` 后再次写请求立即返回 `405` |
| T7 | L2 集成测试 | 读写模式下尝试在虚拟根 `/` 执行 `PUT /x.txt`、`MKCOL /x` 或 `DELETE /Movies`、`MOVE /Movies` | 统一返回 `403 Forbidden`，挂载点与宿主目录不受影响 |
| T8 | L2 集成测试 | 读写模式下 `MOVE` / `COPY` 的 `Destination` 指向逃逸路径或根路径 | 返回 `403 Forbidden`，源文件完好 |
| T9 | L2 集成测试 | 读写模式下 `LOCK` / `UNLOCK` 探测 | 返回 `200 OK`（含有效 locktoken XML）与 `204 No Content`，兼容 Finder 挂载 |
| T10 | L1 单元测试 | `DesktopPrefs` 序列化/反序列化 `WebDavPrefs` 与旧配置缺省向后兼容 | 默认 `enabled=false`、`allow_write=false`、`port=18080`，完整往返无损 |
| T11 | L1 单元测试 | `ToolboxRegistry` 注册表校验 | 包含 4 个内置工具（Clipboard、QuickDrop、Totp、WebDav）且 ID/Nav 唯一 |
| T12 | L1/L2 全量门禁 | `cargo run -p xtask -- ci`（LOC 检查、UniFFI 同步、全 workspace Clippy、全量测试） | 0 legacy LOC、0 Clippy warnings、全部测试 PASS |
