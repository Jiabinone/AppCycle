# doctor-score-floor-01 · 体检支持最低健康分

[规格](../../specs/doctor-score-floor.md)

`appcycle doctor --min-score N` 在健康分低于 N 时返回失败，仍输出完整报告。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `src/cli_doctor.rs`
  - `src/i18n/cli.rs`
  - `src/i18n/cli_help.rs`

## 验收边界

- 参数错误在扫描前返回，范围提示和帮助中英文一致。
- 输出保持原样，缺省退出码兼容，严格小于阈值才触发分数失败。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
