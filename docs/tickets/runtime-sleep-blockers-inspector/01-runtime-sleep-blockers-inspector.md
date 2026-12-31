# Ticket: runtime-sleep-blockers-inspector-01

## 目标
实现 `docs/specs/runtime-sleep-blockers-inspector.md`，在「运行监控 (`--nav runtime`)」新增「休眠拦截 / Sleep Blockers」子页，提供原生 `pmset -g assertions` 解析、态势汇总、分类筛选、受保护进程识别、用户进程一键安全终止与 Markdown 审计报告复制。

## Owned Paths（严禁越界修改）
- `crates/appcycle-core/src/runtime.rs`
- `crates/appcycle-core/src/runtime/sleep_blockers.rs`（新建）
- `src/runtime_actions.rs`
- `src/views/runtime_page.rs`
- `src/views/runtime_page/sleep_blockers.rs`（新建）
- `docs/specs/runtime-sleep-blockers-inspector.md`
- `docs/tickets/runtime-sleep-blockers-inspector/01-runtime-sleep-blockers-inspector.md`

## 实施清单
1. **Core 层 (`crates/appcycle-core/src/runtime/sleep_blockers.rs` + `runtime.rs`)**：
   - 在 `runtime.rs` 仅新增 `pub mod sleep_blockers;` 导出（严禁膨胀 `runtime.rs`）。
   - 实现 `SleepBlockerCategory`、`SleepBlockerFilter`、`SleepBlockerItem`、`SleepBlockersSnapshot`。
   - 实现纯 Rust `parse_pmset_assertions`、`is_sleep_blocker_protected`、`scan_sleep_blockers`、`filter_sleep_blockers`、`format_sleep_blockers_markdown`。
   - 编写完整单元测试（真实 `pmset` 样例解析、`Created for PID` 与 `Details` 关联、超 24 小时时长解析、系统进程保护护栏、筛选与搜索、Markdown 转义）。
2. **UI 层 (`src/runtime_actions.rs` + `src/views/runtime_page.rs` + `src/views/runtime_page/sleep_blockers.rs`)**：
   - 在 `RuntimeSubTab` 枚举新增 `SleepBlockers`（注意 `src/runtime_actions.rs` 当前 776 行，仅增枚举变体与必要 1–2 行匹配，确保 `<= 785` 行）。
   - 在 `src/views/runtime_page.rs` 接入第 4 枚页签胶囊与内容渲染分发，搜索框与顶部刷新按钮联动休眠拦截页。
   - 在 `src/views/runtime_page/sleep_blockers.rs` 实现独立状态缓存、态势横幅、筛选胶囊、进程断言列表、受保护徽标、非受保护进程一键安全终止（复用 `query_pid_live_identity` + `terminate_single_process`）及「复制报告」按钮。
   - 确保中英文双语完整对齐、深浅色主题对比度清晰、按钮全部 `flex_shrink_0` + `whitespace_nowrap`。

## 验收与自检命令
- `./scripts/verify_guards.sh`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core sleep_blockers`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle`
