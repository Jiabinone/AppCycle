# history-write-preserve-01 · 历史读取异常时保留原记录文件

[规格](../../specs/history-write-preserve.md)

复用历史的安全读取边界，在保存或裁剪前保护不可读、超限及损坏的旧文件，避免生成后续无法读回的记录。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav history`
- owned_paths:
  - `crates/appcycle-core/src/history.rs`
  - `crates/appcycle-core/src/history/query.rs`
  - `src/app_view.rs`
  - `crates/appcycle-core/src/history/persistence.rs`

## 验收边界

- 读取异常不会被空列表覆盖，新写入的历史符合读取上限。
- 失败时保留原文件和内存记录，正常裁剪与保存流程不改变。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
