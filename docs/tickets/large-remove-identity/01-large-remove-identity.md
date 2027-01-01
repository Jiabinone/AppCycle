# large-remove-identity-01 · 大文件移除前核对扫描时的磁盘身份

[规格](../../specs/large-remove-identity.md)

桌面扫描时保留独立的文件身份记录，移除前将目标及其规范路径与扫描结果核对，遇到替换或身份缺失时跳过。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `crates/appcycle-core/src/large_files.rs`
  - `crates/appcycle-core/src/large_files/removal.rs`
  - `src/views/large_files_view.rs`
  - `src/views/roadmap_state.rs`

## 验收边界

- 桌面移除使用对应扫描的身份记录，不能针对后来替换的等长文件执行。
- 过期、缺失或非常规文件均先拒绝，原目录和图库保护保持有效。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
