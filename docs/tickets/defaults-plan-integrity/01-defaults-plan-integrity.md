# defaults-plan-integrity-01 · 导入默认应用方案前检查条目完整性

[规格](../../specs/defaults-plan-integrity.md)

在读取方案文件时拒绝条目数量不符及重复标识，提示用户重新检查方案。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav settings`
- owned_paths:
  - `crates/appcycle-core/src/default_apps/plan_import.rs`

## 验收边界

- 无效方案在生成预览前返回错误，文案中英文对齐。
- 完整方案仍能读取，原有规划器直接输入去重测试保留。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
