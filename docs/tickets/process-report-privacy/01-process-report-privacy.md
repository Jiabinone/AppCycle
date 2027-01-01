# process-report-privacy-01 · 复制进程详情时隐藏含敏感参数的命令

[规格](../../specs/process-report-privacy.md)

进程 Markdown 报告识别到常见敏感参数时省略整条命令，并用中英文说明。原始详情与用户主动复制完整命令的入口保留。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `crates/appcycle-core/src/runtime/inspector.rs`

## 验收边界

- 命中时不在报告中输出命令或其任何参数值，其他诊断字段保留。
- 普通命令的报告和原始采样仍可用。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
