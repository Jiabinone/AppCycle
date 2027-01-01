# cli-defaults-query-01 · 终端查询指定类型的默认应用和候选项

[规格](../../specs/cli-defaults-query.md)

`appcycle defaults --query TARGET` 只读查询文件扩展名、UTI 或 URL 协议，并列出默认处理程序和已注册候选。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `src/cli.rs`
  - `src/cli_defaults.rs`
  - `src/i18n/cli_help.rs`

## 验收边界

- 查询仅输出已归一化的目标，文本净化动态字段并处理管道提前关闭。
- 重复或缺失查询参数、意外位置参数与写入请求均失败。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
