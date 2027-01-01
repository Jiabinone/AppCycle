# apfs-clock-guard-01 · 时钟回拨时保留可用的 APFS 快照

[规格](../../specs/apfs-clock-guard.md)

未来快照暂不裁剪，也不占最近 N 份的名额。按时长保留时，额外保护最近一份不晚于当前的快照。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `crates/appcycle-core/src/apfs_snapshots/retention.rs`
  - `crates/appcycle-core/src/apfs_snapshots.rs`
  - `src/cli_evolution_ops.rs`

## 验收边界

- 两种策略均不删除未来快照或最后一份当前历史备份。
- 总数、删除范围与保留列表一致。无未来快照时原有结果不变。
- 快照日期晚于本机时间时显示明确提示，恰好相等仍按最近一小时显示。
- 测试代码仅静态核对，交付与实机验收状态见[演化账本](../../evolution-ledger.md)。
