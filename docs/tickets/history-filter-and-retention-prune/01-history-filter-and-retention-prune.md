# Ticket: history-filter-and-retention-prune-01

## 目标
实现 `docs/specs/history-filter-and-retention-prune.md` 规定的操作历史组合筛选、分层保留裁剪与防误删两段确认闭环。

## 允许修改/新建文件 (`owned_paths`)
- `crates/appcycle-core/src/history.rs`（仅增加 `#[path = "history/query.rs"] pub mod query;` 2 行声明）
- `crates/appcycle-core/src/history/query.rs`（新建，组合筛选、时间维度识别、分层保留裁剪与单元测试）
- `src/views/history_page.rs`（最小接线：引入 `query_bar` 子模块、统一筛选与导出数据源、替换页头清空按钮为两段确认、挂载二级筛选栏与空态重置，保持 ≤ 700 行）
- `src/views/history_page/query_bar.rs`（新建，模块局部筛选/武装状态、时间胶囊、仅看释放空间开关、仅留近 30/50 条与清空两段确认按钮）
- `docs/specs/history-filter-and-retention-prune.md`
- `docs/tickets/history-filter-and-retention-prune/01-history-filter-and-retention-prune.md`

## 实施步骤
1. **Core 子模块**：新建 `crates/appcycle-core/src/history/query.rs` 并在 `crates/appcycle-core/src/history.rs` 中声明 `pub mod query;`。实现 `HistoryTimeScope`、`HistoryFilterOptions`、`matches_history_options`、`filter_history_entries`、`HistoryRetentionPlan`、`plan_history_retention`、`prune_history_keep_latest_at`、`prune_history_keep_latest`，并补齐覆盖所有边界的单元测试。
2. **UI 子模块**：新建 `src/views/history_page/query_bar.rs`，实现模块局部筛选状态、两段确认状态（5 秒超时）、时间范围胶囊、「仅看释放空间」开关、「重置筛选」、安全裁剪按钮（仅留近 30/50 条）以及防误触「清空记录」按钮，注意深浅色边框对比度与 `whitespace_nowrap()`。
3. **视图接线**：更新 `src/views/history_page.rs`，使列表展示、复制 Markdown、导出 JSON 均基于 `current_history_filter_options(self.history_filter)`，在筛选无结果时支持一键重置筛选。
4. **验证**：
   - 运行 `scripts/verify_guards.sh` 确认全仓 ≤ 800 行且无禁用调用；
   - 运行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core history` 与 `cargo clippy --locked --workspace --all-targets -- -D warnings`。
