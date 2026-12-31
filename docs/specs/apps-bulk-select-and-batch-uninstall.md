# 应用管理页多选模式：批量安全卸载队列与选中清单导出

## 1. 背景与用户痛点
macOS 用户在定期清理磁盘时，最常见的高频操作是在「全部应用 (`--nav apps`)」筛选「长期未用 (Unused)」、「大体积 (Large)」或「Intel 架构」后，一次性挑选 3–10 款不再需要的应用批量卸载并清理其残留目录。目前 AppCycle 仅支持逐个选中应用、逐个打开卸载弹窗、逐个确认，缺乏批量选择与统一空间预览能力。

本需求在「全部应用」页引入「多选模式 / Multi-Select」，搭配独立的纯 Rust 批量安全卸载规划与执行引擎，支持一键批量移至废纸篓（含共享残留去重保护）以及一键复制选中应用资产清单。

## 2. 目标与范围
1. **核心领域引擎 (`crates/appcycle-core/src/batch_uninstall.rs`，在 `crates/appcycle-core/src/lib.rs` 导出 `pub mod batch_uninstall;`)**：
   - 数据结构：`BulkUninstallPlanItem`、`BulkUninstallPlan`、`BulkUninstallItemOutcome`、`BulkUninstallSummary`（均 `Clone, Debug, Serialize, Deserialize`）；
   - `is_app_bulk_uninstallable(app: &AppEntry) -> bool`：
     - 严格拦截 `app.protected || app.source == AppSource::System`；
     - 校验路径扩展名为 `.app` 且 `!crate::trash::is_protected_path(Path::new(&app.path))`；
   - `build_bulk_uninstall_plan(apps: &[AppEntry], selected_ids: &HashSet<usize>) -> BulkUninstallPlan`：
     - 自动忽略不可卸载/受保护应用并记录 `skipped_protected: usize`；
     - 计算**仍保留应用**引用的全部残留路径集合 `remaining_paths`，仅纳入 `!remaining_paths.contains(path) && crate::cleanup::is_safe_residual_target(path)` 的独享安全残留（并对跨多个选中应用重复出现的残留路径做全局去重），避免误删同套件共享数据；
     - 汇总去重后的预计可释放总空间（`total_app_bytes + total_residual_bytes`）；
   - `execute_bulk_uninstall_plan(plan: &BulkUninstallPlan, use_trash: bool) -> BulkUninstallSummary`：
     - 逐项复验 `.app` 合法性与非受保护路径；
     - 若目标应用处于运行中，先调用 `crate::process::quit_app` 温和退出并短暂等待；
     - 调用 `crate::trash::remove_item` 移除应用本体与对应独享残留（严格遵循 `use_trash` 设置），逐项记录成功/失败结果与实际释放字节数，不因单项失败中断整批任务；
   - `format_bulk_selection_markdown(apps: &[&AppEntry], locale: Locale) -> String`：输出带 `escape_markdown_cell` 转义的双语 Markdown 资产表。
   - 完整单元测试：系统/受保护应用拦截、跨应用共享残留不被误删、多选应用之间重复残留去重、空选择、Markdown 转义以及基于临时目录的真实文件批量移除闭环测试。
2. **独立 UI 子模块 (`src/views/apps_page/bulk_ops.rs`，通过 `#[path = "apps_page/bulk_ops.rs"] mod bulk_ops;` 挂载在 `src/views/apps_page.rs`)**：
   - 使用轻量 `thread_local! { RefCell<BulkSelectUiState> }` 管理 `active: bool`、`selected_ids: HashSet<usize>`、`confirm_open: bool`、`running: bool`，零修改 795 行的 `src/app_view.rs`；
   - 页头工具栏提供「多选 / Select」切换按钮（退出多选时自动清空已选集合与确认态）；
   - 多选激活时，在应用列表上方展示紧凑批量操作条：
     - 显示已选数量与预计释放空间（实时调用 `build_bulk_uninstall_plan` 计算）；
     - 「全选可卸载 / Select Visible」、「清空 / Clear」、「复制清单 / Copy List」与红色主按钮「批量卸载 (N) / Uninstall (N)」；
   - 点击「批量卸载」弹出居中二次确认覆层弹窗：
     - 清晰列出即将卸载的应用名称、本体大小、独享残留数量与大小、运行中先退出提示、共享残留自动保留说明，以及当前删除模式（移至废纸篓 / 永久删除）；
     - 确认后在后台线程调用 `execute_bulk_uninstall_plan`，完成后移除已卸载应用、调用 `mark_shared_residuals(&mut self.apps)`、清理 `app_snapshot_map` / `updates` / `adopt.candidates`、累加 `reclaimed_total_bytes`、刷新 `volume_space`、持久化快照缓存、写入 `HistoryKind::Uninstall` 历史日志并弹双语汇总 Toast。
3. **最小视图接线 (`src/views/apps_page.rs`, `src/views/apps_list.rs`)**：
   - `apps_page.rs`：挂载 `bulk_ops`、页头增加「多选」开关按钮、多选激活时渲染批量操作条与确认弹窗；
   - `apps_list.rs`：在 `render_app_row` 中当多选模式激活时，行首渲染原生勾选框（不可卸载的系统/受保护应用显示锁定/不可选态），点击行体切换勾选状态（普通模式下行为 100% 不变）。

## 3. 安全与工程红线
- 生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`；
- 严禁卸载受保护/系统应用或删除被保留应用引用的共享残留；
- 零新增外部 crate，所有 Rust 文件严格 ≤ 800 行；
- 完整中英文双语文案对齐，按钮加 `whitespace_nowrap()` 防窄窗截断。

## 4. 验收标准
- `cargo test --locked -p appcycle-core batch_uninstall` 与 `cargo test --locked --bin appcycle` 全绿；
- `./scripts/verify_guards.sh` 通过；
- `cargo clippy --locked --workspace --all-targets -- -D warnings` 与 `cargo fmt --all -- --check` 零警告通过；
- `--nav apps` 在中英文深浅色主题下默认模式无视觉回归，开启多选后勾选框、批量操作条与确认弹窗布局清晰无溢出。
