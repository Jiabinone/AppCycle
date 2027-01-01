# large-duplicates-scope-01 · 重复文件勾选和释放量遵守当前筛选

[规格](../../specs/large-duplicates-scope.md)

重复摘要、勾选和复制以当前可见的冗余副本为准。每组保留路径继续使用全量比对的结果。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `crates/appcycle-core/src/large_files/duplicates.rs`
  - `src/views/large_files_view.rs`
  - `src/views/large_files_view/duplicates.rs`
  - `src/views/large_files_view/actions.rs`

## 验收边界

- 横幅的组数、副本数和体积与当前可勾选范围一致。
- 复制报告保留参照路径，隐藏副本不作为可释放目标。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
