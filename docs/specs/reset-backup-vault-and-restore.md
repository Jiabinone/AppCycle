# App Reset Backup Vault & Safe Atomic Restore

## 1. 背景与用户痛点
AppCycle 已支持「应用精准分类重置与重置前配置一键备份」（将选中的 Preferences / Application Support / Containers 等备份到 `~/Library/Application Support/AppCycle/reset-backups/<bundle_id>-<ts>/manifest.json`）。但目前该备份目录是“只写不可见”的：用户在重置应用后若发现丢失关键配置、授权或窗口状态，应用内**没有任何入口可以浏览、还原或清理这些配置备份**。

本特性在 `History -> 回滚快照` 内将保险箱升级为「双保险箱」：除现有的「应用版本快照（APFS Rollbacks）」外，新增「重置配置备份（Reset Config Backups）」视角，完整闭环“重置前备份 → 保险箱检视 → 一键安全还原 / 删除释放”。

## 2. 目标与范围
### 2.1 Core 层（`crates/appcycle-core/src/residuals/backup_vault.rs`）
> 注意：`crates/appcycle-core/src/residuals/reset.rs` 当前已达 799 行，**严禁修改** `reset.rs`！新建同级子模块 `backup_vault.rs` 并在 `residuals.rs`（315 行）增加 `pub mod backup_vault;` 即可，直接复用 `crate::residuals::reset::{ResetBackupManifest, ResetBackupManifestItem, ResetCategory}`。

- 数据结构：
  - `ResetBackupSnapshot`：`id: String`（目录名）、`backup_dir: String`（完整路径）、`app_name: String`、`bundle_id: String`、`created_at: String`、`created_ts: u64`（来自目录 mtime 降序排序依据）、`total_bytes: u64`、`skipped_large_count: usize`、`categories: Vec<ResetCategory>`（去重保持枚举顺序）、`items: Vec<ResetBackupManifestItem>`。
  - `ResetBackupVaultSummary`：`total_count: usize`、`total_bytes: u64`、`unique_apps: usize`。
  - `ResetRestoreReport`：`restored_count: usize`、`restored_bytes: u64`、`failed_count: usize`、`last_error: Option<String>`、`quit_attempted: bool`。
- 核心函数：
  - `reset_backups_root_dir() -> Option<PathBuf>`：定位 `~/Library/Application Support/AppCycle/reset-backups`。
  - `list_reset_backups() -> Vec<ResetBackupSnapshot>` 与可测版 `list_reset_backups_in(root: &Path) -> Vec<ResetBackupSnapshot>`：遍历 `root` 下真实子目录（拒绝符号链接），读取并反序列化 `manifest.json`（跳过损坏或超 4 MB 的异常 manifest），汇总去重分类，按 `created_ts` 降序 + `id` 降序排列。
  - `summarize_reset_backup_vault(snaps: &[ResetBackupSnapshot]) -> ResetBackupVaultSummary`。
  - `restore_reset_backup(snap: &ResetBackupSnapshot, quit_running: bool) -> Result<ResetRestoreReport, String>` 与纯路径可测版 `restore_reset_backup_with_validator(...)`：
    - 若 `quit_running == true` 且 `bundle_id` 非空，尝试调用 `crate::process::quit_app(&snap.bundle_id)` 并短暂等待；
    - 校验 `snap.backup_dir` 存在且非符号链接；
    - 逐条校验 `item.backup_rel_path`（必须为相对路径，严禁包含 `..` 或绝对路径，且在 `backup_dir` 内存在且非符号链接）；
    - 生产路径严格通过 `crate::cleanup::is_safe_residual_target(&expanded_orig)` 校验 `item.original_path`（严禁写回系统目录或任意越权路径）；
    - 若目标位置存在旧文件/目录（且非符号链接指向敏感区），先安全移除旧目标再递归复制备份文件/目录（限制最大深度 64、拒绝遍历符号链接、保留权限），统计 `restored_count` / `restored_bytes` 与失败项。
  - `delete_reset_backup(snap: &ResetBackupSnapshot) -> Result<u64, String>` 与可测版 `delete_reset_backup_in(root: &Path, dir_name: &str) -> Result<u64, String>`：校验 `dir_name` 为单段合法目录名（无 `/`、`..`）、目标为 `root` 直接子目录且非符号链接，移除并返回释放字节数。

### 2.2 UI 层（`src/views/rollback_vault_view/reset_backups.rs` + `src/views/rollback_vault_view.rs`）
- 在 `src/views/rollback_vault_view/reset_backups.rs` 使用 `thread_local! RefCell` 维护重置备份保险箱的局部视图状态（`active_mode`: `AppRollbacks | ResetBackups`、`backups: Vec<ResetBackupSnapshot>`、`loaded_once: bool`、`loading: bool`、`busy: bool`、`pending_restore: Option<ResetBackupSnapshot>`、`pending_delete: Option<ResetBackupSnapshot>`），**不改动** `src/views/roadmap_state.rs`、`src/views/roadmap_confirm.rs` 或 `src/views/mod.rs`！
- 交互与视觉：
  - 在 `rollback_vault_view.rs` 顶部渲染轻量分段切换条：`应用版本快照 (N) / App Version Snapshots (N)` | `重置配置备份 (M) / Reset Config Backups (M)`；切换到「重置配置备份」时首次自动异步加载 `list_reset_backups()`。
  - 概览 KPI 三卡片：备份总数、备份总占用、覆盖应用数。
  - 工具栏：「刷新 / Refresh」、「打开备份目录 / Reveal Folder」（`reveal_in_finder`）。
  - 若存在 `pending_restore` 或 `pending_delete`，在列表顶部显示高对比度内联二次确认条（说明将覆盖目标应用当前配置或永久删除备份，提供「确认还原 / Confirm Restore」/「确认删除 / Confirm Delete」与「取消 / Cancel」）。
  - 备份列表卡片：展示应用名称、Bundle ID、备份时间（支持 `relocalize_timestamp_label` 双语刷新）、已备份分类徽章（偏好设置 / 应用支持与数据 等）、条目数与体积、跳过大文件提示（如有），右侧提供「定位 / Reveal」、「还原配置 / Restore」、「删除 / Delete」三个紧凑不换行按钮。
  - 还原/删除成功后记录 `HistoryKind::Config` / `HistoryKind::Clean`（删除时累加 `reclaimed_total_bytes`），弹出双语 Toast 并刷新列表。

## 3. 安全与技术红线
- 零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`，所有 `.rs` 文件 `<= 800` 行；
- 严禁修改 `crates/appcycle-core/src/residuals/reset.rs`（已 799 行）；
- 还原与删除全链路防路径穿越（`..`）、防符号链接跟随（`symlink_metadata` 校验）、生产还原强制 `is_safe_residual_target`；
- 中英文（`zh-Hans` / `en`）与深浅色主题完整适配。

## 4. 验证标准
- `crates/appcycle-core/src/residuals/backup_vault.rs` 单元测试覆盖：`list_reset_backups_in`（排序、跳过损坏 JSON 与符号链接目录）、`summarize_reset_backup_vault`、`restore_reset_backup_with_validator`（文件与目录完整还原、覆盖已有旧配置、拒绝 `..` 路径穿越与非法目标路径）、`delete_reset_backup_in`（正常删除与拒绝越权目录名）；
- `src/views/rollback_vault_view/reset_backups.rs` 单元测试覆盖双语格式化与状态切换辅助函数；
- `./scripts/verify_guards.sh`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core residuals`、`cargo test --locked --bin appcycle` 全绿。
