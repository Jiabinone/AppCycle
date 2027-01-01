# ports-release-scope-01 · 单端口释放遵守暴露面筛选

[规格](../../specs/ports-release-scope.md)

让单端口预览和释放共用端口号与暴露面交集。按进程身份去重，筛选落空时不发送信号。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `src/cli_runtime_ext.rs`

## 验收边界

- 普通列表保留所有匹配的监听记录，两个释放选项均应用相同筛选。
- 未命中时输出与筛选条件相符，原有退出码与结果字段不变。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
