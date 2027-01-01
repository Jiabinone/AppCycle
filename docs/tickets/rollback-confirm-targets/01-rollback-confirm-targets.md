# rollback-confirm-targets-01 · 批量清理只处理已确认的快照集合

[规格](../../specs/rollback-confirm-targets.md)

确认时锁定完整目标清单，并在提交和后台执行前复核。清单变化时保留文件并提示用户重新确认。

- blocked_by: []
- is_cleanup: true
- touches_ui: true
- nav: `--nav history`
- owned_paths:
  - `src/views/rollback_vault_view.rs`
  - `src/views/roadmap_state.rs`
  - `src/views/roadmap_confirm.rs`
  - `src/i18n/startup.rs`

## 验收边界

- 旧请求不能用于不同目标，空清单或扫描中继续拦截。
- 变化时不增加已释放容量、不写成功历史，提示中英文一致。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
