# migration-source-snapshot-01 · 换机档案保护未读取或已变更的软件源

[规格](../../specs/migration-source-snapshot.md)

导出前要求软件源可读。预览时保存当前配置版本，提交合并时拒绝过期内容。单项不可用时保留其他迁移预览。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav settings`
- owned_paths:
  - `crates/appcycle-core/src/migration/bundle.rs`
  - `crates/appcycle-core/src/migration/bundle/tests.rs`
  - `crates/appcycle-core/src/discover/source_store.rs`
  - `src/views/migration_bundle.rs`

## 验收边界

- 不以空列表替代不可读软件源导出，旧目标和新配置原样保留。
- 预览后发生变更拒绝写入，合并成功后不再重复提交。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
