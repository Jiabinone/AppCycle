# migration-import-session-01 · 换机导入按窗口隔离档案和待安装清单

[规格](../../specs/migration-import-session.md)

将两种导入放入窗口内的同一请求流程，新请求开始即撤销旧清单，关闭或返回时丢弃过期回调。

- blocked_by: []
- is_cleanup: true
- touches_ui: true
- nav: `--nav settings`
- owned_paths:
  - `src/views/migration_actions.rs`
  - `src/views/migration_bundle.rs`
  - `src/views/migration_modal.rs`
  - `src/views/roadmap_state.rs`

## 验收边界

- 同一时刻仅一个导入请求，新文件失败后无旧操作入口。
- 关闭、重开或切换文件不会让旧选择或回调生效，忙碌时保护当前请求。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
