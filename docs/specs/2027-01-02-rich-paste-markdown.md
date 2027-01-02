# Feature Spec: Rich-Text (HTML) Clipboard & Paste to Basic Markdown

- **日期**：2027-01-02
- **状态**：Approved
- **关联功能**：`docs/specs/2026-12-31-markdown-chat-rendering.md`

---

## 1. 目标与非目标（Goals / Non-Goals）

### Goals
- 允许用户直接从网页、文档（飞书文档/Notion/Notes）、AI 聊天预览区复制**已渲染的富文本**，在 **Desktop（macOS/Windows/Linux）、iOS、Android** 粘贴进输入框或推送剪贴板时，自动将 `text/html`（iOS 额外兼容 `public.rtf`）无损映射为 BlinkIM 支持的基础 Markdown 语法。
- 复用单一 Rust 真相源（`blink_core::html_to_markdown`），经 UniFFI 暴露 `ffi_html_to_markdown` 给 iOS / Android，保证三端转换规则与安全边界 100% 一致。
- 严防误伤：从 IDE / 代码编辑器（VS Code / Xcode / JetBrains）复制的语法高亮 HTML、以及本身已包含 Markdown 源码的文本，必须原样保留 `plain_fallback`。
- 桌面端保留纯文本兜底（按住 `Shift` 粘贴即 `Cmd+Shift+V` / `Ctrl+Shift+V` 时跳过富文本转换）；后台剪贴板轮询不执行额外子进程调用，保持零性能回退。

### Non-Goals
- 不修改网络协议帧、SQLite Schema、FTS5 索引或端到端加密格式（转换结果仍为纯文本 Markdown）。
- 不还原外链图片（`<img>` 不转为 `![](url)`，延续零外链请求隐私边界）与表格/HTML 样式颜色。
- 不支持复杂 WYSIWYG 富文本编辑。

---

## 2. 领域模型与契约

- **`blink-core`**：
  - `pub fn html_to_markdown(html: &str, plain_fallback: &str) -> String`
  - `pub fn resolve_rich_clipboard_text(html: Option<&str>, plain: &str) -> String`
- **`blink-sdk`**：
  - `PlatformAdapters::read_clipboard_html(&self) -> Option<String>`（默认返回 `None`，仅在显式 `push_clipboard` 时调用，不进入后台自动同步轮询）
- **`blink-ffi`**：
  - `#[uniffi::export] pub fn ffi_html_to_markdown(html: String, plain_fallback: String) -> String`（同步更新 Kotlin & Swift 绑定）

---

## 3. 安全边界与转换规则

- **长度与复杂度**：HTML 超过 256 KiB 直接返回 `plain_fallback`；单遍线性扫描 $O(n)$，无正则回溯，嵌套深度上限 64。
- **危险标签丢弃**：`<script>`、`<style>`、`<head>`、`<title>`、`<noscript>`、`<template>`、`<svg>` 内部内容全部跳过。
- **链接白名单**：仅保留 `https://`、`http://`、`mailto:` 且不含控制字符/空白的 `href`；`javascript:`、`file:`、`data:` 仅保留纯文本标签。
- **Windows `CF_HTML`**：自动裁取 `<!--StartFragment-->` 与 `<!--EndFragment-->` 之间的片段，避免泄漏 `Version:0.9` 头部。
- **防误伤守卫**：
  1. `plain_fallback` 已含显式 Markdown 语法（如围栏 ```` ``` ````、`**...**`、`[...](http...)`）直接返回 `plain_fallback`。
  2. 等宽字体容器且无语义结构标签（`h1-h6`/`ul`/`ol`/`li`/`blockquote`/`a`/`pre`/`p`/`table`）的 IDE 高亮片段直接返回 `plain_fallback`。
  3. 转换结果未产生任何有效 Markdown 语义信号或为空时，回退 `plain_fallback`。

---

## 4. 模块归属与文件预算（≤ 500 行/文件）

| 端侧 / Crate | 文件路径 | 职责说明 | 预计行数 |
|---|---|---|---:|
| `blink-core` | `crates/blink-core/src/html_markdown.rs` | HTML→基础 Markdown 转换器 | ~380 |
| `blink-core` | `crates/blink-core/src/html_markdown_tests.rs` | 转换器单元测试与边界/对抗测试 | ~260 |
| `blink-clipboard` | `crates/blink-clipboard/src/rich_text.rs` | 跨平台系统剪贴板 HTML 读取 | ~110 |
| `blink-sdk` | `crates/blink-sdk/src/adapters.rs`, `clipboard.rs` | `read_clipboard_html` 适配器与显式推送集成 | < 260 |
| `blink-ffi` | `crates/blink-ffi/src/markdown.rs` | 导出 `ffi_html_to_markdown` | ~220 |
| Desktop | `crates/blink-app/src/views/chat/composer.rs`, `actions/composer_and_tools.rs` | 粘贴拦截 + `Shift` 纯文本兜底 | < 450 |
| iOS | `mobile/ios/Sources/BlinkIM/BlinkIosBridge.swift`, `Views/Chat/ChatRichTextInput.swift`, `Views/ChatDetailView.swift` | 单次 `UIPasteboard` 富文本读取 + 原生 `UITextView` 富文本粘贴 | < 495 |
| Android | `mobile/android/.../BlinkAndroidAdapters.kt`, `ui/screens/ChatComposerBar.kt`, `ui/screens/ChatRichPaste.kt` | `ClipData.Item.htmlText` 剪贴板推送 + Compose `contentReceiver` 富文本粘贴 | < 260 |

---

## 5. 验收测试矩阵

| 编号 | 层级 | 测试场景 | 期望断言 |
|---|---|---|---|
| T1 | L1 (`blink-core`) | 标题/粗体/斜体/删除线/行内代码/围栏代码块(含语言)/引用/有序无序列表/链接 | 产出合法基础 Markdown，再经 `parse_markdown` 还原完整 AST |
| T2 | L1 (`blink-core`) | Windows `CF_HTML` 片段 + HTML 实体 + `<script>/<style>` + `javascript:/file:` + `<img>` | 无头信息泄漏，危险标签与协议安全降级，无外链图语法 |
| T3 | L1 (`blink-core`) | VS Code / IDE 语法高亮 HTML + 已含 Markdown 源码的纯文本 + 纯 `<div>` 无语义文本 | 原样回退 `plain_fallback` |
| T4 | L1 (`blink-core`) | 超长 300 KiB HTML 与深嵌套标签对抗输入 | 线性时间返回，不 panic、不卡顿 |
| T5 | L2 (`blink-ffi`) | `ffi_html_to_markdown` 往返与绑定一致性校验 | `xtask ci` 全量通过 |
| T6 | L2 (Desktop / iOS / Android) | 粘贴替换 helper、iOS `BlinkIMTests`、Android JVM 单测 | 三端单元测试全部通过 |
