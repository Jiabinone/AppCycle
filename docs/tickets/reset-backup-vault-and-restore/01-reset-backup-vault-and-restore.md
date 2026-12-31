# Ticket: reset-backup-vault-and-restore-01

## 目标
补齐应用重置前配置备份（`reset-backups/*/manifest.json`）的回滚闭环：在 Core 层实现安全的重置备份枚举、原子还原与删除引擎，并在 `History -> 回滚快照` 内新增「重置配置备份」保险箱视角。

## 规格引用
- `docs/specs/reset-backup-vault-and-restore.md`

## 允许修改的文件（owned_paths）
- `crates/appcycle-core/src/residuals.rs`
- `crates/appcycle-core/src/residuals/backup_vault.rs`（新建）
- `src/views/rollback_vault_view.rs`
- `src/views/rollback_vault_view/reset_backups.rs`（新建）
- `docs/specs/reset-backup-vault-and-restore.md`
- `docs/tickets/reset-backup-vault-and-restore/01-reset-backup-vault-and-restore.md`

> 严禁修改 `crates/appcycle-core/src/residuals/reset.rs`（已 799 行）、`src/views/mod.rs`、`src/views/roadmap_state.rs`、`src/views/roadmap_confirm.rs` 或其他非 owned_paths 文件。

## 实施步骤
1. **Core 层实现 (`crates/appcycle-core/src/residuals/backup_vault.rs`)**
   - 复用 `crate::residuals::reset::{ResetBackupManifest, ResetBackupManifestItem, ResetCategory}`。
   - 实现 `ResetBackupSnapshot`、`ResetBackupVaultSummary`、`ResetRestoreReport`、`reset_backups_root_dir`、`list_reset_backups`、`list_reset_backups_in`、`summarize_reset_backup_vault`、`restore_reset_backup`、`delete_reset_backup`、`delete_reset_backup_in`。
   - 严格实施防符号链接跟随、防 `..` 路径穿越与 `is_safe_residual_target` 目标校验。
   - 补充覆盖文件/目录还原、越权拒绝、损坏 manifest 跳过与删除的完整单元测试。
2. **Core 层导出 (`crates/appcycle-core/src/residuals.rs`)**
   - 添加 `pub mod backup_vault;`（仅 +1 行）。
3. **UI 子模块 (`src/views/rollback_vault_view/reset_backups.rs`)**
   - 使用 `thread_local! RefCell` 管理保险箱子视角（`AppRollbacks` / `ResetBackups`）、备份列表、加载/忙碌状态与内联确认条（`pending_restore` / `pending_delete`）。
   - 实现顶部双保险箱分段切换栏、KPI 汇总卡、工具栏（刷新/打开目录）、内联二次确认条、备份列表卡片（定位/还原配置/删除）与异步动作（联动 History、Toast 与释放空间统计）。
   - 编写辅助函数单元测试。
4. **UI 最小接线 (`src/views/rollback_vault_view.rs`)**
   - 声明 `#[path = "rollback_vault_view/reset_backups.rs"] mod reset_backups;`。
   - 在 `render_rollback_vault_view` 顶部渲染双保险箱分段切换栏，并在处于 `ResetBackups` 模式时委托渲染 `self.render_reset_backups_vault_body(cx)`，确保 `rollback_vault_view.rs` 保持 `<= 765` 行。
5. **验收门禁**
   - 执行 `./scripts/verify_guards.sh`
   - 执行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`
   - 执行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
   - 执行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core residuals`
   - 执行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle`
