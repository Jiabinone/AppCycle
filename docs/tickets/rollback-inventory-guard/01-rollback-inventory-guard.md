# rollback-inventory-guard-01 · 应用清单不可用时保护回滚快照

[规格](../../specs/rollback-inventory-guard.md)

当应用清单为空、只有空白标识或还在扫描时，保留快照总数和体积，暂停孤儿判定和批量清理。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav history`
- owned_paths:
  - `crates/appcycle-core/src/rollback/vault.rs`
  - `src/views/rollback_vault_view.rs`

## 验收边界

- 不可用时孤儿数与批量可回收量为零，禁用操作并在执行前复查。
- 恢复有效清单后原有保留策略及大小写匹配不变。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
