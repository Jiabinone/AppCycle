# migration-roundtrip-01 · 换机档案导出前检查能否完整读回

[规格](../../specs/migration-roundtrip.md)

导出前应用与导入一致的文件大小限制，并让换机档案与单独方案共用默认应用条目一致性检查。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav settings`
- owned_paths:
  - `crates/appcycle-core/src/migration/bundle.rs`
  - `crates/appcycle-core/src/default_apps/plan_import.rs`

## 验收边界

- 单独方案与换机档案检查一致，完整零条方案在档案内合法。
- 超限拒绝发生在原子替换以前，保留已有文件。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
