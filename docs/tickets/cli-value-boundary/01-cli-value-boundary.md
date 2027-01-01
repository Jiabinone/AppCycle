# cli-value-boundary-01 · 阻止缺失参数值误触发执行选项

[规格](../../specs/cli-value-boundary.md)

统一拒绝形如 `--dir --apply` 和 `--app --yes` 的含混输入。以双连字符开头的字面值可用等号明确传入。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `src/cli.rs`
  - `src/cli_purge.rs`
  - `src/cli_slim.rs`

## 验收边界

- 独立取值不得吞掉下一枚长选项。
- 等号形式只提供值，不能额外打开执行或确认开关。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
