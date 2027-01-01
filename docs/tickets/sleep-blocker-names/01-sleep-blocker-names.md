# sleep-blocker-names-01 · 保留带括号的休眠阻止进程

[规格](../../specs/sleep-blocker-names.md)

在解析电源断言时识别完整的进程名与断言编号边界，保留多语言名称和原因内容。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav runtime`
- owned_paths:
  - `crates/appcycle-core/src/runtime/sleep_blockers.rs`
  - `src/views/runtime_page/sleep_blockers.rs`
  - `src/cli_runtime_ext.rs`

## 验收边界

- 带方括号的合法名称完整保留，可按名称检索。
- 无效行被跳过，详情、发起方与原因归属正确。
- 摘要、筛选、行标签和报告一致使用阻止息屏，详情按当前语言标注。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
