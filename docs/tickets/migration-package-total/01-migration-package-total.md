# migration-package-total-01 · 换机档案拒绝溢出的工具链包数

[规格](../../specs/migration-package-total.md)

导入和导出时校验包数总和，预览与迁移手册复用同一求和规则。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav settings`
- owned_paths:
  - `crates/appcycle-core/src/migration/bundle.rs`
  - `crates/appcycle-core/src/migration/bundle/tests_totals.rs`

## 验收边界

- 超限档案在进入预览前返回明确错误，导出也不会写入这种档案。
- 有效总数在预览与手册一致，异常内存数据不回绕。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
