# startup-selection-identity-01 · 启动项重扫后保持选中目标一致

[规格](../../specs/startup-selection-identity.md)

以配置路径与原始服务标签共同识别选项。确认时保存具体目标，执行前复核，目标变化时要求重新选择。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav startup`
- owned_paths:
  - `src/views/roadmap_state.rs`
  - `src/views/roadmap_confirm.rs`
  - `src/views/startup_page.rs`
  - `src/i18n/startup.rs`

## 验收边界

- 勾选和成功回写不再只依赖数字编号。
- 批量移除数量和系统项数量来自实选目标，确认后不能扩大范围。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
