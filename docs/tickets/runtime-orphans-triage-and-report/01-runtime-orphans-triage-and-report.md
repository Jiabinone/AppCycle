# Ticket: runtime-orphans-triage-and-report-01

## 目标
实现运行监控孤儿/暗桩进程智能分流、安全批量清理与 Markdown/JSON 审计报告导出端到端闭环。

## 独占修改文件 (`owned_paths`)
- `crates/appcycle-core/src/runtime.rs`
- `crates/appcycle-core/src/runtime/orphans_audit.rs` (新建)
- `src/views/runtime_ports_orphans.rs`
- `src/views/runtime_orphans_extra.rs` (新建)
- `docs/specs/runtime-orphans-triage-and-report.md`
- `docs/tickets/runtime-orphans-triage-and-report/01-runtime-orphans-triage-and-report.md`

## 实施步骤
1. **核心领域模块 (`crates/appcycle-core/src/runtime/orphans_audit.rs`)**：
   - 在 `crates/appcycle-core/src/runtime.rs` 顶部添加 1 行 `pub mod orphans_audit;`；
   - 在 `orphans_audit.rs` 中定义 `OrphanKindFilter`、`OrphanAuditSummary`、`OrphanAuditExport`；
   - 实现 `summarize_orphan_processes`、`filter_orphan_processes`、`collect_safe_batch_orphan_targets`、`format_orphans_audit_markdown` 与 `export_orphans_audit_json_to_downloads`（复用 `crate::fs_utils::{escape_markdown_cell, home_dir, unique_export_path, write_file_atomic_nofollow}`）；
   - 编写单元测试覆盖所有筛选条件、安全白名单拦截（`is_protected == true`、`BackgroundAgent`、`pid <= 1` 均被排除）、Markdown 表格转义与 JSON 导出。
2. **UI 子模块 (`src/views/runtime_orphans_extra.rs`)**：
   - 使用 `thread_local! { RefCell<OrphansToolbarState> }` 存储 `kind_filter`、`batch_confirm_armed` 与 `batch_running`；
   - 实现 `render_orphans_toolbar`（分类筛选胶囊 + 内存摘要 + 复制 Markdown + 导出 JSON + 两段式一键清理卸载残留按钮）；
   - 实现 `copy_orphans_markdown_action`、`export_orphans_json_action` 与 `execute_batch_kill_uninstalled_orphans`（后台逐项调用 `terminate_single_process(..., false)`，完成后写 `HistoryKind::Clean`、弹双语 Toast、触发刷新）；
   - 全量中英文双语文案对齐（`pick_for(loc, zh, en)`），按钮统一 `whitespace_nowrap()`。
3. **视图接线 (`src/views/runtime_ports_orphans.rs`)**：
   - 添加 `#[path = "runtime_orphans_extra.rs"] mod runtime_orphans_extra;`；
   - 在 `render_runtime_orphans_list` 中接入 `orphans_audit::filter_orphan_processes` 与顶部 `render_orphans_toolbar(cx)`；
   - 确保 `runtime_ports_orphans.rs` ≤ 760 行，`runtime_orphans_extra.rs` ≤ 480 行。

## 验证清单
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --locked --workspace --all-targets -- -D warnings`
- [ ] `cargo test --locked -p appcycle-core orphans_audit`
- [ ] `cargo test --locked --bin appcycle`
- [ ] `./scripts/verify_guards.sh`
