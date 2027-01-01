# storage-exports-preserve-01 · 同名空间报告并发导出不覆盖

[规格](../../specs/storage-exports-preserve.md)

三种空间报告使用独占发布，冲突时改用新文件名并返回实际路径。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `crates/appcycle-core/src/apfs_snapshots_report.rs`
  - `crates/appcycle-core/src/storage_trend_report.rs`
  - `crates/appcycle-core/src/space_lens.rs`

## 验收边界

- 同一时间生成的不同内容都保留，返回路径可读回对应报告。
- 原有文件或链接不变，新增文件权限 0600。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
