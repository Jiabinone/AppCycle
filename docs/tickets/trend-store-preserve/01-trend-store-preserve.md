# trend-store-preserve-01 · 空间趋势写入前保护异常基线文件

[规格](../../specs/trend-store-preserve.md)

记录前区分文件缺失与读取失败，拒绝覆盖异常数据。终端趋势对比也向调用方报告读取失败。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `crates/appcycle-core/src/storage_trend.rs`
  - `src/cli_evolution.rs`

## 验收边界

- 读取失败不再进入追加或替换，既有文件字节不变。
- CLI 异常非零退出，正常无基线 JSON 保持兼容，双语提示对齐。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
