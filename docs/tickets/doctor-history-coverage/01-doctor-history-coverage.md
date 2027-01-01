# doctor-history-coverage-01 · 体检历史不把未读容量算成磁盘骤降

[规格](../../specs/doctor-history-coverage.md)

为历史保留存储指标的可用性，只有两次都能比较时才显示磁盘差额或相关诊断变化。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav settings`
- owned_paths:
  - `crates/appcycle-core/src/doctor/history.rs`
  - `src/views/doctor_view/history_strip.rs`

## 验收边界

- 未知容量不参与增减，已知零可用值有效。
- 保留旧数据兼容，存储检查缺失不伪造相关修复结论。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
