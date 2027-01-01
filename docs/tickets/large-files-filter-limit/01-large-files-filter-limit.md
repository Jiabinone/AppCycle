# large-files-filter-limit-01 · 大文件按类型和陈旧天数筛选后再截断

[规格](../../specs/large-files-filter-limit.md)

CLI 把种类和闲置天数条件提前到候选收集阶段，只对命中项进行排行和截断。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `crates/appcycle-core/src/large_files.rs`
  - `crates/appcycle-core/src/large_files/filter.rs`
  - `src/cli_evolution_ops.rs`

## 验收边界

- 类型与天数过滤在 limit 之前，结果总量与截断状态对应匹配候选。
- 保持原有非筛选入口、重复比较上限和自定义目录保护。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
