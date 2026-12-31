# Ticket 01: 运行监控内存与进程家族诊断报告导出及 CLI `--markdown` 支持

## 目标
端到端实现运行监控（应用家族与孤儿后台进程）的中英双语 Markdown 诊断报告、0o600 原子 JSON 快照导出，以及 `appcycle ps --markdown` CLI 能力。

## 文件边界（`owned_paths`）
- 新建 `crates/appcycle-core/src/runtime/report.rs`
- 修改 `crates/appcycle-core/src/runtime.rs`（仅声明 `#[path = "runtime/report.rs"] mod report;` 并 `pub use`，严禁超 800 行，严禁修改 `lib.rs`）
- 新建 `src/views/runtime_page/report_actions.rs`
- 修改 `src/views/runtime_page.rs`（仅引入子模块并在 `sub_toolbar` 接入「复制诊断」与「导出 JSON」按钮）
- 修改 `src/cli_runtime.rs`（为 `run_cli_ps` 增加 `--markdown` 选项与互斥校验及单测）

## 实现步骤
1. **核心层 (`crates/appcycle-core/src/runtime/report.rs`)**：
   - 实现 `RuntimeReportSummary`、`summarize_runtime_snapshot`、`format_runtime_markdown`、`export_runtime_json_to_dir`（供单测与生产复用）和 `export_runtime_json_to_downloads`。
   - Markdown 表格需正确转义 `|` 与控制字符，按 `sort_by_cpu` 排序，`only_orphans` 为 `true` 时聚焦孤儿进程段。
   - JSON 导出使用 `write_file_atomic_nofollow` + `0o600` 权限，文件名 `AppCycle-Runtime-<YYYYMMDD-HHMMSS>.json`。
2. **UI 层 (`src/views/runtime_page/report_actions.rs` & `src/views/runtime_page.rs`)**：
   - 在 `report_actions.rs` 实现 `action_copy_runtime_report`（复用 `appcycle_core::console_log::copy_text_to_clipboard`）和 `action_export_runtime_json`（后台线程导出 + `push_history(HistoryKind::Config, ...)` + Toast）。
   - 在 `runtime_page.rs` 的 `render_runtime_sub_toolbar` 中，当 `cur != RuntimeSubTab::Ports` 时在排序按钮旁渲染两枚 `whitespace_nowrap` 紧凑按钮。
3. **CLI 层 (`src/cli_runtime.rs`)**：
   - `run_cli_ps` 支持 `--markdown`，拦截 `--json` 与 `--markdown` 同时指定，复用 `format_runtime_markdown` 输出。
4. **测试与门禁**：
   - 在 `crates/appcycle-core/src/runtime/report.rs` 与 `src/cli_runtime.rs` 补充完整单元测试。
   - 运行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、定向 `cargo test` 及 `./scripts/verify_guards.sh`。

## 验收标准
- `Runtime -> 应用家族` 与 `Runtime -> 孤儿后台进程` 工具栏显示「复制诊断 / Copy Report」与「导出 JSON / Export JSON」，点击均正常工作并给出双语 Toast，导出记录写入操作历史。
- `appcycle ps --markdown` 与 `appcycle ps --orphans --markdown --limit 10` 输出格式整洁的 Markdown 诊断报告；`appcycle ps --json --markdown` 返回非零退出码与清晰报错。
- 所有改动文件 ≤ 800 行，生产代码零 `.unwrap()` / `.expect()` / `panic!()`。
