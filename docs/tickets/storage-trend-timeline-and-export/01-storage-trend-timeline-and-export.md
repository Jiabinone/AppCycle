# Ticket 01: 空间趋势升级 — 交互式多基线时间轴、单条删除与差异报告导出

## 关联规格
- Spec: `docs/specs/storage-trend-timeline-and-export.md`

## 独占修改路径 (`owned_paths`)
- `crates/appcycle-core/src/storage_trend.rs`
- `crates/appcycle-core/src/storage_trend_report.rs`
- `src/views/storage_trend_view.rs`
- `src/i18n/storage_trend.rs`

## 执行步骤
1. **核心子模块 (`crates/appcycle-core/src/storage_trend_report.rs` + `storage_trend.rs`)**
   - 在 `storage_trend.rs` 仅新增 `#[path = "storage_trend_report.rs"] pub mod report; pub use report::*;` 并暴露必要包内辅助（如 `store_path` / `load_baselines_from` / `save_baselines_to` 可见性），严禁修改 `lib.rs`。
   - 在 `storage_trend_report.rs` 实现 `TimelineBarPoint`、`build_timeline_points`、`delete_baseline_from`、`delete_baseline_by_id`、`format_storage_diff_markdown`、`export_storage_diff_json_to_dir`、`export_storage_diff_json_to_downloads` 及完整单元测试。
2. **双语文案与桌面端视图 (`src/i18n/storage_trend.rs`, `src/views/storage_trend_view.rs`)**
   - 在 `src/i18n/storage_trend.rs` 补齐中英双语文案。
   - 在 `src/views/storage_trend_view.rs` 实现：
     - 头部「复制报告 (MD)」与「导出 JSON」按钮及异步导出动作；
     - 交互式多基线柱状时间轴（基线数 `>= 2` 时展示，点击柱体切换比对基线）；
     - 选中基线胶囊的 `×` 单条删除交互与后台刷新。
   - 确认所有修改文件严格 `<= 800` 行且零禁令模式。
3. **验证与验收**
   - 执行 `./scripts/verify_guards.sh` 与 `./scripts/check.sh` 确认全绿。
   - 在主仓执行 Zero-Hijack `--nav history`（切至空间趋势）视觉核验。
