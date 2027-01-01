# purge-source-activity-01 · 项目清理识别未暂存的源码活动

[规格](../../specs/purge-source-activity.md)

计算项目闲置天数时计入常用源码目录内的普通文件及根目录代码文件。探测不完整时保守处理。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `crates/appcycle-core/src/project_purge.rs`
  - `crates/appcycle-core/src/project_purge/activity.rs`

## 验收边界

- 有近期活动的项目不能通过较长闲置阈值，也不会自动勾选。
- 未知活动按零天处理，路径探测有界，现有生态识别和清理校验保持不变。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
