# Ticket: cleanup-item-peek-and-report-01

## 目标
升级 `Cleanup -> 系统清理` 体验：为每条清理项增加纯只读异步「检视 / Peek」内联抽屉（透视 Top-8 最大子文件/子目录及占比条，支持直达 Finder），并在顶部操作栏新增一键复制 Markdown 清理审计清单功能。

## 规格引用
- `docs/specs/cleanup-item-peek-and-report.md`

## 允许修改的文件（owned_paths）
- `crates/appcycle-core/src/cleanup.rs`
- `crates/appcycle-core/src/cleanup/inspect.rs`（新建）
- `src/views/cleanup_page.rs`
- `src/views/cleanup_page/peek_drawer.rs`（新建）
- `docs/specs/cleanup-item-peek-and-report.md`
- `docs/tickets/cleanup-item-peek-and-report/01-cleanup-item-peek-and-report.md`

> 严禁修改 `src/views/mod.rs`、`src/views/roadmap_state.rs`、`src/i18n/cleanup.rs` 或其他非 owned_paths 文件。

## 实施步骤
1. **Core 层实现 (`crates/appcycle-core/src/cleanup/inspect.rs`)**
   - 实现 `CleanupChildEntry`、`CleanupPeekSnapshot`、`peek_cleanup_target`、`peek_cleanup_path` 与 `format_cleanup_report_markdown`。
   - 目录扫描严格使用 `symlink_metadata` 不跟随符号链接，受直接子项上限（512）与 `dir_size_bounded`（8,000）约束，确保响应迅捷。
   - 编写单元测试覆盖目录排序/占比、单文件、符号链接防护与双语 Markdown 报告生成。
2. **Core 层导出 (`crates/appcycle-core/src/cleanup.rs`)**
   - 添加 `#[path = "cleanup/inspect.rs"] pub mod inspect;` 并重导出公开符号。
3. **UI 子模块 (`src/views/cleanup_page/peek_drawer.rs`)**
   - 用 `thread_local! RefCell` 管理展开状态、加载态与 `CleanupPeekSnapshot` 缓存。
   - 实现 `render_cleanup_copy_report_btn`、`render_cleanup_row_action_btns`（包含「检视 / Peek」与「定位 / Reveal」按钮，均 `stop_propagation`）与 `render_cleanup_peek_drawer`（内联展示文件/目录数、Top-8 子项占比条与子项 Finder 定位）。
   - 编写双语格式化与缓存状态辅助单测。
4. **UI 最小接线 (`src/views/cleanup_page.rs`)**
   - 声明 `#[path = "cleanup_page/peek_drawer.rs"] mod peek_drawer;`。
   - 在顶部摘要操作栏接入 `self.render_cleanup_copy_report_btn(&items, current_filter, cx)`；用 `self.render_cleanup_row_action_btns(...)` 替换行尾内联 `clean-finder` 按钮，并在每条清理行外层容器按需挂载 `self.render_cleanup_peek_drawer(&item.path, cx)`，确保 `cleanup_page.rs` 严格 `<= 780` 行。
5. **验收门禁**
   - 执行 `./scripts/verify_guards.sh`
   - 执行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`
   - 执行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
   - 执行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core cleanup`
   - 执行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle`
