# doctor-history-preserve-01 · 体检历史异常时保留原文件与本次结果

[规格](../../specs/doctor-history-preserve.md)

只在文件缺失或已成功解析时追加。保存失败保留旧文件，并在界面标明本次结果仅供本次会话查看。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav settings`
- owned_paths:
  - `crates/appcycle-core/src/fs_utils.rs`
  - `crates/appcycle-core/src/fs_utils/bounded.rs`
  - `crates/appcycle-core/src/doctor/history.rs`
  - `src/views/doctor_view/history_strip.rs`

## 验收边界

- 读取异常不覆盖旧历史，写失败时仍显示本次结果及双语提示。
- 单次读取受上限约束，首次写入为私有文件，过多历史只保留最近 30 条。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
