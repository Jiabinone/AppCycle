# Ticket: uninstall-modal-residual-picker-and-backup-01

## 目标
实现 `docs/specs/uninstall-modal-residual-picker-and-backup.md`：升级单应用卸载确认弹窗，支持残留分类预设快选、残留明细逐条勾选（自动锁定共享目录）以及卸载前一键备份用户配置至重置备份保险箱。

## 允许修改的文件（owned_paths）
- `crates/appcycle-core/src/residuals.rs`（仅新增 `pub mod uninstall_plan;`）
- `crates/appcycle-core/src/residuals/uninstall_plan.rs`（新建）
- `src/views/uninstall_modal.rs`
- `src/views/uninstall_modal/residual_picker.rs`（新建）

## 实施步骤
1. **Core 层实现 (`crates/appcycle-core/src/residuals/uninstall_plan.rs`)**
   - 在 `crates/appcycle-core/src/residuals.rs` 顶部暴露 `pub mod uninstall_plan;`。
   - 定义 `UninstallResidualPreset`、`UninstallResidualSummary` 与 `UninstallBackupOutcome`。
   - 实现 `summarize_uninstall_residuals`、`apply_uninstall_preset`、`collect_backupable_config_paths`（基于 `crate::residuals::reset::classify_residual_category` 判断 `Preferences | AppSupport`）。
   - 实现 `backup_config_before_uninstall`，直接调用 `crate::residuals::reset::backup_residuals_before_reset` 完成安全备份（检查 `reset.rs` 实际函数签名与返回类型，确保无缝复用，不修改 `reset.rs`）。
   - 在 `#[cfg(test)] mod tests` 编写全面单元测试，覆盖三档预设切换、共享路径锁定、空残留与备份路径过滤。
2. **UI 子模块 (`src/views/uninstall_modal/residual_picker.rs`)**
   - 维护模块内 `thread_local!` 轻量状态（`backup_before_uninstall: bool`、`active_preset: Option<UninstallResidualPreset>`），提供 `reset_uninstall_modal_extra_state()` 供打开/关闭/完成弹窗时清理。
   - 渲染预设胶囊行（全清 / 保留配置 / 仅删本体）、紧凑可滚动残留明细列表（最大高度 `180px`，含分类徽标、单行截断路径、体积与共享锁定标识）以及「卸载前备份用户配置到保险箱」复选框。
   - 提供实时总释放体积计算辅助函数并附单元测试；所有可见文案完整对齐中英文（`pick_for`）。
3. **主弹窗接线 (`src/views/uninstall_modal.rs`)**
   - 挂载 `#[path = "uninstall_modal/residual_picker.rs"] mod residual_picker;`。
   - 在 `render_modal` 中将弹窗宽调为 `520px`，接入残留选择器与备份开关，并动态计算并显示当前总释放空间（本体 + 已选非共享残留 + 已选关联应用）。
   - 在 `confirm_uninstall` 中，若用户勾选了备份，先对目标应用执行 `backup_config_before_uninstall`；若失败则中止卸载并弹 Toast 报错（保留弹窗或安全退出不删文件）；若成功则继续卸载并在 Toast 与历史详情中体现备份结果。
   - 在取消按钮与遮罩关闭回调中调用 `residual_picker::reset_uninstall_modal_extra_state()`。

## 验收与自检命令
- `./scripts/verify_guards.sh`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core residuals::uninstall_plan`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle uninstall_modal`
