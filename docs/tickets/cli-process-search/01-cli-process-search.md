# cli-process-search-01 · 终端按名称、PID 和路径查询进程

[规格](../../specs/cli-process-search.md)

为 appcycle ps 增加 --search，先匹配再按现有排序和数量限制输出。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `crates/appcycle-core/src/runtime/report.rs`
  - `src/cli_runtime.rs`
  - `src/cli_runtime_ext.rs`
  - `src/i18n/cli_help.rs`

## 验收边界

- 成员匹配保留整个家族。搜索可与 --orphans、--cpu、--sleep-blockers、--actionable、--limit 的合法组合共同使用。
- 保留原有输出格式和无条件时的行为。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
