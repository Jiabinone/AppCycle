# Spec: 卸载确认弹窗残留精细勾选与卸载前配置一键备份

## 1. 背景与痛点
当前单应用卸载确认弹窗（`src/views/uninstall_modal.rs`）仅展示汇总文案（应用本体体积 + 残留数量与总体积），存在三大高频痛点：
1. **盲删风险**：用户无法在确认卸载前直观查看具体残留文件路径、分类（偏好设置 / 应用数据 / 缓存 / 日志 / 状态）及共享保护状态；
2. **缺少保留配置能力**：重度用户在重装或临时卸载 IDE、终端、效率工具时，常希望“卸载应用本体与缓存，但保留 Preferences / Application Support 配置”，目前只能切回详情页逐条反选；
3. **缺少卸载前配置保险**：AppCycle 已具备 `residuals::reset::backup_residuals_before_reset` 与 `History → 回滚快照 → 重置配置备份` 一键还原能力，但卸载流程尚未打通卸载前配置备份。

## 2. 产品目标与核心能力
### 2.1 Core 领域层（`crates/appcycle-core/src/residuals/uninstall_plan.rs`）
在 `crates/appcycle-core/src/residuals.rs` 中新增 `pub mod uninstall_plan;`（不触碰 `lib.rs`）：
- `UninstallResidualPreset` 枚举：
  - `CleanAll`（清理全部非共享残留）
  - `KeepConfig`（保留 Preferences / AppSupport，仅勾选 Caches / Logs / State）
  - `AppOnly`（仅卸载 .app 本体，取消所有残留勾选）
- `UninstallResidualSummary` 结构体：
  - `selected_count: usize`、`selected_bytes: u64`
  - `shared_skipped_count: usize`
  - `backupable_config_count: usize`、`backupable_config_bytes: u64`（统计已勾选且非共享、且属于 `ResetCategory::Preferences | ResetCategory::AppSupport` 的残留项）
- 核心纯函数与安全执行桥接：
  - `summarize_uninstall_residuals(residuals: &[ResidualFile], shared_paths: &HashSet<String>) -> UninstallResidualSummary`
  - `apply_uninstall_preset(residuals: &mut [ResidualFile], shared_paths: &HashSet<String>, preset: UninstallResidualPreset)`：共享残留始终保持 `selected = false`；
  - `collect_backupable_config_paths(residuals: &[ResidualFile], shared_paths: &HashSet<String>) -> Vec<(ResetCategory, String, u64)>`
  - `backup_config_before_uninstall(app_name: &str, bundle_id: &str, residuals: &[ResidualFile], shared_paths: &HashSet<String>) -> Result<Option<ResetBackupRecord>, String>`：当存在可备份配置项时，直接复用 `crate::residuals::reset::backup_residuals_before_reset` 写入默认备份保险箱目录（`~/.appcycle/reset-backups/`），让用户可在 `History → 回滚快照 → 重置配置备份` 中一键还原；无可备份项时返回 `Ok(None)`。

### 2.2 Desktop UI 层（`src/views/uninstall_modal.rs` + `src/views/uninstall_modal/residual_picker.rs`）
- 弹窗宽度扩展至 `520px`（适配窄屏与长路径截断），不破坏现有遮罩关闭与关联应用勾选逻辑；
- 新增「残留处理预设」三枚紧凑胶囊：`全部清理 / Clean All`、`保留配置 / Keep Config`、`仅删本体 / App Only`，点击实时更新对应 `AppEntry.residuals` 勾选态并重新计算总释放体积；
- 新增紧凑可滚动残留明细列表（最大高度 `180px`）：
  - 每行显示复选框、分类短徽标（配置 / 数据 / 缓存 / 日志 / 状态）、缩写路径（`shorten_home` 单行截断）与体积；
  - 若路径被同机其他未卸载应用共享，自动锁定为不可勾选并显示「共享保留 / Shared」徽标，防止误删同系应用共享数据；
- 新增「卸载前备份用户配置到保险箱 / Backup config before uninstall」复选框（使用模块内轻量状态，打开新弹窗或取消/完成卸载时自动重置为 `false`）：
  - 仅在 `summary.backupable_config_count > 0` 时可勾选，并显示待备份条目数与体积；
- `confirm_uninstall` 安全闭环：
  - 若用户勾选了卸载前配置备份，先调用 `backup_config_before_uninstall`；
  - **强安全策略**：若备份返回 `Err`，立即中止卸载流程并通过 Toast 明确告知失败原因，绝不静默丢弃用户配置；
  - 若备份成功，继续卸载并在 Toast 与 `HistoryKind::Uninstall` 详情中标明已备份至配置保险箱。

## 3. 技术与安全红线
- 零新增外部 crate；严禁修改 `crates/appcycle-core/src/lib.rs` 或 `src/i18n/modals.rs`（新增双语文案使用 `crate::i18n::pick_for` 内聚在 `residual_picker.rs`）；
- 所有 Rust 文件严格 `<= 800` 行；生产代码零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`；
- 卸载前备份必须复用现有 `residuals::reset::backup_residuals_before_reset` 的安全路径校验、大小上限与原子写入机制。

## 4. 验收标准
- 核心单测覆盖：`summarize_uninstall_residuals`、`apply_uninstall_preset`（三种预设与共享路径锁定）、`collect_backupable_config_paths` 及临时目录下的配置备份闭环；
- UI 单测覆盖：总释放空间动态重算（本体 + 已勾选非共享残留 + 已勾选关联应用）与弹窗状态重置；
- 中英文深浅色排版整洁，按钮与徽标无折行溢出；通过 `./scripts/verify_guards.sh`、`cargo clippy` 与相关单元测试。
