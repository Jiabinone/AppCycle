# Ticket 01: 空间增长趋势消耗速率/满盘预测与双基线区间对比

## 范围与文件归属 (`owned_paths`)
- `crates/appcycle-core/src/storage_trend.rs`（仅挂载 `pub mod forecast;` 并重导出）
- `crates/appcycle-core/src/storage_trend/forecast.rs`（新建预测与双基线对比引擎及单元测试）
- `src/views/storage_trend_view.rs`（极简接线：挂载 `mod forecast_card;`、适配双基线 `current_storage_diff` 与插入预测/对比目标 UI）
- `src/views/storage_trend_view/forecast_card.rs`（新建预测卡片与对比目标切换器 UI）

## 实现步骤
1. 在 `crates/appcycle-core/src/storage_trend/forecast.rs` 实现 `StorageBurnSeverity`、`AppGrowthVelocity`、`StorageForecastReport`、`compute_storage_forecast`、`diff_between_baselines` 及双语格式化函数，并编写完整单元测试。
2. 在 `crates/appcycle-core/src/storage_trend.rs` 挂载 `pub mod forecast;` 并重导出。
3. 在 `src/views/storage_trend_view/forecast_card.rs` 实现预测卡片（含 Top 3 增速应用跳转）与「对比目标（当前实时 / 历史基线 B）」切换条。
4. 在 `src/views/storage_trend_view.rs` 接线 `current_storage_diff` 与两处渲染插槽，确保导出/复制同步使用当前对比区间。

## 验证清单
- `cargo test --locked -p appcycle-core storage_trend`
- `cargo clippy --locked --workspace --all-targets -- -D warnings`
- `./scripts/verify_guards.sh`
- Zero-Hijack 视觉验收：`--nav history`（中英文、深浅色）核验空间趋势预测卡片与双基线切换排版。
