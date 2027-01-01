# cli-rollback-list-01 · 按应用查询回滚快照并导出版本清单

[规格](../../specs/cli-rollback-list.md)

`appcycle rollbacks` 支持 `--app` 精确匹配名称或 Bundle ID、`--latest` 每个应用只保留最新一条结果，以及 `--markdown` 清单。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `src/cli.rs`
  - `src/i18n/cli_help.rs`
  - `crates/appcycle-core/src/rollback.rs`
  - `crates/appcycle-core/src/rollback/vault.rs`

## 验收边界

- 有效快照按目标筛选，空标识记录不得互相吞并。
- 文本、JSON、Markdown 使用同一结果集，终端处理管道关闭。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
