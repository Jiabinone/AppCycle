# history-trend-bounded-01 · 统一操作历史和空间趋势的受限读取

[规格](../../specs/history-trend-bounded.md)

复用有界普通文件读取，保留各自错误语义、容量限制和排序。

- blocked_by: []
- is_cleanup: true
- touches_ui: false
- nav: 无
- owned_paths:
  - `crates/appcycle-core/src/history.rs`
  - `crates/appcycle-core/src/storage_trend.rs`

## 验收边界

- 有界读取统一后两处都拒绝多硬链接，原文件不变。
- 历史和基线的错误信息区分大小限制，不回显输入字段。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
