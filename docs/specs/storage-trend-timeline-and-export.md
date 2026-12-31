# 空间趋势升级：交互式多基线柱状时间轴、单条基线删除与差异报告导出规格说明

## 1. 背景与痛点
1. 「操作记录 → 空间趋势」页当前已支持最多 30 个历史基线快照的精确对比，但基线列表仅以纯文字时间戳胶囊平铺展示，缺乏直观的容量变化柱状时间轴，用户难以一眼看出可用空间或应用占用是在哪一次基线发生骤变。
2. 当某条历史基线属于误录或干扰样本时，当前仅支持「清空全部基线」，无法精准删除单条基线。
3. 排查完磁盘暴涨原因后，用户缺少一键复制 Markdown 差异摘要或导出 JSON 差异审计报告归档的能力。

## 2. 目标与范围
- 新增独立子模块 `crates/appcycle-core/src/storage_trend_report.rs`（并通过 `#[path = "storage_trend_report.rs"] pub mod report; pub use report::*;` 挂载在 `crates/appcycle-core/src/storage_trend.rs` 中，**不触碰 `crates/appcycle-core/src/lib.rs`**，同时保证两文件均远低于 800 行）：
  - **时间轴归一化纯函数**：`pub struct TimelineBarPoint { pub baseline_id: String, pub timestamp_label: String, pub volume_available_bytes: u64, pub total_apps_bytes: u64, pub apps_ratio: f32 }` 与 `pub fn build_timeline_points(baselines: &[StorageBaseline], max_points: usize) -> Vec<TimelineBarPoint>`（按时间正序从左到右排列最近 `max_points` 条基线，计算 `apps_ratio` 归一化到 `[0.12, 1.0]`，空列表返回空向量）；
  - **单条基线安全删除**：`pub fn delete_baseline_from(path: &Path, id: &str) -> Result<bool, String>` 与 `pub fn delete_baseline_by_id(id: &str) -> Result<bool, String>`（从持久化列表中移除指定 `id` 并原子落盘，若未命中返回 `Ok(false)`）；
  - **差异审计报告格式化与原子导出**：
    - `pub fn format_storage_diff_markdown(diff: &StorageDiffReport, loc: Locale) -> String`（包含对比基线、时间跨度、可用空间/应用总占/可清理缓存变化，以及 Top 增长应用、瘦身应用、新增/移除应用列表）；
    - `pub fn export_storage_diff_json_to_dir(diff: &StorageDiffReport, dir: &Path) -> Result<PathBuf, String>` 与 `pub fn export_storage_diff_json_to_downloads(diff: &StorageDiffReport) -> Result<PathBuf, String>`（通过 `write_file_atomic_nofollow(..., 0o600)` 导出到 `~/Downloads/AppCycle-StorageTrend-<YYYYMMDD-HHMMSS>.json`）。
- 升级 `src/i18n/storage_trend.rs`（207 -> ~300 行）：
  - 补充时间轴标题/说明、单条删除提示、复制报告 (MD)、导出 JSON 及对应双语 Toast 文案。
- 升级 `src/views/storage_trend_view.rs`（610 -> ~750 行，严格 `<= 800` 行）：
  - 在顶部控制区（当存在 `diff_report` 时）新增「复制报告 (MD)」与「导出 JSON」两个轻量操作按钮；
  - 当记录基线数量 `>= 2` 时，在基线选择器下方渲染紧凑的**交互式容量变化柱状时间轴**（高度约 56px，每根柱体对应一条基线，高亮当前选中基线，hover 反馈，点击任意柱体即时切换 `selected_baseline_id` 刷新下方 KPI 与增长明细）；
  - 在当前选中的基线胶囊右侧增加轻量 `×` 按钮（调用 `trigger_delete_storage_baseline(id, cx)`，后台删除后自动回退选中下一条基线并弹双语 Toast）。

## 3. 安全与技术约束
- 生产代码（`#[cfg(test)]` 之前）严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- 严禁触碰 `crates/appcycle-core/src/lib.rs`、`src/views/roadmap_state.rs`、`src/app_view.rs`。
- JSON 导出与基线删除重写均须经由 `write_file_atomic_nofollow(..., 0o600)` 防符号链接劫持。

## 4. 测试与验收标准
- `crates/appcycle-core/src/storage_trend_report.rs` 内置单元测试覆盖：
  - `build_timeline_points` 空输入、单点、多点按时间正序裁剪与比例归一化区间 `[0.12, 1.0]`；
  - `delete_baseline_from` 命中删除、未命中返回 `Ok(false)` 及持久化验证；
  - `format_storage_diff_markdown` 中英文输出及增长/新增/移除条目展示；
  - `export_storage_diff_json_to_dir` 原子写入与反序列化回 `StorageDiffReport` 往返验证。
- 通过 `./scripts/verify_guards.sh` 与 `./scripts/check.sh`，并完成 Zero-Hijack `--nav history` 视觉验收。
