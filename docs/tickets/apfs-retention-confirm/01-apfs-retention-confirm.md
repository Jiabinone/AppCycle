# apfs-retention-confirm-01 · 快照保留策略确认锁定原清单

[规格](../../specs/apfs-retention-confirm.md)

将裁剪确认绑定到具体策略、保留和移除清单，执行前重查计划，有变化时撤销并提示重新核对。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `src/views/apfs_snapshots_view.rs`
  - `src/views/apfs_snapshots_view/retention_ui.rs`

## 验收边界

- 切换策略或清单变动时旧确认失效，读取失败不会进入裁剪。
- 原始展示和实际校验复用相同的保留策略，测试不调用系统快照工具。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
