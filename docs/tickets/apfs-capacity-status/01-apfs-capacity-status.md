# apfs-capacity-status-01 · 快照页区分空间未读和真实满盘

[规格](../../specs/apfs-capacity-status.md)

以卷总容量判断可用空间是否可信。快照是否读取成功单独判断，桌面、CLI 和 Markdown 统一显示。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `crates/appcycle-core/src/apfs_snapshots_report.rs`
  - `src/views/apfs_snapshots_view.rs`
  - `src/cli_evolution_ops.rs`
  - `src/cli_evolution_ops/tests.rs`

## 验收边界

- 已有报告时不以其他时刻的读数覆盖真实零。
- 未读与空列表有明确差异，CLI 测试保持原覆盖并补充状态用例。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
