# runtime-executable-recheck-01 · 进程操作前复核原始可执行路径

[规格](../../specs/runtime-executable-recheck.md)

在现有进程保护和启动时间检查之外，已有可执行路径与当前路径不一致时拒绝操作。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav runtime`
- owned_paths:
  - `crates/appcycle-core/src/proc_ffi.rs`
  - `crates/appcycle-core/src/proc_protect.rs`
  - `crates/appcycle-core/src/runtime_control.rs`

## 验收边界

- 已知原路径与当前程序不符时先拒绝，无法核验时使用已有双语错误。
- 保留本机系统保护与恢复流程，测试仅比对字符串和时间。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
