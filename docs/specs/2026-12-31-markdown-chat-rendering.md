# Feature Spec: 聊天文本基础 Markdown 多端统一渲染

- **日期**：2026-12-31
- **状态**：Implemented
- **关联 Milestone / Issue**：跨端基础 Markdown 支持（方案 A）

---

## 1. 目标与非目标（Goals / Non-Goals）

### Goals
- 在 `blink-core` 实现一套纯 Rust、零外部重依赖、线性时间复杂度 $O(n)$ 的基础 Markdown 解析器，作为桌面端（`cpui 0.4.3`）、Android（Jetpack Compose）、iOS（SwiftUI）三端的**单一真相源（Single Source of Truth）**。
- 通过 `blink-ffi`（UniFFI 0.28）导出强类型 `FfiMdBlock` / `FfiMdSpan` 及 `ffi_parse_markdown(text)` 纯函数，同步更新 Kotlin 与 Swift 绑定，确保三端解析边界、转义与安全规则 100% 一致。
- 支持 IM 聊天高频基础语法：
  - **行内**：`**粗体**`、`*斜体*` / `_斜体_`、`***粗斜体***`、`~~删除线~~`、`` `行内代码` ``（含多反引号）、`[标签](URL)` 与裸 URL 自动识别、反斜杠转义（`\*`、`` \` `` 等）。
  - **块级**：围栏代码块（`` ``` `` / `~~~`，含可选语言标签与一键复制）、引用块（`> `）、无序列表（`- ` / `* ` / `+ `）、有序列表（`1. `）、轻量标题（`# ` / `## ` / `### `，字号适度收敛以契合聊天气泡）。
- 严格遵守向后兼容：网络传输、SQLite 存储、FTS5 全文搜索、系统通知、回复摘要、转发与“复制原文”全部继续使用原始 `plain_text`。

### Non-Goals
- **不引入**新消息类型（`MsgType`）或修改现有网络协议/数据库 Schema。
- **不渲染**外链图片 `![alt](url)`（防止局域网离线环境加载失败与隐私外泄，安全降级为纯文本）。
- **不支持**复杂 GFM 表格、HTML 内嵌标签、LaTeX 数学公式、多层嵌套列表或任务复选框。
- **不改变**文件卡片、撤回消息与解密失败提示的现有渲染逻辑；文本剪贴板消息卡片在预览区域同步支持 Markdown 渲染（收起态截断预览、展开态全量渲染，底部复制按钮始终复制原始剪贴板文本）。

---

## 2. 领域模型与协议契约

### 2.1 `blink-core` 领域类型（`crates/blink-core/src/markdown.rs`）

```rust
pub const MAX_MARKDOWN_PARSE_BYTES: usize = 64 * 1024;
pub const MAX_MARKDOWN_BLOCKS: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MdSpan {
    Text(String),
    Styled {
        text: String,
        bold: bool,
        italic: bool,
        strike: bool,
    },
    Code(String),
    Link {
        label: String,
        url: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MdBlock {
    Paragraph(Vec<MdSpan>),
    Heading {
        level: u8, // 1..=3
        spans: Vec<MdSpan>,
    },
    Quote(Vec<MdSpan>),
    ListItem {
        ordered: bool,
        index: u32,
        spans: Vec<MdSpan>,
    },
    CodeBlock {
        lang: Option<String>,
        code: String,
    },
}

pub fn parse_markdown(input: &str) -> Vec<MdBlock>;
pub fn is_plain_markdown(blocks: &[MdBlock]) -> bool;
```

### 2.2 协议与存储变更
- 无 `ControlFrame`、`BlinkEvent` 或 SQLite Schema 变更，与旧版本客户端 100% 互通。

### 2.3 `blink-ffi` 契约变更
- 新增 `#[derive(uniffi::Enum)] pub enum FfiMdSpan` 与 `pub enum FfiMdBlock`。
- 新增顶层导出函数 `#[uniffi::export] pub fn ffi_parse_markdown(text: String) -> Vec<FfiMdBlock>`。
- 运行 `cargo run -p xtask -- gen-bindings` 同步生成：
  - `mobile/android/generated/uniffi/blink_ffi/blink_ffi.kt`
  - `mobile/ios/generated/blink_ffi.swift`

---

## 3. 存储与生命周期

- 纯无状态计算（Pure Function），不写盘、不改数据库、不申请后台任务。
- 移动端在 Compose `remember(msg.plainText)` / SwiftUI 视图轻量计算或缓存，避免滚屏时重复 FFI 往返；不含触发字符的纯文本走快速路径直接返回单段 `Paragraph([Text(...)])`。

---

## 4. 解析规则与安全边界

1. **IM 换行规则**：统一将 `\r\n` / `\r` 规范化为 `\n`；段落内单换行 `\n` 保留为显式换行（不合并为空格），空行分隔不同段落。
2. **CJK 与标点兼容**：
   - `**粗体**`、`*斜体*`、`~~删除线~~` 在中文/日文/韩文及全角标点紧邻场景下均可正确生效（如 `你好**世界**！`）。
   - 开分隔符后紧跟空白或闭分隔符前紧跟空白不触发格式，防止 `2 * 3 * 4` 误判为斜体。
   - 下划线 `_italic_` 仅在两侧不紧贴字母/数字时触发，避免 `foo_bar_baz` 误判为斜体。
3. **代码优先**：行内代码（`` `...` ``、```` ``...`` ````）与围栏代码块（`` ``` ``、`~~~`）内部不解析任何 Markdown 语法与 `@mention`；未闭合的围栏代码块在 EOF 自动闭合，不丢内容。
4. **未闭合标记与防 DoS**：所有未闭合的 `*`、`**`、`~~`、`` ` ``、`[` 均按字面文本输出；单次线性扫描，无回溯爆炸，超过 `MAX_MARKDOWN_PARSE_BYTES` 或 `MAX_MARKDOWN_BLOCKS` 安全回退为纯文本段落。
5. **链接安全白名单**：
   - 仅允许 `http://`、`https://`、`mailto:`（大小写不敏感）；`javascript:`、`file:`、`data:`、`vbscript:` 等全部拒绝并降级为普通文本。
   - 裸 URL 自动识别剥离末尾常见标点（`.`、`,`、`;`、`!`、`?`、`）`、`。` 等），同时保留 URL 内成对括号（如 Wikipedia 链接）。
6. **外链图片禁用**：`![alt](url)` 不渲染图片，安全降级为纯文本。
7. **标题与列表边界**：
   - `#hashtag`、`#123`、`-item`、`2026.12`（缺少空格）均视为普通段落，不误判为标题或列表。
   - 标题等级限制在 `1..=3`（`#### ` 以上按 `3` 处理或保持紧凑字号），避免聊天气泡排版失衡。
8. **UTF-8 / Emoji 安全**：所有切片严格基于字符边界，多字节 CJK、Emoji ZWJ 序列永不 panic。

---

## 5. 模块归属与文件预算（≤ 500 行/文件）

| 端侧 / Crate | 文件路径（新增或修改） | 职责说明 | 预计行数 |
|---|---|---|---:|
| `blink-core` | `crates/blink-core/src/markdown.rs`（新增） | 块级 + 行内 Markdown 解析器与 AST 类型 | ~380 |
| `blink-core` | `crates/blink-core/src/markdown_tests.rs`（新增） | 完整边界/安全/CJK/性能单元测试集 | ~360 |
| `blink-core` | `crates/blink-core/src/lib.rs`（修改） | 导出 `markdown` 模块 | ~40 |
| `blink-ffi` | `crates/blink-ffi/src/markdown.rs`（新增） | `FfiMdBlock`/`FfiMdSpan` 映射与 `ffi_parse_markdown` + 单测 | ~130 |
| `blink-ffi` | `crates/blink-ffi/src/lib.rs`（修改） | 导出 `FfiMdBlock`/`FfiMdSpan`/`ffi_parse_markdown` | ~40 |
| Desktop | `crates/blink-app/src/views/chat/markdown.rs`（新增） | `cpui 0.4.3` 原生 Markdown 块/行内渲染器（含代码块复制与链接打开） | ~280 |
| Desktop | `crates/blink-app/src/views/chat/bubble_text.rs`（修改） | 接入 Markdown 渲染与短纯文本内联时间保持 | ~330 |
| Android | `mobile/android/app/src/main/java/dev/blinkim/android/ui/screens/ChatMarkdownText.kt`（新增） | Compose `AnnotatedString` + 块级组件渲染器 | ~240 |
| Android | `mobile/android/app/src/main/java/dev/blinkim/android/ui/screens/ChatMessageBubble.kt`（修改） | 接入 `ChatMarkdownText` | ~470 |
| iOS | `mobile/ios/Sources/BlinkIM/Views/Chat/ChatMarkdownView.swift`（新增） | SwiftUI `AttributedString` + 块级组件渲染器 | ~210 |
| iOS | `mobile/ios/Sources/BlinkIM/Views/Chat/ChatMessageBubbleView.swift`（修改） | 接入 `ChatMarkdownView` | ~140 |

---

## 6. 验收测试矩阵（Acceptance Matrix → TDD 用例）

| 编号 | 层级 | 测试场景与前置条件 | 期望断言 |
|---|---|---|---|
| T1 | L1 (`blink-core`) | 纯文本、空串、空白、`\r\n` 规范化、单换行保留、空行分段 | 准确切分段落，单换行保留，`is_plain_markdown` 判定正确 |
| T2 | L1 (`blink-core`) | 行内 `**粗体**`、`*斜体*`、`_斜体_`、`***粗斜体***`、`~~删除线~~`、组合嵌套与 CJK 紧邻 | 正确生成 `MdSpan::Styled`，`foo_bar_baz` 与 `2 * 3 * 4` 不误判 |
| T3 | L1 (`blink-core`) | 行内代码（单/双反引号）、代码内含 Markdown 标记、反斜杠转义 | 代码内字面保留，转义字符不触发格式 |
| T4 | L1 (`blink-core`) | 链接 `[label](url)`、裸 URL（含括号/末尾标点）、恶意协议拦截、外链图片 `![a](url)` | 仅放行 `http/https/mailto`，恶意协议与图片降级纯文本 |
| T5 | L1 (`blink-core`) | 块级：围栏代码块（`` ``` `` / `~~~` / 未闭合）、引用合并、有序/无序列表、标题 `#..###`、非列表/非标题边界（`#tag`、`-word`、`2026.1`） | 严格产出对应 `MdBlock` 且无误判 |
| T6 | L1 (`blink-core`) | 恶意/极端边界：10000 个连续 `*`/`[`/`\``、超过 64KiB 输入、多字节 CJK + Emoji ZWJ | 不 panic、线性时间完成、超限安全降级 |
| T7 | L2 (`blink-ffi`) | `ffi_parse_markdown` 往返映射覆盖全部 `FfiMdBlock` 与 `FfiMdSpan` 变体 | 枚举/字段一一对应且 `xtask check-bindings` 通过 |
| T8 | L2 (Desktop / Android / iOS) | 三端渲染器单元测试 / 编译与类型检查 | `cargo xtask ci`、Android `:app:testDebugUnitTest :app:assembleDebug`、iOS `swiftc -typecheck` 全部通过 |
