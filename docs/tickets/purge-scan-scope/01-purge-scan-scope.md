# purge-scan-scope-01 · 项目清理只展示当前目录和闲置阈值的扫描结果

[规格](../../specs/purge-scan-scope.md)

扫描时冻结根目录和天数，条件变化后收起旧列表，等待当前扫描结束再按最新范围重扫。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `src/views/purge_view.rs`
  - `src/views/purge_view/scan.rs`
  - `src/views/purge_view/extra.rs`

## 验收边界

- 扫描进行时无旧列表可清理或导出，过期结果不会发布。
- 新范围扫描可正常完成，现有类型筛选继续按新列表核对。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
