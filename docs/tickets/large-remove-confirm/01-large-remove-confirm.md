# large-remove-confirm-01 · 大文件移除确认锁定可见文件与移除方式

[规格](../../specs/large-remove-confirm.md)

冻结确认时的可见路径、大小、根目录和废纸篓选项，变更或重新打开时不再沿用原确认。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `src/views/large_files_view.rs`
  - `src/views/roadmap_state.rs`
  - `src/views/roadmap_confirm.rs`
  - `src/i18n/startup.rs`

## 验收边界

- 原请求仅在可见路径、大小、根目录和移除方式均一致时生效。
- 取消后过期的回调不能关闭或执行其他请求，重新扫描时清除本次确认。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
