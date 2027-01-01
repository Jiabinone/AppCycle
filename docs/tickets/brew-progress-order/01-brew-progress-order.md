# brew-progress-order-01 · 升级进度不被迟到的下载日志打断

[规格](../../specs/brew-progress-order.md)

在同一次升级中按阶段更新进度，旧的下载和索引消息不再覆盖安装或完成状态。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav updates`
- owned_paths:
  - `crates/appcycle-core/src/homebrew.rs`

## 验收边界

- 日志乱序不会触发异常或让终态文案倒退。
- 当前升级的正常进度仍可推进，控制台保留原日志。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
