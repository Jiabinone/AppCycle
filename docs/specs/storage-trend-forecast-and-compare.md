# Spec: 空间增长趋势升级 — 磁盘消耗速率与满盘预测及任意双基线区间对比

## 1. 背景与痛点
- 在 `History -> 空间增长趋势` 中，目前仅支持将「当前实时状态」与某一个历史基线做单向对比，存在两个高频运维盲区：
  1. 无法直观看到最近一段时间的**日均空间净消耗速率（Burn Rate）**、**预计磁盘写满天数（Disk Full ETA）**以及**日均膨胀最快的应用元凶**；
  2. 无法对比**任意两个历史基线（基线 A vs 基线 B）**，难以复盘“某次大版本升级前后”或“上周一 vs 上周五”之间的历史空间变化。

## 2. 目标能力
### 2.1 核心领域层 (`crates/appcycle-core/src/storage_trend/forecast.rs`)
在 `crates/appcycle-core/src/storage_trend.rs` 挂载 `pub mod forecast;` 并重导出公开类型与函数：
1. **磁盘消耗速率与满盘预测**：
   - `pub enum StorageBurnSeverity { Healthy, Warning, Critical, InsufficientData }`
   - `pub struct AppGrowthVelocity { pub bundle_id: String, pub name: String, pub total_delta_bytes: i64, pub daily_delta_bytes: i64 }`
   - `pub struct StorageForecastReport`：包含 `sample_count: usize`、`span_secs: u64`、`daily_free_delta_bytes: i64`（负值表示净消耗，正值表示净释放）、`current_available_bytes: u64`、`estimated_days_to_full: Option<u32>`、`severity: StorageBurnSeverity`、`top_growing_apps: Vec<AppGrowthVelocity>`（按日均净增长降序，最多取前 3 项，仅包含 `total_delta_bytes > 0` 的应用）。
   - `pub fn compute_storage_forecast(baselines: &[StorageBaseline], current_available_bytes: Option<u64>) -> StorageForecastReport`：
     - 纯函数实现：按 `epoch_secs` 排序，取最早与最新基线；若基线数 < 2 或时间跨度 < 3600 秒则返回 `InsufficientData`；
     - 采用 `i128` 中间运算严格防溢出计算日均变化率 `delta * 86_400 / span_secs`；
     - 当 `daily_free_delta_bytes < 0` 且可用空间 > 0 时计算 `estimated_days_to_full`（封顶 `9999` 天）；ETA ≤ 14 天为 `Critical`、≤ 45 天为 `Warning`，其余为 `Healthy`；当净释放或持平时 `estimated_days_to_full = None` 且为 `Healthy`。
2. **任意双基线区间对比**：
   - `pub fn diff_between_baselines(a: &StorageBaseline, b: &StorageBaseline) -> Option<StorageDiffReport>`：
     - 若 `a.id == b.id` 返回 `None`；
     - 否则自动按 `epoch_secs` 规范化 `(older, newer)` 并调用 `super::diff_storage_snapshots(older, newer)`，保证时间方向始终正向（旧 -> 新）。
3. **双语摘要格式化**：
   - `pub fn format_burn_rate_for(daily_free_delta_bytes: i64, loc: Locale) -> String`（如 `-1.25 GB/天` / `+420.0 MB/day`）；
   - `pub fn format_eta_for(days: Option<u32>, severity: StorageBurnSeverity, loc: Locale) -> String`。

### 2.2 桌面端 UI (`src/views/storage_trend_view/forecast_card.rs` + `src/views/storage_trend_view.rs` 极简接线)
- 使用模块内 `thread_local!` 保存可选的 `compare_target_baseline_id: Option<String>`（`None` 表示对比当前实时状态，`Some(id)` 表示与指定历史基线做双基线对比；当选中的基线被删除或与主基线相同时自动回退为 `None`）。
- **消耗速率 & 满盘预测卡片**：
  - 在 `storage_trend_view` 顶部时间轴下方渲染紧凑预测卡片：展示日均空间变化率、预计可用空间余量/满盘 ETA 徽章（按 `Healthy/Warning/Critical` 语义配色），以及 Top 3 日均增速最快应用胶囊（支持点击定位到应用管理页）；样本不足时展示温和引导提示（“再记录 1 条间隔 ≥ 1 小时的基线即可启用消耗速率预测”）。
- **对比目标切换器**：
  - 在基线选择区下方提供轻量「对比目标 / Compare Against」胶囊条：默认「当前实时 / Live」，当基线数 ≥ 2 时支持点击任意其他历史基线进行双基线区间对比；切换后 KPI 卡片、增长/缩减应用明细及「复制 Markdown / 导出 JSON」均自动反映所选区间。
- **中英文 i18n**：全部新增文案通过 `pick_for(loc, zh, en)` 双语对齐。

## 3. 安全与技术护栏
- 严禁触碰 `src/views/roadmap_state.rs` 与 `src/views/history_page.rs`。
- 纯计算严禁除零、整数溢出或 `.unwrap()` / `.expect()` / `panic!()`。
- `crates/appcycle-core/src/storage_trend.rs`（当前 660 行）与 `src/views/storage_trend_view.rs`（当前 622 行）仅做最小接线，所有新增文件严格 ≤ 800 行。

## 4. 验收标准
- 核心单测覆盖：基线不足/跨度 < 1 小时返回 `InsufficientData`、持续消耗触发 `Critical`/`Warning`/`Healthy` 与精确 ETA 计算、净释放场景返回 `None` ETA、Top 3 日均增速应用排序、大数值无溢出、`diff_between_baselines` 同 ID 返回 `None` 及逆序入参自动规范化为 `older -> newer`。
- `cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace` 与 `./scripts/verify_guards.sh` 全绿。
- Zero-Hijack `--nav history`（切换至空间趋势）中英文深浅色模式渲染无溢出。
