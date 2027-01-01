# ports-batch-identity-01 · 批量释放前复核监听进程清单

[规格](../../specs/ports-batch-identity.md)

把安全目标与不可验证目标分开。预览只统计可核验的进程，二次确认锁定进程身份和端口，命令行跳过无效目标时返回失败。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav runtime`
- owned_paths:
  - `crates/appcycle-core/src/runtime/ports_exposure.rs`
  - `src/cli_runtime_ext.rs`
  - `src/cli_runtime_ext/tests.rs`
  - `src/views/runtime_ports_extra.rs`

## 验收边界

- 数量、预览和执行只接受相同的可靠身份，已有单端口筛选继续生效。
- 确认对象变化后旧确认失效。非保护目标身份无效时输出跳过记录和非零状态。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
