# Feature Spec: <功能名称>

- **日期**：YYYY-MM-DD
- **状态**：Draft / Approved / Implemented
- **关联 Milestone / Issue**：`#<id>`

---

## 1. 目标与非目标（Goals / Non-Goals）

### Goals
- 明确本次要解决的核心问题与可验证目标。

### Non-Goals
- 明确本次**不做**的范围，防止需求蔓延。

---

## 2. 领域模型与协议契约

- **新增/变更领域类型**（`blink-core`）：
  - 结构体 / 枚举 / 状态机变体
- **协议帧变更**（`ControlFrame` / `BlinkEvent`）：
  - 严格遵守 `bincode` **末尾追加**与 `#[serde(default)]` 向后兼容原则
- **FFI 契约变更**（`blink-ffi`）：
  - 新增 `uniffi::Enum`、`uniffi::Record`、方法与错误变体（同步 Kotlin & Swift 绑定）

---

## 3. 存储与生命周期

- 是否写入 SQLite（表名、索引、Schema 迁移版本）
- 是否进入受管 `blobs/`（或绕过 `blobs/` 直写目标路径）
- 失败、取消、断网重连时的临时文件清理与事务回滚策略

---

## 4. 状态机与边界条件

- 正常路径状态流转图 / 转移表
- 异常与安全边界：
  - 取消 / 拒绝 / 超时 / 对端离线
  - 并发竞态与重入
  - 路径穿越清洗、文件重名处理、权限与信任等级校验（禁止静默提权）

---

## 5. 模块归属与文件预算（≤ 500 行/文件）

| 端侧 / Crate | 文件路径（新增或修改） | 职责说明 | 预计行数 |
|---|---|---|---:|
| `blink-core` | `crates/blink-core/src/...` | | |
| `blink-store` | `crates/blink-store/src/...` | | |
| `blink-sdk` | `crates/blink-sdk/src/...` | | |
| `blink-ffi` | `crates/blink-ffi/src/...` | | |
| Desktop | `crates/blink-app/src/...` | | |
| Android | `mobile/android/app/src/...` | | |
| iOS | `mobile/ios/Sources/BlinkIM/...` | | |

---

## 6. 验收测试矩阵（Acceptance Matrix → TDD 用例）

| 编号 | 层级（L1/L2/L3/L4） | 测试场景与前置条件 | 期望断言 |
|---|---|---|---|
| T1 | L1 单元测试 | | |
| T2 | L2 契约测试 | | |
| T3 | L3 端到端测试 | | |
