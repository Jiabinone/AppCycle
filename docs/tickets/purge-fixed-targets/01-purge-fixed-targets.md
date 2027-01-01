# purge-fixed-targets-01 · 项目清理确认锁定路径和移除方式

[规格](../../specs/purge-fixed-targets.md)

将清理弹窗绑定到本次选中的目录清单和移除方式，变化后要求重新确认。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `src/views/purge_view.rs`
  - `src/views/roadmap_state.rs`
  - `src/views/roadmap_confirm.rs`
  - `src/i18n/startup.rs`

## 验收边界

- 快照与选中项目不一致、确认已关闭或移除方式改变时不执行。
- 确认提示与执行清单一致，恢复自动目录时提供双语反馈。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
