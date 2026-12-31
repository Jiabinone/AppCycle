# Ticket: 回滚保险箱中心（History -> 回滚快照）与过期快照批量清理

## 目标
端到端交付 `docs/specs/rollback-vault-center-and-prune.md` 规格，让用户能在「操作记录与趋势 -> 回滚快照」中全局查看、恢复并批量清理全机 APFS 更新回滚快照。

## 严格范围（owned_paths）
- `crates/appcycle-core/src/rollback.rs`（仅增加子模块声明与重导出，确保 ≤ 770 行）
- `crates/appcycle-core/src/rollback/vault.rs`（新建）
- `src/views/mod.rs`
- `src/views/roadmap_state.rs`
- `src/views/roadmap_confirm.rs`
- `src/views/history_page.rs`
- `src/views/rollback_vault_view.rs`（新建）

## 实施清单
1. **核心领域层**：新建 `crates/appcycle-core/src/rollback/vault.rs`，实现 `RollbackVaultSummary`、`RollbackPruneReport`、`is_orphan_rollback`、`select_prunable_rollbacks`、`summarize_rollback_vault`、`prune_rollback_snapshots` 与单元测试；在 `rollback.rs` 声明并重导出。
2. **状态与二次确认**：在 `src/views/roadmap_state.rs` 增加 `HistorySubTab::Rollbacks`、`RollbackVaultUiState` 及 `PendingRoadmapConfirm::{PruneRollbacks, RestoreRollbackVault}`；在 `src/views/roadmap_confirm.rs` 接入确认弹窗与回调。
3. **UI 与异步动作**：新建 `src/views/rollback_vault_view.rs` 实现异步加载、单条恢复、单条删除、批量清理冗余快照与紧凑卡片列表渲染；在 `src/views/history_page.rs` 接入第 3 个子标签页与视图分发，在 `src/views/mod.rs` 注册模块。
4. **双语与主题对齐**：所有文案通过 `pick_for(loc, ...)` 完整覆盖简中与英文，按钮统一 `whitespace_nowrap` 与 `Palette` 深浅色令牌。

## 验收标准
- `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core rollback` 及 `--bin appcycle` 单测全部通过；
- `./scripts/verify_guards.sh` 通过（无超 800 行文件，生产代码无 `.unwrap()`/`.expect()`/`panic!()`）；
- 合入主仓后可通过 `--nav history`（中英文、深浅色）验证「回滚快照」标签页渲染无溢出截断。
