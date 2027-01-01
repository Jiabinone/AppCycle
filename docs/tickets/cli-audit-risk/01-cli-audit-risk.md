# cli-audit-risk-01 · 终端审计支持按风险级别设置退出状态

[规格](../../specs/cli-audit-risk.md)

为 appcycle audit 增加 --fail-on high 或 attention。按命令行要求纳入系统应用，完整输出报告后再按阈值返回状态。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `src/cli_evolution.rs`
  - `src/i18n/cli_help.rs`
  - `crates/appcycle-core/src/security_audit.rs`

## 验收边界

- 默认审计与仅查副本模式保持兼容，非法阈值、重复项和选项冲突在扫描前拒绝。
- 文本与 JSON 对同一份报告给出相同风险退出结果。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
