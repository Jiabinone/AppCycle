# trend-write-guard-01 · 保存或删除趋势基线前复核磁盘内容

[规格](../../specs/trend-write-guard.md)

趋势写入统一使用经过验证的原文，删除和清空核对窗口当前展示的数据。读取失败时保留列表并提示。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav history`
- owned_paths:
  - `crates/appcycle-core/src/storage_trend.rs`
  - `crates/appcycle-core/src/storage_trend/store.rs`
  - `crates/appcycle-core/src/storage_trend_report.rs`
  - `src/views/storage_trend_view.rs`

## 验收边界

- 保存失败不替换异常原件，保留 16 MiB 上限与最新 30 份。
- 删除与清空核对磁盘和当前窗口的实际内容，错误不作空列表处理。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
