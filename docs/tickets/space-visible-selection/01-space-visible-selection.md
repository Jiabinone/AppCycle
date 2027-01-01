# space-visible-selection-01 · 空间透视批量清理只处理可见条目

[规格](../../specs/space-visible-selection.md)

用与列表一致的类型筛选和可见上限规划批量操作。切换筛选后作废旧确认，不把隐藏项目带入新的执行清单。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `crates/appcycle-core/src/space_lens/batch_ops.rs`
  - `src/views/space_lens_view.rs`
  - `src/views/space_lens_view/batch_bookmarks.rs`
  - `src/views/space_lens_view/breakdown_ui.rs`

## 验收边界

- 列表、按钮、确认和执行只使用同一份可见清单。
- 切换筛选不会沿用旧确认，执行前重新核对计划与删除方式。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
