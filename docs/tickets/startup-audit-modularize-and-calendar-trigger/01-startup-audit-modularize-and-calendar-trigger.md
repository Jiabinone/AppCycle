# Ticket 01: `startup/audit.rs` 单元测试拆分与 `StartCalendarInterval` 日历触发摘要

- **Spec**: `docs/specs/startup-audit-modularize-and-calendar-trigger.md`
- **Owned Paths**:
  - `crates/appcycle-core/src/startup/audit.rs`
  - `crates/appcycle-core/src/startup/audit/tests.rs`
  - `docs/specs/startup-audit-modularize-and-calendar-trigger.md`
  - `docs/tickets/startup-audit-modularize-and-calendar-trigger/01-startup-audit-modularize-and-calendar-trigger.md`

## 任务清单
1. 将 `crates/appcycle-core/src/startup/audit.rs` 末尾的 `#[cfg(test)] mod tests` 整体迁出至新建文件 `crates/appcycle-core/src/startup/audit/tests.rs`，在 `audit.rs` 末尾仅保留 `#[cfg(test)] mod tests;`。
2. 在 `StartupPlistInspection` 新增 `pub start_calendar_interval: Option<String>`，实现纯函数 `summarize_start_calendar_interval(val: &Value) -> Option<String>`：
   - 支持单字典（按 `Month`/`Day`/`Weekday`/`Hour`/`Minute` 顺序输出 `Key=Val`）与字典数组（`; ` 拼接，超过 6 条附 `(+N)`）；
   - 空字典、空数组或非预期类型安全返回 `None`，生产代码零 `.unwrap()` / `.expect()` / `panic!()`。
3. 在 `inspect_startup_plist` 填充 `start_calendar_interval`，并在 `format_startup_plist_summary` 的「触发规则 / Triggers」行按需追加 `` · `StartCalendarInterval=...` ``。
4. 在 `crates/appcycle-core/src/startup/audit/tests.rs` 补齐单字典、数组（含 >6 条截断）、非法/空值回退及双语卡片输出单测。

## 验收标准
- `crates/appcycle-core/src/startup/audit.rs` 与 `crates/appcycle-core/src/startup/audit/tests.rs` 均严格 ≤ 800 行（目标 `audit.rs` ≤ 550 行）。
- 生产代码无 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core startup::audit` 与 `./scripts/verify_guards.sh` 全部通过。