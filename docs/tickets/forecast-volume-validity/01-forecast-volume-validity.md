# forecast-volume-validity-01 · 满盘预测区分容量缺失与真实零余量

[规格](../../specs/forecast-volume-validity.md)

预测只使用有总容量的基线。缺少足够有效样本时提示数据不足，已确认零余量时显示空间用尽。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav history`
- owned_paths:
  - `crates/appcycle-core/src/storage_trend/forecast.rs`
  - `src/views/storage_trend_view/forecast_card.rs`

## 验收边界

- 总量未知不参与趋势计算，缺样本时提示与实际缺口一致。
- 真实零余量不能显示健康，非零余量不足一天不显示已经用尽。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
