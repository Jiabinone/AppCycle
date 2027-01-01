# clean-target-bytes-01 · 清理预览按实际目标计算预计释放量

[规格](../../specs/clean-target-bytes.md)

分开显示全部命中数量和本次目标数量，预计释放量只汇总限量后的实际目标。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `crates/appcycle-core/src/cleanup/batch.rs`
  - `src/cli_clean.rs`

## 验收边界

- JSON 同时保留全量与本次目标体积，文本及 Markdown 不再用全量预测部分执行。
- 预览条目与执行条目相同，正文不重复提示限量。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
