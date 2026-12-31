# 应用精准分类重置与重置前配置一键备份

## 1. 背景与痛点
macOS 应用出现崩溃、配置损坏、授权错乱或缓存膨胀时，用户高频使用「重置应用」来恢复正常状态。但当前 `src/views/reset_modal.rs` 的实现存在 3 个明显短板：
1. **盲目一刀切**：仅展示总数与总大小，无法查看或按类别勾选（例如只想清缓存与日志保留偏好设置，或仅重置 Preferences plist）。
2. **缺少安全网**：删除用户偏好设置与 Application Support 前无备份选项，一旦重置后发现丢失关键配置或快捷键，无法找回。
3. **主线程阻塞**：`confirm_reset_app` 在 GPUI 主线程同步执行 `std::thread::sleep(250ms)` 与逐个 `remove_item`，大目录重置时会短暂卡顿界面。

## 2. 目标与范围
### 2.1 Core 层（`crates/appcycle-core/src/residuals/reset.rs` + `residuals.rs` 导出）
- 新增 `ResetCategory` 枚举（`CachesAndLogs`、`Preferences`、`AppSupportAndData`、`ContainersAndState`），支持 `all()` 与双语标签 `label_for(loc: Locale)`。
- 新增纯函数 `classify_residual_category(category: &str, path: &str, is_cache: bool) -> ResetCategory`：
  - 按 `ResidualFile.category`、路径片段（`/Caches/`、`/Logs/`、`/HTTPStorages/`、`/WebKit/`、`/Cookies/`、`/Preferences/`、`/Application Support/`、`/Containers/`、`/Group Containers/`、`/Saved Application State/`、`LaunchAgents`）及 `is_cache` 稳定归类。
- 新增 `ResetCategorySummary { category, item_count, total_bytes, sample_paths }` 与 `summarize_reset_categories(residuals: &[ResidualFile]) -> Vec<ResetCategorySummary>`：
  - 严格过滤掉 `shared_with` 非空或未通过 `crate::cleanup::is_safe_residual_target(&r.path)` 的项，仅返回存在可重置项的类别（按固定顺序）。
- 新增 `select_reset_targets(residuals: &[ResidualFile], selected: &[ResetCategory]) -> Vec<ResidualFile>`：返回本次将被重置的安全目标清单。
- 新增 `ResetBackupResult { backup_dir: String, backed_up_count: usize, backed_up_bytes: u64, skipped_large_count: usize }` 与 `backup_residuals_before_reset(app_name: &str, bundle_id: &str, targets: &[ResidualFile], backup_root_override: Option<&Path>) -> Result<ResetBackupResult, String>`：
  - 默认备份根目录：`~/Library/Application Support/AppCycle/reset-backups/<safe_bundle_id>-<YYYYMMDD-HHMMSS>/`（若同秒已存在则附加 `-1`..`-99` 序号防覆盖）；
  - 目录权限收紧为 `0o700`，内含 `manifest.json`（权限 `0o600`，记录 `app_name`、`bundle_id`、`created_at`、`items` 原路径与备份相对路径）；
  - 纯 Rust 递归复制普通文件与目录，**跳过符号链接防止目录穿越**；对单次备份设总大小安全上限（如 `512 MiB`），超过上限或属于 `CachesAndLogs` 的超大缓存项自动跳过并计入 `skipped_large_count`，确保备份秒级完成且不撑爆磁盘。
- 新增 `execute_selective_reset(app_name: &str, bundle_id: &str, running: bool, targets: &[ResidualFile], use_trash: bool, backup_before_reset: bool) -> ResetExecutionOutcome`（或拆分为清晰的备份+移除函数供 UI 后台线程调用）。

### 2.2 UI 层（`src/views/roadmap_state.rs`、`src/views/reset_modal.rs`、`src/views/reset_modal/selective.rs`）
- 在 `src/views/roadmap_state.rs` 新增 `ResetModalUiState`（挂在 `RoadmapUiState.reset_modal`）：
  - `app_id: Option<usize>`、`selected_categories: HashSet<ResetCategory>`、`backup_before_reset: bool`、`busy: bool`。
- 打开重置弹窗时自动按当前应用的 `residuals` 初始化：默认全选所有可用类别，若包含 `Preferences` 或 `AppSupportAndData` 则默认勾选 `backup_before_reset = true`。
- 升级 `render_reset_modal`（卡片宽度 `520px`）：
  - 顶部标题 + 动态显示当前已选重置项数与可释放总空间；
  - 3 枚一键预设胶囊：**「仅清缓存 / Caches Only」**、**「重置偏好 / Prefs Only」**、**「全部重置 / Full Reset」**（仅高亮/启用对应有文件的预设）；
  - 4 类精准勾选列表：复选框 + 类别名 + 文件数 + 体积 + 首条路径预览；
  - **「重置前备份配置 / Back up settings before reset」** 复选框及说明（提示备份至 `~/Library/Application Support/AppCycle/reset-backups/`）；
  - 当未勾选任何可用类别或 `busy` 时禁用确认按钮；
  - 点击确认后在 `cx.background_executor()` 后台线程异步执行退出应用、可选备份与安全移除，完成后回写 `apps[idx].residuals`、`reclaimed_total_bytes`、操作历史与双语 Toast（若创建了备份，在 Toast 与历史详情中展示缩短后的备份路径）。

## 3. 非目标与技术红线
- 不触碰 `src/app_view.rs`、`crates/appcycle-core/src/lib.rs`、`crates/appcycle-core/src/cleanup.rs`。
- 零新增外部 crate；生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- 所有修改/新增 `.rs` 文件严格 ≤ 800 行。
- 中英文双语文案完整对齐，界面不出现任何开发者内部备注。

## 4. 验证策略
- 单元测试（`crates/appcycle-core/src/residuals/reset.rs`）：
  1. `classify_residual_category` 覆盖 Caches/Logs/Preferences/Application Support/Containers/Saved State/HTTPStorages 等路径；
  2. `summarize_reset_categories` 正确排除 `shared_with` 非空项与不安全路径；
  3. `backup_residuals_before_reset` 在临时目录验证普通文件/嵌套目录复制、`manifest.json` 内容与 `0o600`/`0o700` 权限、符号链接被跳过、超大缓存上限保护。
- UI 辅助单测（`src/views/reset_modal/selective.rs`）：验证 3 键预设状态切换与确认按钮禁用判定逻辑。
- 构建检查：`cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core residuals`、`cargo test --locked --bin appcycle`。
