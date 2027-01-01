# cli-history-01 · 终端按操作与释放空间查询历史

[规格](../../specs/cli-history.md)

增加只读 `appcycle history`，支持 `--kind`、`--reclaimed`、`--limit` 和互斥的 JSON、Markdown 输出。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `src/cli.rs`
  - `src/cli_history.rs`
  - `src/i18n/cli_help.rs`
  - `crates/appcycle-core/src/history.rs`

## 验收边界

- 文本、JSON 与 Markdown 采用同一结果集，双语帮助列明选项。
- 读取错误与参数错误非零退出。普通文件缺失按空历史处理。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
