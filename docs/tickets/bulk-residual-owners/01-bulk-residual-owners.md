# bulk-residual-owners-01 · 批量卸载部分失败时保留仍被使用的残留

[规格](../../specs/bulk-residual-owners.md)

记录每条独享残留关联的全部待卸载应用，等应用本体结果齐全后再处理全部关联方均成功的路径。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav apps`
- owned_paths:
  - `crates/appcycle-core/src/batch_uninstall.rs`
  - `crates/appcycle-core/src/batch_uninstall_tests.rs`
  - `crates/appcycle-core/src/batch_uninstall/residuals.rs`
  - `src/views/apps_page/bulk_ops.rs`

## 验收边界

- 共享数据只在所有选中引用方成功移除后才允许清理，失败方的独享残留保留。
- 实际删除与汇总保持去重，关联变化会使旧计划失效。
- 批量预览按关联资料标注，涉及多款应用时明确共享路径的清理条件。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
