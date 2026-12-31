# BlinkIM 设计规范（Floating Mist Glass · 60-30-10）

本文档定义 BlinkIM **PC（`crates/blink-app`，`cpui 0.4.3`）、Android（`mobile/android`，Jetpack Compose + Material 3）、iOS（`mobile/ios`，SwiftUI）** 三端统一的视觉与交互规范。所有色值、字阶、图标尺寸、圆角、描边与组件规则均以当前源码为准：

- **PC**：[crates/blink-app/src/theme.rs](../crates/blink-app/src/theme.rs) / [crates/blink-app/src/components/](../crates/blink-app/src/components/)
- **Android**：[BlinkTheme.kt](../mobile/android/app/src/main/java/dev/blinkim/android/ui/theme/BlinkTheme.kt) / [ui/components/](../mobile/android/app/src/main/java/dev/blinkim/android/ui/components/)
- **iOS**：[BlinkTheme.swift](../mobile/ios/Sources/BlinkIM/Theme/BlinkTheme.swift) / [Components/](../mobile/ios/Sources/BlinkIM/Components/)

## 1. 设计原则

1. **Floating Mist Glass（悬浮晨雾玻璃）**：浅色模式用冷调晨雾渐变底色承托高纯度白色圆角玻璃卡片，深色模式用 Night Slate 深蓝灰层级承托微亮板面；禁止在浅色模式使用纯白大底导致区块消失。
2. **60-30-10 配色纪律**：
   - **60% 中性画布**：渐变背景与主玻璃卡片（`bgTop/bgBottom`、`background`、`glassTop/glassBottom`）。
   - **30% 次级层次与控件**：中性轨道（`controlTrack`）、分组内卡（`surfaceLow`）、文字与细描边（`onSurface`、`onSurfaceVariant`、`outlineVariant`）。
   - **≤10% 强调色**：仅用于主按钮、激活态图标/胶囊、未读/在线角标、选中边框与语义状态（禁止硬编码紫色或高饱和色）。
3. **跨端同构、尊重平台人机规范**：三端共享同一套色值、语义令牌、圆角与胶囊语法；字阶与图标尺寸分别按 **桌面精密视距（PC）、Material 3（Android）、Apple HIG（iOS）** 做平台微调，兼顾清晰度与触控容错。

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

## 3. 字体与排版规范（Typography）

### 3.1 三端语义字阶对照

PC（`typo`）与 Android（`BlinkTypography`，随系统 `sp` 缩放）采用基准阶梯；iOS（`BlinkType`）按 Apple HIG 移动端可读性整体上调 `+1.5pt ~ +2pt`，避免在视网膜屏上显得偏小：

| 语义层级 | PC (`px`) | Android (`sp`) | iOS (`pt`, `BlinkType`) | 字重 | 典型用途 |
| --- | --- | --- | --- | --- | --- |
| `pageTitle` / `title` | `18` | `20`（主标题）/ `18`（二级页） | `22`（`title`） | `Bold` | 主页面大标题、二级页标题 |
| `sheetTitle` | `17` | `17` | `19`（`sheetTitle`） | `Bold` | 弹窗与底部抽屉标题 |
| `heading` | `15` | `15`–`16` | `17`（`heading`） | `SemiBold` | 卡片主标题、设置分组标题 |
| `body` | `14`（行高 `21`） | `14`–`15`（行高 `21`） | `16`（`body`，`.lineSpacing(3)`） | `Regular` / `Medium` | 聊天气泡正文、输入框、会话标题 |
| `ui` | `13` | `13`–`14` | `15`（`ui`） | `Medium` | 胶囊按钮、列表主标签、开关项标题 |
| `meta` | `12` | `12`–`12.5` | `13.5`（`meta`） | `Regular` / `Medium` | 副标题、消息预览、分段控件文字、多行说明 |
| `caption` | `11` | `11` | `12.5`（`caption`） | `Medium` | 顶部徽章、时间戳、次级统计 |
| `badge` | `10.5` | `10.5`–`11`（底栏 `11sp`） | `11.5`（`badge`） | `Bold` / `Medium` | 未读/在线角标、语言短码、底部导航标签 |

### 3.2 平台字号缩放与排版纪律

1. **三端缩放机制**：
   - **PC**：在设置页「外观 → Text Size」通过 `cpui::TextScale::Fixed(...)` 提供 `紧凑 0.92× / 标准 1.0× / 舒适 1.12×` 三档（同时作用于启动 `window_options.text_scale(...)` 与运行期 `ui.set_text_scale(...)`，持久化至 `desktop_prefs.json`）。
   - **Android**：正文与控件统一使用 `sp` 响应系统字体缩放；导航标签与徽章配合 `softWrap = false`、`maxLines = 1` 防止溢出行。
   - **iOS**：`RootTabView` 声明 `.dynamicTypeSize(.xSmall ... .accessibility1)` 上限，聊天气泡正文通过 `@ScaledMetric(relativeTo: .body)` 绑定 `BlinkType.body`。
2. **克制使用 `SemiBold`**：中文（苹方 / 思源）在 `SemiBold` 下易显厚重；按钮、筛选胶囊、未激活会话标题统一使用 `Medium`，仅在主标题、选中/未读行与核心数字使用 `SemiBold` / `Bold`。
3. **显式行高**：多行聊天气泡、说明文案与代码预览必须显式设置 `1.45×–1.5×` 行高。
4. **等宽字体（`Monospace`）边界**：仅用于 **设备指纹、IP:Port、配对 URI、TOTP 验证码、Base32 密钥、代码/剪贴板预览**；时间戳、未读数、在线人数、搜索计数一律使用无衬线字体 + 等宽数字（PC `.tabular_nums(true)`、Android `fontFeatureSettings = "tnum"`、iOS `.monospacedDigit()`）。
5. **占位符对比度**：浅底 `controlTrack` 输入框中的占位符保持 `onSurfaceVariant` @ `65%`。

## 4. 图标与触控尺寸规范（Iconography & Touch Targets）

移动端（iOS / Android）图标不再沿用桌面端紧凑尺寸，分别对齐 **Apple HIG** 与 **Material 3** 推荐比例，并在窄屏（360dp / 375pt）下严格控制横向预算。

### 4.1 iOS 图标梯度（`BlinkIcon`，SF Symbols）

定义于 `mobile/ios/Sources/BlinkIM/Theme/BlinkTheme.swift`：

| 令牌 / 场景 | 图标尺寸 (`pt`) | 容器 / 热区 (`pt`) | 适用位置 |
| --- | --- | --- | --- |
| `BlinkIcon.tabBar` | `21` | `28×24`（角标 `18`） | `RootTabView.floatingTabBar` 底部四标签 |
| `BlinkIcon.card` | `21` | `44–46` 圆/圆角底 | 会话行、设备卡、工具箱卡、设置本机卡主图标 |
| `BlinkIcon.navBar` | `17`（返回 `18`） | `38–40` 圆形按钮 | `BlinkCircleIconButton`（默认 `40`，内图标 `0.44×`）、聊天详情顶栏（`38`） |
| `BlinkIcon.field` | `16` | 输入框内 / `38` 删除钮 | `BlinkSearchField`、`BlinkTextField`、回复条关闭、设备卡删除按钮 |
| `BlinkIcon.inline` | `14`（关闭 `15`） | 抽屉关闭 `34×34` | 验证盾牌、回到底部箭头、`BlinkSheetScaffold` 关闭 `xmark` |
| `BlinkIcon.micro` | `12`（色板勾 `10.5`） | 胶囊 / `22–24` 勾选圈 | `BlinkStatusPill`、`BlinkCheckCircle`、`BlinkFloatingToast`、消息回执状态 |
| 聊天输入栏操作 | 加号 `28` / 相册 `22` / 发送 `30` | 行高 `34` | `ChatDetailView.composerCapsule` |

### 4.2 Android 图标与圆形按钮梯度（Material 3 + Lucide `BlinkIcons`）

| 场景 | 图标尺寸 (`dp`) | 容器 / 外径 (`dp`) | 适用位置 |
| --- | --- | --- | --- |
| 底部悬浮导航栏 | `24` | 栏内高 `56`（标签 `11sp`，角标 `17`） | `FloatingGlassNavBar` |
| 标准圆形图标按钮 | `20` | `40`（`GlassCircleIconButton` 默认值） | `GlassHeader`、`ToolboxDetailHeader` 返回、`ChatTopBar` 返回/搜索/更多、剪贴板顶栏推送 |
| 紧凑 / 高密度圆形按钮 | `18–19` | `36` | TOTP 顶栏 4 按钮组、卡片操作（复制/转发/更多/删除）、`GlassDialog` 与配对卡片关闭钮 |
| 内联搜索条按钮 | `18` | `32`（搜索条总高 `44`） | `ChatTopBar` 页内搜索条上下切换与关闭 |
| 聊天输入栏操作 | 附件/剪贴板 `22` / 发送 `21` | `40`（回复关闭 `32 / 18`） | `ChatComposerBar` |
| 卡片与列表图标徽章 | `19–22` | `38–46` | `DeviceIconBadge`（`38 / 19`）、`ChatTopBar` 头像（`38 / 20`）、`ToolboxFeatureCard`（`44 / 22`）、`DeviceGlassCard`（`44 / 22`） |
| 输入框 / 按钮 / 分段图标 | `16–20` | 输入框高 `44` | `GlassSearchBar`（`20` / 清除 `30 / 16`）、`GlassTextField`（`18`）、主/次按钮（`16–18`）、`BlinkSegmentedControl`（`16`） |
| 勾选框与状态胶囊 | `13–14` | `24` 勾选圈 / 胶囊 | `SelectionCheckIndicator`（`24 / 14`）、`StatusBadgePill`（`13`） |

### 4.3 窄屏防挤压与防跳行纪律（360dp / 375pt 基准）

1. **多按钮顶栏上限**：同一顶栏右侧存在 **≥3 个连续圆形按钮** 时（如 Android `TotpScreen` 的 4 按钮组），外径收敛至 `36dp`（间距 `6dp`），确保标题区在 360dp 屏宽下至少保留 `≥120dp` 可读宽度。
2. **标题与胶囊防跳行**：顶栏标题必须使用 `weight(1f)` + `maxLines = 1` + `Ellipsis`（iOS `lineLimit(1)`）；底部导航栏与分段控件标签强制单行不换行（`softWrap = false`）。
3. **卡片操作区弹性折行**：设备卡片等含多个可本地化文本按钮的行，统一使用 `FlowRow`（左侧 `weight(1f)`）搭配右侧固定尺寸圆形删除按钮，避免中/英/日/韩长文案挤压按钮或造成高度错位。
4. **底栏垂直留白**：放大底栏图标或标签时必须同步放宽底栏容器高度（Android `56dp`），保证角标与文字均不裁切。

## 5. 圆角、描边与阴影（Shape, Stroke & Elevation）

### 5.1 统一圆角档位

| 场景 | 圆角 |
| --- | --- |
| 底部抽屉顶部 / 大模态弹窗 | `22–24`（`ModalBottomSheet` / `BlinkSheetScaffold` 顶部 `24`，`GlassDialog` `22`） |
| 主玻璃面板 / 主内容卡片 | `18` |
| 抽屉内分组卡 / 次级卡片 | `14–16` |
| 列表选中行 / 输入框 / 缩略图 / 分段轨道 | `12`（搜索栏可用 `14`） |
| 分段滑块内项 | `9`（轨道圆角减 `3`） |
| 胶囊按钮 / 筛选胶囊 / 开关 / 角标 / 圆形图标钮 | `rounded_full` / `CircleShape` / `Capsule` |

### 5.2 描边与阴影

- **常规描边**：统一 **`0.5`**（Android `0.5.dp`、iOS `0.5pt`、PC `0.5–0.75`），颜色使用 `outlineVariant` / `subtleBorder`；深色扫码叠层等纯摄影背景例外。
- **选中/聚焦描边**：`1.0` + `tintBorder`。
- **禁用生硬边框**：禁止对普通按钮使用高对比黑色/深色描边。
- **阴影层次**：浅色模式卡片使用轻量扩散阴影（`glassShadow`），悬浮导航栏与弹窗适度加重；深色模式主要依赖亮度阶梯与 `glassBorder`。

## 6. 核心组件规范（Core Components）

| 组件 | PC（`theme.rs` / `components/`） | Android（`ui/components/`） | iOS（`Theme/` / `Components/`） | 关键规则 |
| --- | --- | --- | --- | --- |
| 主/次/危险按钮 | `primary_pill_button` / `tonal_pill_button` / `destructive_pill_button` | `Button` / `OutlinedButton`（`CircleShape`，`42.dp`） | `BlinkPrimaryButtonStyle` / `BlinkTonalButtonStyle` / `BlinkDestructiveButtonStyle` | 统一全圆角胶囊；次要按钮用 `controlTrack` + `0.5` `outlineVariant`；iOS 全宽胶囊需在背景前施加 `.frame(maxWidth: .infinity)` |
| 弹窗 / 抽屉 | `ui.dialog(...)` + `surface_high` 内卡 | `GlassDialog`（`GlassControlsAndDialogs.kt`，`22.dp`） / `ModalBottomSheet`（`24.dp`） | `BlinkSheetScaffold`（`BlinkSheetScaffold.swift`，`24pt`） | 晨雾底色 + 抬升 `surfaceHigh` 内卡；抽屉顶部 `36×4` `outline` 胶囊拖手；右上角无边框 `controlTrack` 圆形关闭钮（Android `36dp` / iOS `34pt`）；底部对称 **50/50 等宽胶囊按钮对** |
| 分段控件 | `control_track` + `segmented_option` | `BlinkSegmentedControl`（`GlassControlsAndDialogs.kt`） | `BlinkSegmentedControl`（`BlinkControls.swift`） | `controlTrack` 轨道 + `3` 内边距；选中项为纯白（深色 `surfaceHigh`）抬升滑块 + `primary` 文字 + `0.5` `outlineVariant`；PC 设置页 Text Size 分段条宽度 `300` |
| 开关 | `toggle_switch`（`42×24`） | Material 3 `Switch`（`primary`） | SwiftUI `Toggle`（`.tint(pal.primary)`） | 统一胶囊轨道 + 白色圆形滑块，禁止用 `On/Off` 按钮代替 |
| 输入框 / 搜索栏 | `ui.text_input` | `GlassTextField`（`GlassControlsAndDialogs.kt`） / `GlassSearchBar`（`GlassComponents.kt`） | `BlinkTextField` / `BlinkSearchField`（`BlinkControls.swift`） | 默认 `controlTrack` 填充 + `0.5` `outlineVariant`；聚焦切 `1.0` `tintBorder`；占位符 `onSurfaceVariant @ 65%` |
| 圆形勾选 | `check_circle`（`20`） | `SelectionCheckIndicator`（`24dp`） | `BlinkCheckCircle`（`24pt`） | 统一圆形，选中 `primary` 实心白勾，未选 `1.5` `outline` 空心圆 |
| 状态徽章 | `status_badge` + `badge_bg` | `StatusBadgePill`（`GlassNavigationAndBadges.kt`） | `BlinkStatusPill`（`BlinkGlassPrimitives.swift`） | 无边框圆胶囊，`badgeBg(color)` 底 + 同色文字 |
| 顶栏 Header | 无边框标题 + 胶囊徽章 | `GlassHeader`（`GlassComponents.kt`） / `ToolboxDetailHeader` / `ChatTopBar` | 无边框标题 + `.toolbar(.hidden, for: .navigationBar)` | **严禁不透明白底顶栏或底部分割线**；返回/操作按钮统一为无边框 `controlTrack` 或 `tintSoft` 圆形按钮（Android `40dp` / iOS `38–40pt`） |
| 导航栏 | 左侧悬浮竖栏（`lib.rs`） | `FloatingGlassNavBar`（`GlassNavigationAndBadges.kt`） | `RootTabView.floatingTabBar` | 选中态统一为 `tintSoft` 胶囊 + `primary` 图标；「消息」「设备」显示 `primary` 数字胶囊角标；子页面/会话详情自动隐藏移动端悬浮底栏 |
| 聊天气泡与输入栏 | `views/chat/` 悬浮胶囊输入栏 | `ChatComposerBar` / `ChatMessageCard` | `ChatDetailView` / `ChatMessageBubbleView` | 对方气泡 `glassGradient` + `0.5` 描边，己方气泡 `userBubbleGradient`；底部统一悬浮胶囊输入区，无硬分割线 |

## 7. 跨端交互、隐私与验收约束

- **弹窗文案与按钮对称性**：短操作标签保持单行不换行（如扫码页英文 `"From gallery"` 与 `"Manual entry"`），禁止左右按钮高度不齐。
- **iOS 导航栈安全**：`ChatListView` 的 `NavigationStack` 仅消费一次性 `pendingOpenConvId` 触发跳转，禁止在 `.onAppear` 或 `.onChange(of: activeConvId)` 中无条件重压栈（防止返回动画期间触发黑屏/卡死）。
- **iOS 键盘交互与跟手收起**：所有含输入/搜索控件的滚动页及底部抽屉（`BlinkSheetScaffold`、`ChatListView`、`DevicesView`、`TotpView`、`ClipboardView`、`SettingsView`、`AppBackupSheet`）统一启用 `.scrollDismissesKeyboard(.interactively)`；聊天详情页将输入胶囊通过 `.safeAreaInset(edge: .bottom)` 挂载于消息列表底部，实现原生「信息」式跟手下拉收起；无回车键的输入（如配对 6 位数字键盘、TOTP 多行 `TextEditor`）配套键盘工具栏收起按钮，搜索框使用 `.submitLabel(.search)`。
- **跨端媒体兼容**：iOS 相册发送非跨平台图片（如 `.heic`/`.heif`）时自动转码为 `.jpg`（`0.90` 质量），确保 Windows / Linux / Android 端内联预览一致。
- **隐私防截屏**：Android 进入 2FA 验证器时启用 `FLAG_SECURE`；三端复制敏感验证码或配对口令时屏蔽剪贴板广播。
- **多语言与自适应**：文案统一来自 `blink-i18n`（PC）/ `BlinkI18n.kt`（Android）/ `BlinkStrings.swift`（iOS），中/英/日/韩 4 语下胶囊、按钮与分段控件不得溢出、重叠或跳行。
- **验收基准**：每次视觉改造需在 **浅色 + 深色** 下核对主页面、子页面、空态、弹窗/抽屉与占位符可读性，并按 360dp / 375pt 窄屏检查按钮与标题预算。

## 8. 相关文档与演进记录

- 系统架构与协议：[docs/ARCHITECTURE.md](./ARCHITECTURE.md)
- 工程化与研发规范：[docs/ENGINEERING_SPEC.md](./ENGINEERING_SPEC.md)
- Agent 与贡献者指南：[AGENTS.md](../AGENTS.md)
- 项目概览与构建：[README.md](../README.md)（[中文版](../README.zh-CN.md)）

### 近期已完成设计演进

- **iOS 渐进式 Liquid Glass 与 Share Extension 视觉统一**：在 iOS 26+ 为悬浮底部导航栏、圆形操作钮、会话筛选胶囊、分段控件、设备删除确认与备份抽屉渐进启用原生 Liquid Glass 材质，同时在旧版本平滑回退至 Floating Mist Glass；新增的 `ShareExtension` 复用同源 Mist Glass 令牌、4 语本地化与主应用外观偏好。
- **移动端会话列表双向侧滑交互**：iOS 与 Android 聊天列表均落地平滑双向侧滑（右滑标为已读/未读、左滑删除），Android 端采用悬浮圆角卡片（保留 `outlineVariant` 半透明描边）与圆形图标动作按钮，并修复了手势抖动问题。
- **移动端字阶与图标体系升级（iOS HIG + Android Material 3）**：iOS 在 `BlinkTheme.swift` 整体上调 `BlinkType`（`+1.5pt ~ +2pt`）并新增 `BlinkIcon` 梯度，同步修复 `ChatListView` 返回黑屏竞态与离线后台 HEIC 转 JPEG 预览；Android 将 `GlassCircleIconButton` 默认提升至 `40dp / 20dp`（高密度页 `36dp / 18dp`）、`FloatingGlassNavBar` 提升至 `24dp` 图标 / `56dp` 内高、输入栏提升至 `40dp`，并落实窄屏防挤压预算。
- **应用级加密备份与恢复（三端统一）**：PC（`dialogs/app_backup.rs`）、Android（`AppBackupDialog.kt`）与 iOS（`AppBackupSheet.swift`）统一落地 `BLINKBK2` 加密备份抽屉/弹窗；2FA 导入/导出收口为 `otpauth://` 与 Google Authenticator URI 迁移。
- **桌面端（PC）与 Linux 桌面体验**：升级至 `cpui 0.4.3` / `cpui-render 0.4.3` / `cpui-icons 0.4.3`；统一聊天侧栏标题字重与悬停高亮；设置页「外观」采用 `cpui::TextScale::Fixed` 驱动字体缩放（`0.92× / 1.0× / 1.12×`）；补齐 Linux X11 `_NET_WM_ICON` 窗口图标及按平台区分的 `Cmd+K` / `Ctrl+K` 快捷键提示；新增 WebDAV 共享视图、聊天回到底部浮动胶囊及系统托盘常驻。
- **移动端专项打磨**：Android 补齐系统分享直达快传弹窗（`QuickDropShareDialog.kt`）与回到底部浮动胶囊；iOS 补齐自定义无边框聊天顶栏、会话内搜索、原生 QuickLook 预览、回到底部浮动胶囊及 Dynamic Type 支持。

### 后续可选演进

- **iOS**：将 `BlinkType` 其余辅助字阶渐进迁至 `@ScaledMetric`，并持续回归中/英/日/韩 4 语布局。
- **Android**：在真机 360dp 与高字体缩放倍率下持续回归高密度卡片（TOTP / 剪贴板 / 设备列表）的触控与折行表现。
