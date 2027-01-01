# large-hardlink-report-01 · 大文件目录和导出按选区核算硬链接

[规格](../../specs/large-hardlink-report.md)

沿用本轮扫描的文件身份，按当前可见选区统计一次磁盘占用。每个名称仍保留各自的路径、大小和目录筛选入口。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `crates/appcycle-core/src/large_files/removal.rs`
  - `crates/appcycle-core/src/large_files/report.rs`
  - `src/views/large_files_view.rs`
  - `src/views/large_files_view/actions.rs`

## 验收边界

- 硬链接计入总占用一次，单独筛选到任一别名仍完整计量。
- CLI 和桌面导出保留所有显示路径，不序列化设备号或文件号。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
