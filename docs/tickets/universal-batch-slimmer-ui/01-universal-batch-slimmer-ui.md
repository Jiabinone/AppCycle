# Ticket: universal-batch-slimmer-ui-01

## 目标
端到端交付「系统清理 -> 二进制瘦身 (`CleanupSubTab::UniversalSlim`)」桌面工作台，并补齐核心层 Markdown 报告原子导出接口与单元测试。

## 独占修改文件 (`owned_paths`)
- `crates/appcycle-core/src/slimmer/batch.rs`
- `src/views/roadmap_state.rs`
- `src/views/universal_slim_view.rs` (新建)
- `src/views/mod.rs`
- `src/views/cleanup_page.rs`
- `src/views/purge_view.rs`
- `docs/specs/universal-batch-slimmer-ui.md`
- `docs/tickets/universal-batch-slimmer-ui/01-universal-batch-slimmer-ui.md`

## 实施步骤
1. **核心层 (`crates/appcycle-core/src/slimmer/batch.rs`)**：
   - 新增 `export_universal_slim_report_to_downloads(report: &UniversalSlimReport, locale: Locale) -> Result<String, String>`，使用 `crate::fs_utils::{home_dir, unique_export_path, write_file_atomic_nofollow}`（`0o600` 权限）写出 `~/Downloads/AppCycle-Universal-Slim-<YYYYMMDD-HHMMSS>.md`。
   - 新增单元测试验证写入内容包含标题与表格行、空候选行为正确且不覆盖已有同秒文件。
   - 注意文件当前 651 行，新增后保持在 ≤ 730 行。
2. **UI 状态 (`src/views/roadmap_state.rs`)**：
   - 在 `CleanupSubTab` 新增 `UniversalSlim`；
   - 定义 `UniversalSlimUiState` 并在 `RoadmapState` 增加 `pub(crate) universal_slim: UniversalSlimUiState`。
3. **独立视图与异步动作 (`src/views/universal_slim_view.rs`)**：
   - 实现 `trigger_universal_slim_scan`（后台调用 `scan_universal_apps(&apps, 1024 * 1024, None)`，扫描完自动勾选所有 `blocked_reason.is_none()` 项）；
   - 实现 `start_universal_batch_slim`（支持 `AtomicBool` 取消、实时更新进度 `(idx, total, app_name)`、完成后累加 `reclaimed_total_bytes`、更新 `volume_space`、记录 `HistoryKind::Clean`、保存 `last_summary` 并自动触发重扫）；
   - 实现 `copy_universal_slim_markdown` 与 `export_universal_slim_markdown`；
   - 实现 `render_universal_slim_view`（摘要指标条、筛选/全选/复制/导出/两段式确认批量瘦身工具栏、执行进度条、汇总结果条、候选列表卡片与空态提示）；
   - 全量中英文双语对齐（使用 `pick_for(loc, zh, en)`），所有操作按钮带 `whitespace_nowrap()`；
   - 控制单文件行数 ≤ 620 行，严禁生产代码出现 `.unwrap()`/`.expect()`/`panic!()`。
4. **最小入口接线**：
   - `src/views/mod.rs` 添加 `pub mod universal_slim_view;`；
   - `src/views/cleanup_page.rs` 在 `match self.roadmap.cleanup_tab` 增加 `CleanupSubTab::UniversalSlim => self.render_universal_slim_view(cx).into_any_element(),`；
   - `src/views/purge_view.rs` 的 `render_cleanup_sub_tabs` 改为数组循环渲染并加入 `CleanupSubTab::UniversalSlim`（点击首次自动调用 `this.trigger_universal_slim_scan(cx)`），确保 `purge_view.rs` 最终行数 ≤ 795 行。

## 验证清单
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --locked --workspace --all-targets -- -D warnings`
- [ ] `cargo test --locked -p appcycle-core slimmer`
- [ ] `cargo test --locked --bin appcycle`
- [ ] `./scripts/verify_guards.sh`
