# cli-extensions-query-01 · 终端按宿主和状态筛选系统扩展

[规格](../../specs/cli-extensions-query.md)

为 `appcycle extensions` 增加 `--search`、`--orphans` 和 `--markdown`。支持桌面端的语义搜索，保留已有 JSON 结构。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `src/cli.rs`
  - `src/cli_extensions.rs`
  - `src/i18n/cli_help.rs`

## 验收边界

- JSON 和 Markdown 按筛选结果完整输出，文本预览指出截断。
- 保留无筛选默认行为，未知参数失败，终端输出净化控制字符。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
