# settings-file-purpose-01 · 导入导出配置时显示正确文件用途

[规格](../../specs/settings-file-purpose.md)

配置导入与备份显示专用双语提示，三个 JSON 入口复用有类型限制的选择器。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav settings`
- owned_paths:
  - `crates/appcycle-core/src/discover.rs`
  - `crates/appcycle-core/src/discover/json_picker.rs`
  - `src/views/settings_profile.rs`

## 验收边界

- 导入和导出配置均不再显示自定义源提示。
- 保留 JSON 文件过滤与原生取消路径，配置、默认应用和自定义源之间不混用提示。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
