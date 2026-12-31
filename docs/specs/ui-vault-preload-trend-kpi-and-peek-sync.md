# UI 轻量整理：回滚保险箱预加载与拆模、趋势对比 KPI 语义与清理 Peek 缓存同步

## 1. 背景与目标
本规格集中清理 4 项桌面端体验与维护性挂账，避免大文件逼近 800 行红线并补齐页面状态一致性：
1. **回滚保险箱红线加固与联动预加载**（挂账 `[57]`、`[98]`）：
   - `src/views/rollback_vault_view/reset_backups.rs` 当前已达 792 行（距离 800 行硬红线仅余 8 行），需将其 `#[cfg(test)]` 拆分至独立测试子文件 `reset_backups_tests.rs`。
   - 当前进入「历史 → 回滚快照」时，`trigger_load_rollback_vault` 仅加载版本回滚快照，导致「重置配置备份」分段角标在点击切换前始终显示 `(0)`；应在 `trigger_load_rollback_vault` 中同步触发重置备份列表的轻量预加载（仅在未加载且未处于加载中时触发）。
2. **空间趋势双基线区间对比 KPI 标题对齐**（挂账 `[149]`）：
   - 当前在双基线区间对比模式下，`render_kpi_row` 第 4 张 KPI 卡片标题仍显示「距基线时长 / Since Baseline」，与历史双基线区间语义不符；应动态切换为「对比区间时长 / Comparison Span」。
3. **系统清理完成后 Peek 缓存自动失效**（挂账 `[87]`）：
   - 当前执行系统清理删除后，`cleanup_page::peek_drawer` 的 `PEEK_STATE` 缓存不会自动清理已删除路径，导致重新展开或再次查看时显示过期目录数据；应在 `clean_selected_items` 成功删除项后自动失效对应路径缓存。

## 2. 设计方案
### 2.1 回滚保险箱拆模与联动预加载
- 新建 `src/views/rollback_vault_view/reset_backups_tests.rs`，迁移 `reset_backups.rs` 末尾全部 `#[cfg(test)]` 单元测试，在 `reset_backups.rs` 末尾改为：
  ```rust
  #[cfg(test)]
  #[path = "reset_backups_tests.rs"]
  mod tests;
  ```
- 在 `reset_backups.rs` 中确认/暴露 `pub(super) fn trigger_preload_reset_backups(&mut self, cx: &mut Context<Self>)`（复用现有加载逻辑：若 `!loaded_once && !loading` 则后台异步执行 `list_reset_backups()` 并刷新状态）。
- 在 `src/views/rollback_vault_view.rs` 的 `trigger_load_rollback_vault` 中联动调用 `self.trigger_preload_reset_backups(cx)`，使进入回滚快照页后两个分段角标均能第一时间展示真实计数。

### 2.2 空间趋势双基线对比 KPI 标题动态切换
- 在 `src/i18n/storage_trend.rs` 新增双语文案函数：
  ```rust
  pub fn kpi_compare_span(loc: Locale) -> &'static str {
      pick_for(loc, "对比区间时长", "Comparison Span")
  }
  ```
- 在 `src/views/storage_trend_view/forecast_card.rs` 暴露轻量判定函数 `pub(super) fn is_compare_mode_active(baselines: &[StorageBaseline], selected_id: Option<&str>) -> bool`（与 `resolve_storage_diff` 复用同一 `sync_compare_target_id` / 目标存在性逻辑），或在 `resolve_storage_diff` 中同步返回 `(StorageDiffReport, bool)`。
- 在 `src/views/storage_trend_view.rs` 的 `render_kpi_row(diff, is_comparing, loc, p)` 中：当 `is_comparing == true` 时使用 `i18n::kpi_compare_span(loc)`，否则使用 `i18n::kpi_elapsed(loc)`。

### 2.3 系统清理 Peek 缓存自动失效
- 在 `src/views/cleanup_page.rs` 将 `mod peek_drawer;` 调整为 `pub(crate) mod peek_drawer;`（仅 1 行可见性变更）。
- 在 `src/views/cleanup_page/peek_drawer.rs` 新增：
  ```rust
  pub(crate) fn invalidate_peek_cache_for_paths(paths: &[String])
  ```
  遍历 `paths`，从 `PEEK_STATE` 的 `cache`、`expanded_paths`、`loading_paths` 中移除对应键。
- 在 `src/app_actions_clean.rs` 的 `clean_selected_items` 中记录成功删除的 `removed_paths: Vec<String>`，当 `!removed_paths.is_empty()` 时调用 `crate::views::cleanup_page::peek_drawer::invalidate_peek_cache_for_paths(&removed_paths)`。

## 3. 测试与验收标准
- `reset_backups_tests.rs` 保持原有单测全绿且 `reset_backups.rs` 降至 `<= 680` 行，所有涉及文件严格 `<= 800` 行。
- 新增单元测试覆盖：
  1. `storage_trend` 双基线模式 vs 当前态 KPI 标题双语输出；
  2. `peek_drawer::invalidate_peek_cache_for_paths` 仅清除目标路径的 `cache`/`expanded_paths`/`loading_paths` 而不影响其他未删除项。
- `cargo clippy --locked --bin appcycle --all-targets -- -D warnings` 与 `cargo test --locked --bin appcycle` 全绿，且 `./scripts/verify_guards.sh` 通过。
