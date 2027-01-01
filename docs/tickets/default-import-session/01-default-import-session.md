# default-import-session-01 · 重新导入默认应用时撤销旧方案

[规格](../../specs/default-import-session.md)

默认应用方案导入一次只允许一个请求，读取新文件期间不允许应用旧方案，失败、取消和完成时保持预览归属清晰。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav settings`
- owned_paths:
  - `src/views/default_apps_view/plan_import_ui.rs`
  - `src/views/default_apps_view.rs`
  - `crates/appcycle-core/src/discover.rs`

## 验收边界

- 读取期间不应用、不并发导入；失败或取消不展示旧计划。
- 提示和默认应用语义一致，旧确认不能应用变化后的目标。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
