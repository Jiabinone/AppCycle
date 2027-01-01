# cli-space-top-01 · 空间透视支持终端大文件排行和报告

[规格](../../specs/cli-space-top.md)

`appcycle space [PATH] --top-files N` 查询目录树内占用最大的文件，原目录模式和排行模式均支持文本、JSON、Markdown。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `src/cli.rs`
  - `src/cli_space.rs`
  - `src/i18n/cli_help.rs`
  - `crates/appcycle-core/src/space_lens/breakdown.rs`

## 验收边界

- 路径至多一个，排行限量、冲突与路径错误在输出前处理。
- 保留默认目录 JSON 合同，排行单独输出文件数组。命令行复用安全管道输出。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
