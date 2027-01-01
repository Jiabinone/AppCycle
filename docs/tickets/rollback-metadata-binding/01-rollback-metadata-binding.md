# rollback-metadata-binding-01 · 将回滚记录绑定到所属快照目录

[规格](../../specs/rollback-metadata-binding.md)

扫描时核对快照编号、应用标识、所在目录和包路径，拒绝引用其他快照的记录。执行前按同一边界复核。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav history`
- owned_paths:
  - `crates/appcycle-core/src/rollback.rs`
  - `crates/appcycle-core/src/rollback/binding.rs`

## 验收边界

- 加载和操作入口共用目录归属校验，错误记录不参与清理。
- 相同应用不同快照及不同应用间的错误引用均被拦截，保留正常路径。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
