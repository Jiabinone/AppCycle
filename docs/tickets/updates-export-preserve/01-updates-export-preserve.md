# updates-export-preserve-01 · 同名更新清单保留每次导出

[规格](../../specs/updates-export-preserve.md)

待更新 JSON 使用原文件名，重名时从 `-2` 起依次顺延。并发导出互不覆盖。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `crates/appcycle-core/src/fs_utils.rs`
  - `crates/appcycle-core/src/updates_report.rs`

## 验收边界

- 已存在的同名文件与链接均不得被替换，后续清单落到不同路径。
- 文件权限仍为 0600，冲突重试有上限，失败时清理临时文件。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
