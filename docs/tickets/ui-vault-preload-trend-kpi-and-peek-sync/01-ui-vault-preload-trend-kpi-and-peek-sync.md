# Ticket 01: UI 轻量整理（回滚保险箱预加载拆模、趋势对比 KPI 语义与清理 Peek 缓存同步）

## 目标
消化清理队列 `[57]`、`[87]`、`[98]`、`[149]`，在不引入新依赖的前提下消除 792 行红线预警并补齐 3 处桌面端状态与语义一致性细节。

## 允许修改的文件 (`owned_paths`)
- `src/views/rollback_vault_view.rs`
- `src/views/rollback_vault_view/reset_backups.rs`
- `src/views/rollback_vault_view/reset_backups_tests.rs`（新建）
- `src/views/storage_trend_view.rs`
- `src/views/storage_trend_view/forecast_card.rs`
- `src/i18n/storage_trend.rs`
- `src/views/cleanup_page.rs`
- `src/views/cleanup_page/peek_drawer.rs`
- `src/app_actions_clean.rs`

## 实施步骤
1. **回滚保险箱拆分与预加载**：
   - 将 `src/views/rollback_vault_view/reset_backups.rs` 的 `#[cfg(test)] mod tests` 完整迁移至 `src/views/rollback_vault_view/reset_backups_tests.rs`，通过 `#[cfg(test)] #[path = "reset_backups_tests.rs"] mod tests;` 引入。
   - 在 `src/views/rollback_vault_view.rs` 的 `trigger_load_rollback_vault` 中联动触发重置配置备份预加载（复用现有异步加载方法，避免重复并发扫描）。
2. **空间趋势双基线对比 KPI 标题对齐**：
   - 在 `src/i18n/storage_trend.rs` 新增 `kpi_compare_span(loc)`（`"对比区间时长"` / `"Comparison Span"`）。
   - 在 `src/views/storage_trend_view/forecast_card.rs` 与 `src/views/storage_trend_view.rs` 传递是否处于双基线对比模式标记，使 `render_kpi_row` 第 4 张卡片标题按模式切换并补双语单测。
3. **系统清理 Peek 缓存自动失效**：
   - 将 `src/views/cleanup_page.rs` 的 `mod peek_drawer;` 改为 `pub(crate) mod peek_drawer;`。
   - 在 `src/views/cleanup_page/peek_drawer.rs` 新增 `pub(crate) fn invalidate_peek_cache_for_paths(paths: &[String])` 及单元测试。
   - 在 `src/app_actions_clean.rs` 的 `clean_selected_items` 收集成功删除的 `item.path` 并在删除完成后调用 `invalidate_peek_cache_for_paths`。

## 验证命令
```bash
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --bin appcycle --all-targets -- -D warnings
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle
./scripts/verify_guards.sh
```
