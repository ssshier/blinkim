# BlinkIM 设计规范（Floating Mist Glass · 60-30-10）

本文档定义 BlinkIM **PC（`crates/blink-app`，`cpui 0.4.3`）、Android（`mobile/android`，Jetpack Compose + Material 3）、iOS（`mobile/ios`，SwiftUI）** 三端统一的视觉与交互规范，所有色值、字阶、圆角、描边与组件规则均以当前源码为准：

- PC：[crates/blink-app/src/theme.rs](../crates/blink-app/src/theme.rs) / [crates/blink-app/src/components/](../crates/blink-app/src/components/)
- Android：[BlinkTheme.kt](../mobile/android/app/src/main/java/dev/blinkim/android/ui/theme/BlinkTheme.kt) / [ui/components/](../mobile/android/app/src/main/java/dev/blinkim/android/ui/components/)
- iOS：[BlinkPalette.swift](../mobile/ios/Sources/BlinkIM/Theme/BlinkPalette.swift) / [Components/](../mobile/ios/Sources/BlinkIM/Components/)

---

## 1. 设计原则

1. **Floating Mist Glass（悬浮晨雾玻璃）**：浅色模式用冷调晨雾渐变底色承托高纯度白色圆角玻璃卡片，深色模式用 Night Slate 深蓝灰层级承托微亮板面；禁止在浅色模式使用纯白大底导致区块消失。
2. **60-30-10 配色纪律**：
   - **60% 中性画布**：渐变背景与主玻璃卡片（`bgTop/bgBottom`、`background`、`glassTop/glassBottom`）。
   - **30% 次级层次与控件**：中性轨道（`controlTrack`）、分组内卡（`surfaceLow`）、文字与细描边（`onSurface`、`onSurfaceVariant`、`outlineVariant`）。
   - **≤10% 强调色**：仅用于主按钮、激活态图标/胶囊、未读/在线角标、选中边框与语义状态（禁止任意硬编码紫色/高饱和色）。
3. **跨端同构、保留平台优势**：三端共享完全相同的色值、语义令牌、圆角、字阶与胶囊控件语法；PC 保留多栏工作台、`Cmd/Ctrl+K` 与拖拽投递，移动端采用底部悬浮四标签导航与无边框顶栏。

---

## 2. 色彩系统（Tokens）

### 2.1 6 套低饱和主题强调色

| 主题名（id） | 浅色 `primary` | 深色 `primary` | 浅色背景渐变 `bgTop → bgBottom`（Mobile） | 深色背景渐变 `bgTop → bgBottom` |
| --- | --- | --- | --- | --- |
| 雾蓝（`mist`） | `#4B67B4` | `#97B1F0` | `#E7EFFD → #EFF2FC`（Android `#F5F4FB`） | `#1D2332 → #181A22` |
| 黛青（`daiqing`） | `#236185` | `#8CB9D7` | `#E5F1F8 → #EDF4F9`（Android `#F3F6FA`） | `#1A242E → #171B21` |
| 暮紫（`dusk`） | `#726291` | `#B8ABD2` | `#EFEBF8 → #F4F0F7`（Android `#F8F4F7`） | `#221F2D → #1A1820` |
| 松石（`turquoise`） | `#34766F` | `#8DBEB7` | `#E5F2F0 → #EDF5F4`（Android `#F3F7F7`） | `#192524 → #171C1C` |
| 琥珀（`amber`） | `#8D6636` | `#CCAC87` | `#F4ECE3 → #F8F3EE`（Android `#FAF7F4`） | `#26211B → #1C1916` |
| 石墨（`graphite`） | `#2C2E32` | `#E5E8ED` | `#EAEDF2 → #F2F3F6`（Android `#F6F7F9`） | `#1E2024 → #18191C` |

> PC 浅色模式将 `bg_top` / `bg_bottom` 与 `#EBF1F8` 按 `0.36` / `0.44` 混色，在大面积桌面窗口下保持克制耐看。

### 2.2 中性面、文字与语义色

| 语义令牌（PC / Mobile） | 浅色模式 | 深色模式 | 用途 |
| --- | --- | --- | --- |
| `background` | PC `#EBF1F8` / Mobile `#EAEFF8` | `#1C1F28` | 底部抽屉底色、回退画布 |
| `glass_top` / `glassTop` | `#FFFFFF`（PC `96%`） | `#262B36` | 玻璃卡片/顶栏/底栏渐变顶部 |
| `glass_bottom` / `glassBottom` | PC `#F8FBFF`（`92%`）/ Mobile `#FCFDFF` | `#1F232D` | 玻璃卡片渐变底部 |
| `surface_low` / `surfaceLow` | PC `#F2F6FB` / Mobile `#F3F6FB` | `#292E3B` | 内嵌分组底色、次级输入容器 |
| `surface_container` / `surfaceContainer` | PC `#E9EFF7` / Mobile `#EAF0F7` | `#2E3442` | 代码预览块、辅助信息底条 |
| `surface_high` / `surfaceHigh` | `#FFFFFF` | `#343B4B` | 抬升卡片、弹窗/抽屉内白卡 |
| `on_surface` / `onSurface` | `#1E232E` | `#E6E9F0` | 主文字与主图标 |
| `on_surface_variant` / `onSurfaceVariant` | `#4F5562` | `#B6BBC5` | 副标题、时间戳、占位提示 |
| `outline_variant` / `outlineVariant` | `#1E232E` @ `7%`（PC `8%`） | `#FFFFFF` @ `7%` | 细分割线、常规卡片/按钮描边 |
| `glass_border` / `glassBorder` | `#1E232E` @ `6%`（PC `6.5%`） | `#383F4F` | 主玻璃面板外描边 |
| `glass_shadow` / `glassShadow` | `#0B152D` @ `5.5%–9.5%` | `#03060D` @ `28%–32%` | 悬浮卡片、底栏与弹窗阴影 |
| `success` | `#1F7A4C` | `#6BCB95` | 在线状态、已验证/Self 簇、E2EE 徽章 |
| `warning` | `#995300` | `#FFBF69` | 未验证设备、等待配对 |
| `error` / `on_error` | `#A54743` / `#FFFFFF` | `#E69089` / `#3E1211` | 删除、撤回、退群、错误提示 |

### 2.3 核心派生令牌（三端同名语义）

| 令牌 | 浅色规则 | 深色规则 | 用途 |
| --- | --- | --- | --- |
| `tintSoft` / `tint_soft` | `primary` @ `10%` | `primary` @ `18%` | 导航选中胶囊、选中行/卡片、图标圆底 |
| `tintBorder` / `tint_border` | `primary` @ `34%` | `primary` @ `44%` | 选中卡片描边、输入框聚焦描边 |
| `controlTrack` / `control_track` | `#1E232E` @ `5.5%` | `surfaceContainer` @ `72%` | 分段控件轨道、筛选胶囊未选态、浅底按钮、输入框默认填充、圆形图标底 |
| `badgeBg(color)` / `badge_bg` | `color` @ `11%` | `color` @ `18%` | 无边框状态胶囊底色（搭配同色文字） |
| `outline` | `#1E232E` @ `10%`（PC `16%`） | `#FFFFFF` @ `12%`（PC `16%`） | 抽屉拖手、未选中圆形勾选框描边 |

**约束**：禁止在业务视图中新增硬编码 `purple`、`accent_blue` 或纯黑描边；所有图标圆底、选中态、状态徽章优先使用上述派生令牌。

---

## 3. 字体与排版规范（Typography）

三端统一收敛至 **8 档语义字阶**（PC：`typo`、Android：`BlinkTypography`、iOS：`BlinkType`）：

| 层级 | 字号 | 行高（推荐） | 字重 | 典型用途 |
| --- | --- | --- | --- | --- |
| `pageTitle` | `20` | `24–26` | `Bold` | 移动端主页面大标题（消息/设备/工具箱/设置） |
| `title` | `18` | `22–24` | `Bold` / `SemiBold` | PC 视图主标题、移动端二级页标题 |
| `sheetTitle` | `17` | `22` | `Bold` | 弹窗与底部抽屉标题 |
| `heading` | `15` | `20` | `SemiBold` | 卡片主标题、设置分组标题 |
| `body` | `14` | `21`（iOS `.lineSpacing(3)`） | `Regular`（未读/选中会话标题 `SemiBold`，普通会话标题 `Medium`） | 聊天气泡正文、输入框、会话标题 |
| `ui` | `13` | `19` | `Medium` | 胶囊按钮、分段控件选项、表单行标签 |
| `meta` | `12` | `17–17.5` | `Regular` / `Medium` | 副标题、消息预览、多行说明 |
| `caption` | `11` | `15` | `Medium` | 顶部徽章、时间戳、次级统计 |
| `badge` | `10.5` | `14` | `Bold` / `Medium` | 未读/在线角标、语言短码、导航标签 |

**排版纪律**：
1. **克制使用 `SemiBold`**：中文（苹方 / 思源）在 `SemiBold` 下易显厚重；按钮、筛选胶囊、未激活会话标题统一使用 `Medium`，仅在主标题、选中/未读行与核心数字使用 `SemiBold` / `Bold`。
2. **显式行高**：多行聊天气泡、说明文案与代码预览必须显式设置 `1.45×–1.5×` 行高（PC `line_height(21.0)`、Android `lineHeight = 21.sp`、iOS `.lineSpacing(3)`）。
3. **等宽字体（`Monospace`）边界**：仅用于 **设备指纹、IP:Port、配对 URI、TOTP 验证码、Base32 密钥、代码/剪贴板预览**；时间戳、未读数、在线人数、搜索计数一律使用正文无衬线字体 + 等宽数字（PC `.tabular_nums(true)`、Android `fontFeatureSettings = "tnum"`）。
4. **最小字号底线**：可读文本不低于 `10.5`（仅自绘微型图标装饰文字除外）。
5. **占位符对比度**：浅底 `controlTrack` 输入框中的占位符必须保持 `onSurfaceVariant` @ `65%`，确保清晰可辨。

---

## 4. 圆角、描边与阴影

### 4.1 统一圆角档位

| 场景 | 圆角 |
| --- | --- |
| 底部抽屉顶部 / 大模态弹窗 | `22–24`（`ModalBottomSheet` / `BlinkSheetScaffold` 顶部 `24`，`GlassDialog` `22`） |
| 主玻璃面板 / 主内容卡片 | `18` |
| 抽屉内分组卡 / 次级卡片 | `14–16` |
| 列表选中行 / 输入框 / 缩略图 / 分段轨道 | `12`（搜索栏可用 `14`） |
| 分段滑块内项 | `9`（轨道圆角减 `3`） |
| 胶囊按钮 / 筛选胶囊 / 开关 / 角标 / 圆形图标钮 | `rounded_full` / `CircleShape` / `Capsule` |

### 4.2 描边与阴影
- **常规描边**：统一 **`0.5`**（Android `0.5.dp`、iOS `0.5pt`、PC `0.5`–`0.75`），颜色使用 `outlineVariant` / `subtleBorder`；深色扫码叠层等纯摄影背景例外。
- **选中/聚焦描边**：`1.0` + `tintBorder`。
- **禁用生硬边框**：禁止对普通按钮使用高对比黑色/深色描边。
- **阴影层次**：浅色模式卡片轻量扩散阴影（`glassShadow`），悬浮导航栏与弹窗适度加重，避免脏灰大投影；深色模式主要依赖亮度阶梯与 `glassBorder`。

---

## 5. 核心组件规范

| 组件 | PC（`theme.rs` / `components/`） | Android（`ui/components/`） | iOS（`Theme/` / `Components/`） | 关键规则 |
| --- | --- | --- | --- | --- |
| 主/次/危险按钮 | `primary_pill_button` / `tonal_pill_button` / `destructive_pill_button` | `Button` / `OutlinedButton`（`CircleShape`，`42.dp`） | `BlinkPrimaryButtonStyle` / `BlinkTonalButtonStyle` / `BlinkDestructiveButtonStyle`（支持 `fullWidth`） | 统一全圆角胶囊；次要按钮用 `controlTrack` + `0.5` `outlineVariant`；禁止 `.outline()` 矩形描边；iOS 全宽胶囊必须在背景之前施加 `.frame(maxWidth: .infinity)` |
| 弹窗 / 抽屉 | `ui.dialog(...)` + `surface_high` 内卡 | `GlassDialog`（`GlassDialog.kt`，`22.dp`） / `ModalBottomSheet`（`24.dp`） | `BlinkSheetScaffold`（`BlinkSheetScaffold.swift`，`24pt`） | 晨雾底色（`background` / `backdropGradient`）+ 抬升 `surfaceHigh` 内卡片；顶部 `36×4` `outline` 胶囊拖手（抽屉）；右上角 `30` `controlTrack` 无边框圆形关闭钮；底部对称 **50/50 等宽胶囊按钮对**（左 tonal 右 primary/destructive） |
| 分段控件 | `control_track` + `segmented_option` | `BlinkSegmentedControl`（`GlassInputs.kt`） | `BlinkSegmentedControl`（`BlinkControls.swift`） | `controlTrack` 轨道 + `3` 内边距；选中项为纯白（深色 `surfaceHigh`）抬升滑块 + `primary` 文字 + `0.5` `outlineVariant` |
| 开关 | `toggle_switch`（`42×24`） | Material 3 `Switch`（`primary`） | SwiftUI `Toggle`（`.tint(pal.primary)`） | 统一胶囊轨道 + 白色圆形滑块，禁止用 `On/Off` 按钮代替 |
| 输入框 / 搜索栏 | `ui.text_input` | `GlassTextField` / `GlassSearchBar`（`GlassInputs.kt`） | `BlinkTextField` / `BlinkSearchField`（`BlinkControls.swift`） | 默认 `controlTrack` 填充 + `0.5` `outlineVariant`；聚焦切 `1.0` `tintBorder`；占位符 `onSurfaceVariant @ 65%` |
| 圆形勾选 | `check_circle`（`20`） | `SelectionCheckIndicator` | `BlinkCheckCircle` | 统一圆形，选中 `primary` 实心白勾，未选 `1.5` `outline` 空心圆 |
| 状态徽章 | `status_badge` + `badge_bg` | `StatusBadgePill`（`StatusBadge.kt`）+ `badgeBg` | `BlinkStatusPill`（`BlinkStatusBadge.swift`）+ `badgeBg` | 无边框圆胶囊，`badgeBg(color)` 底 + 同色文字 |
| 顶栏 Header | 无边框标题 + 胶囊徽章 | `GlassHeader`（`GlassHeader.kt`）/ `ToolboxDetailHeader` / `ChatDetailScreen` | 无边框标题 + `.toolbarBackground(.hidden, for: .navigationBar)` | **严禁不透明白底顶栏或底部分割线**；返回/操作按钮统一为 `34–36` 无边框 `controlTrack` 或 `tintSoft` 圆形按钮 |
| 导航栏 | 左侧悬浮竖栏（`lib.rs`） | `FloatingGlassNavBar` | `RootTabView.floatingTabBar` | 选中态统一为 `tintSoft` 胶囊 + `primary` 图标；「消息」「设备」显示 `primary` 数字胶囊角标；子页面/会话详情自动隐藏移动端悬浮底栏 |
| 聊天气泡与输入栏 | `views/chat/` 悬浮胶囊输入栏 | `ui/screens/chat/` 悬浮胶囊输入栏 | `Views/Chat/` 悬浮胶囊输入栏 | 对方气泡 `glassGradient` + `0.5` 描边，己方气泡 `userBubbleGradient`；底部统一悬浮胶囊输入区，无硬分割线 |

---

## 6. 交互与隐私约束

- **弹窗文案与按钮对称性**：短操作标签保持单行不换行（如扫码页英文 `"From gallery"` 与 `"Manual entry"`），禁止左右按钮高度不齐。
- **隐私防截屏**：Android 进入 2FA 验证器时启用 `FLAG_SECURE`；复制验证码时屏蔽剪贴板广播。
- **多语言与自适应**：文案统一来自 `blink-i18n`（PC）/ `BlinkI18n.kt`（Android）/ `BlinkStrings.swift`（iOS），中/英/日/韩 4 语下胶囊与分段按钮不得溢出行或重叠。
- **验收基准**：每次视觉改造需在 **浅色 + 深色** 下通过实机/模拟器截图核对，覆盖主页面、子页面、空态、弹窗/抽屉与占位符可读性。

---

## 7. 相关文档与演进建议

- 系统架构与协议：[docs/ARCHITECTURE.md](./ARCHITECTURE.md)
- 工程化与研发规范：[docs/ENGINEERING_SPEC.md](./ENGINEERING_SPEC.md)
- Agent 与贡献者指南：[AGENTS.md](../AGENTS.md)
- 项目概览与构建：[README.md](../README.md)（[中文版](../README.zh-CN.md)）
- 已完成迭代项：
  - **应用级加密备份与恢复（三端统一）**：桌面端（`dialogs/app_backup.rs`）、Android（`AppBackupDialog.kt`）与 iOS（`AppBackupSheet.swift`）在「设置 → 数据与备份」中统一落地 `BLINKBK2` 加密备份弹窗/抽屉，遵循 Mist Glass 卡片层次、掩码口令输入、摘要预览卡片与破坏性「整机替换身份」二次确认；2FA 验证器页内的导入/导出统一收口为 `otpauth://` 与 Google Authenticator URI 迁移。
  - **Android**：存量业务视图中的 `primaryContainer` / `onPrimaryContainer` / `surfaceContainer` 已收敛至 `tintSoft` / `primary` / `controlTrack`（保留 `userBubbleBg`/`userBubbleBot` 渐变与 `BlinkTheme.kt` M3 基础映射）；三端统一剪贴板卡片与 5 态文件卡片（含持久化断点续传状态、连续无圆点进度条、`完整文本` 徽章及解密失败诊断胶囊）；新增系统分享直达快传弹窗（`QuickDropShareDialog.kt`）与聊天回到底部浮动胶囊（`ChatJumpToBottomPill.kt`），并对齐 Lucide `Zap` / `Share2` 工具箱图标。
  - **iOS**：`ChatDetailView` 已补齐自定义无边框悬浮顶栏（解决 iOS 27.3 Liquid Glass 顶栏吞没安全按钮问题）、会话内搜索栏与安全/共享文件详情抽屉、原生 QuickLook 文件预览、消息转发抽屉、解密失败诊断胶囊与**聊天回到底部浮动胶囊（含新消息未读计数与 4 语适配）**；`ClipboardView` 已补齐转发到会话与 `完整文本` 徽章；`TotpView` 已补齐 URI 迁移抽屉；已在 `RootTabView` 与正文接入 **Dynamic Type**（`.dynamicTypeSize(.xSmall ... .accessibility1)` 上限 + `@ScaledMetric` 正文字阶）。
  - **PC**：升级至 `cpui 0.4.3` / `cpui-render 0.4.3` / `cpui-icons 0.4.3`（包含 Windows D3D11 内存偏高、Win11 悬停文字抖动及 sRGB 字形混合修复）；设置页「外观」接入 `Theme::with_text_scale(...)`（`紧凑 0.92× / 标准 1.0× / 舒适 1.12×`，持久化至 `desktop_prefs.json`），「身份」页接入 `Ui::description_list()`，`dsh_theme_scaled` 接入 `switch_thumb_off`；新增 WebDAV 共享视图（右侧卡片与左侧对齐）、Lucide `Zap` / `Share2` 工具箱图标、聊天回到底部浮动胶囊及 Windows/Linux 系统托盘常驻。
- 后续可选迭代项：
  - iOS：继续将 `BlinkType` 其余辅助字阶渐进迁至 `@ScaledMetric` 并回归中/英/日/韩 4 语布局；持续完善 `v0.3.0` 跨端发布流水线。
