# frozen-journal-read-01 · 冻结恢复只读取可信的本地记录

[规格](../../specs/frozen-journal-read.md)

限制冻结恢复记录的读取范围，拒绝链接、特殊文件、异常身份与超长输入，结束时只清除实际读取的未变记录。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `crates/appcycle-core/src/runtime_control.rs`
  - `crates/appcycle-core/src/runtime_control/journal.rs`

## 验收边界

- 链接、过大或身份不符的恢复文件不会被消费或移除。
- 读取有固定上限，原有合法记录可读且不重复处理同一身份。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
