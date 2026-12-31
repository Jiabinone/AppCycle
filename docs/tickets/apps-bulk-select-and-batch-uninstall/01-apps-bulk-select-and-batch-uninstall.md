# Ticket: apps-bulk-select-and-batch-uninstall-01

## 目标
实现「全部应用」页多选模式与批量安全卸载队列端到端闭环（纯 Rust 领域引擎 + UI 多选交互与确认弹窗 + 完整单测）。

## 独占修改文件 (`owned_paths`)
- `crates/appcycle-core/src/lib.rs`
- `crates/appcycle-core/src/batch_uninstall.rs` (新建)
- `src/views/apps_page.rs`
- `src/views/apps_page/bulk_ops.rs` (新建)
- `src/views/apps_list.rs`
- `docs/specs/apps-bulk-select-and-batch-uninstall.md`
- `docs/tickets/apps-bulk-select-and-batch-uninstall/01-apps-bulk-select-and-batch-uninstall.md`

## 实施步骤
1. **核心领域引擎 (`crates/appcycle-core/src/batch_uninstall.rs`)**：
   - 在 `crates/appcycle-core/src/lib.rs` 导出 `pub mod batch_uninstall;`；
   - 实现 `is_app_bulk_uninstallable`、`build_bulk_uninstall_plan`、`execute_bulk_uninstall_plan`、`format_bulk_selection_markdown` 及配套结果结构体；
   - 严格保证：系统/受保护应用不可被纳入卸载计划；跨保留应用共享的残留目录绝不被删除；多个选中应用共用的独享残留去重计数且只删一次；
   - 编写单元测试覆盖安全拦截、共享残留保护、去重、Markdown 转义与 tempdir 真实批量移除。
2. **多选 UI 与异步执行子模块 (`src/views/apps_page/bulk_ops.rs`)**：
   - 使用 `thread_local! { RefCell<BulkSelectUiState> }` 管理多选模式开关、`selected_ids`、`confirm_open`、`running`；
   - 提供公开给同级视图模块（`apps_list.rs`）的状态查询与切换辅助函数（`is_bulk_select_active`、`is_app_bulk_selected`、`toggle_app_bulk_selected`、`prune_bulk_selection`）；
   - 实现批量操作条（计数、预估释放体积、全选可见可卸载项、清空、复制选中 Markdown 清单、批量卸载触发）；
   - 实现二次确认覆层弹窗与后台异步执行逻辑（完成后同步刷新 `apps` / `mark_shared_residuals` / `updates` / `adopt.candidates` / `app_snapshot_map` / `reclaimed_total_bytes` / `volume_space` / `save_snapshot_cache` / `push_history(HistoryKind::Uninstall)` 并弹双语 Toast）；
   - 全量中英文双语对齐，按钮带 `whitespace_nowrap()`，单文件严格 ≤ 550 行。
3. **视图接线 (`src/views/apps_page.rs`, `src/views/apps_list.rs`)**：
   - `apps_page.rs`：声明 `#[path = "apps_page/bulk_ops.rs"] pub(crate) mod bulk_ops;`；页头添加「多选 / Select」切换按钮；多选激活时渲染批量操作条；`confirm_open` 时渲染二次确认弹窗；
   - `apps_list.rs`：在 `render_app_row` 中当 `bulk_ops::is_bulk_select_active()` 为真时，渲染行首勾选框（不可卸载项禁用态）并将行点击路由为勾选切换。

## 验证清单
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --locked --workspace --all-targets -- -D warnings`
- [ ] `cargo test --locked -p appcycle-core batch_uninstall`
- [ ] `cargo test --locked --bin appcycle`
- [ ] `./scripts/verify_guards.sh`
