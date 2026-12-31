# Spec: `startup/audit.rs` 单元测试拆分与 `StartCalendarInterval` 日历触发摘要

## 1. 背景与目标
1. **消除 800 行护栏隐患**：`crates/appcycle-core/src/startup/audit.rs` 当前已达 793 行，距离 `scripts/verify_guards.sh` 的单文件 ≤ 800 行硬红线仅差 7 行，任何小幅修复或扩展都会直接触发门禁失败。
2. **补齐挂账 `[41]`**：当前 `StartupPlistInspection` 仅解析 `RunAtLoad`、`KeepAlive`、`StartInterval`，尚未解析 macOS launchd 常见的 `StartCalendarInterval`（定时日历触发规则，可能是单个 `Dictionary` 或 `Array<Dictionary>`），导致定时任务排障卡片缺少触发时间摘要。

本规格以零新增依赖、零 UI 破坏的方式，将 `audit.rs` 的单元测试拆至独立子模块，并补全 `StartCalendarInterval` 解析与中英文 Markdown 展示。

## 2. 功能与架构设计

### 2.1 拆分 `audit.rs` 单元测试至独立子模块
- 保留 `crates/appcycle-core/src/startup.rs` 中的 `pub mod audit;` 声明不变。
- 将 `crates/appcycle-core/src/startup/audit.rs` 末尾的 `#[cfg(test)] mod tests { ... }` 整体迁移至 `crates/appcycle-core/src/startup/audit/tests.rs`，并在 `audit.rs` 末尾保留 `#[cfg(test)] mod tests;`。
- 拆分后 `audit.rs` 保持在 ~520 行左右，`audit/tests.rs` 保持在 ~380 行左右，均远低于 800 行红线。

### 2.2 解析并格式化 `StartCalendarInterval`
- 在 `StartupPlistInspection` 结构体新增字段：
  - `pub start_calendar_interval: Option<String>`
- 在 `crates/appcycle-core/src/startup/audit.rs` 新增纯函数 `summarize_start_calendar_interval(val: &Value) -> Option<String>`：
  - 单个 `Value::Dictionary(dict)`：按固定时间粒度顺序 `["Month", "Day", "Weekday", "Hour", "Minute"]` 提取整型键值（`as_unsigned_integer` 或 `as_signed_integer`），格式化为 `Key=Val` 并以 `, ` 拼接（例如 `Weekday=1, Hour=9, Minute=0`）；若字典存在其他非空标量键则按字典序追加，空字典返回 `None`。
  - `Value::Array(arr)`：依次格式化每个 `Dictionary` 元素，过滤空项后用 `; ` 连接（最多展示前 6 条，超出时附加 ` (+N)` 防超长，例如 `Hour=9, Minute=0; Hour=18, Minute=30`）；若无有效条目返回 `None`。
  - 其他 plist 值类型返回 `None`。
- 在 `inspect_startup_plist` 中读取 `dict.get("StartCalendarInterval").and_then(summarize_start_calendar_interval)` 填入 `StartupPlistInspection.start_calendar_interval`。
- 在 `format_startup_plist_summary` 的「触发规则 / Triggers」一行中：
  - 保留既有 `RunAtLoad=... · KeepAlive=... · StartInterval=...` 格式；
  - 当 `info.start_calendar_interval` 为 `Some(cal)` 时，追加 ` · \`StartCalendarInterval={cal}\``（避免无日历触发时产生视觉噪音，同时保持既有单测 100% 兼容）。

## 3. 边界与约束
- 严禁修改 `Cargo.toml`、`Cargo.lock`、`crates/appcycle-core/src/fs_utils.rs`（被在途票占用）或任何 `src/` UI 文件。
- 生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- 所有涉及文件严格 ≤ 800 行。

## 4. 验证计划
- 既有 `startup::audit::tests` 全部用例迁移至 `audit/tests.rs` 并 100% 通过。
- 新增单元测试覆盖：
  1. 单个 `StartCalendarInterval` 字典（如 `Weekday=1, Hour=9, Minute=0`）在 XML 与 Binary plist 下的解析与中英文 Markdown 卡片输出；
  2. 多条目 `StartCalendarInterval` 数组（含超过 6 条时的截断计数 `(+N)`）与空字典/非法类型的安全回退（返回 `None`，不 panic）。
- 运行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core startup::audit` 与 `./scripts/verify_guards.sh` 全绿。