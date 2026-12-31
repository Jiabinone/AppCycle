# Ticket 01: macOS 系统维护与一键修复工具箱 (`settings-macos-maintenance-toolkit-01`)

## 目标
实现 `docs/specs/settings-macos-maintenance-toolkit.md`：在 `appcycle-core` 新增只读/无提权 macOS 维护任务引擎 `maintenance.rs`，并在「设置 → 常规与外观」挂载独立视图模块 `settings_maintenance.rs`。

## 严格边界 (`owned_paths`)
仅允许新增或修改以下文件：
- `crates/appcycle-core/src/lib.rs`（仅新增 `pub mod maintenance;` 1 行）
- `crates/appcycle-core/src/maintenance.rs`（新建，建议 ≤ 360 行）
- `src/views/mod.rs`（仅新增 `mod settings_maintenance;` 1 行）
- `src/views/settings_page.rs`（仅新增 `.child(self.render_maintenance_toolkit_card(cx))` 1 行，确保总行数 ≤ 790 ≤ 800）
- `src/views/settings_maintenance.rs`（新建，建议 ≤ 450 行）
- `docs/specs/settings-macos-maintenance-toolkit.md`
- `docs/tickets/settings-macos-maintenance-toolkit/01-settings-macos-maintenance-toolkit.md`

## 实现步骤
1. **Core 层 (`crates/appcycle-core/src/maintenance.rs`)**：
   - 定义 `MaintenanceTaskId`（6 个枚举项）、`MaintenanceRisk`、`MaintenanceStep`、`MaintenanceTaskSpec`、`MaintenanceRunResult`。
   - 实现静态任务表 `TASKS`、`all_maintenance_tasks()`、`find_maintenance_task()`、`format_task_command_preview()`。
   - 实现 `run_maintenance_task(id)`：使用 `std::process::Command::new(step.program).args(step.args).output()` 顺序执行并记录总耗时 `duration_ms`；对 `stderr` 做控制字符清洗与 ≤ 240 字符截断；严禁 `.unwrap()` / `.expect()` / `panic!()`。
   - 在 `crates/appcycle-core/src/lib.rs` 导出 `pub mod maintenance;`。
   - 编写完整纯逻辑单元测试（严禁在单测中执行真实 `killall` 或改写系统缓存）。
2. **UI 层 (`src/views/settings_maintenance.rs`)**：
   - 在 `src/views/mod.rs` 声明 `mod settings_maintenance;`。
   - 实现 `AppCycleView::render_maintenance_toolkit_card(&self, cx: &mut Context<Self>)`：
     - 使用 `OnceLock<Mutex<MaintenanceUiState>>` 管理运行中状态、行内确认状态与最近执行记录；
     - 完整支持中英文（`current_locale()` + `pick_for`）与深浅色主题（`self.p()`）；
     - 每项提供「复制命令 / Copy Cmd」（调用 `appcycle_core::console_log::copy_text_to_clipboard` 或 `appcycle_core::process::copy_to_clipboard`）与「执行 / Run」按钮；
     - 对 `MaintenanceRisk::BriefUiRestart` 任务提供行内「确认重启 / Confirm」与「取消 / Cancel」两步确认；
     - 后台线程执行 `run_maintenance_task`，回调主线程更新状态、记录 `HistoryKind::Clean` 并弹出双语 Toast。
   - 在 `src/views/settings_page.rs` 的 `settings-scroll` 中「配置档案卡片」之后插入 1 行 `.child(self.render_maintenance_toolkit_card(cx))`。
   - 补充 UI 状态机纯逻辑单元测试。

## 验证清单
- [ ] `./scripts/verify_guards.sh` 通过（无超 800 行文件，生产代码无 `.unwrap()` / `.expect()` / `panic!()` / `xattr`）
- [ ] `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`
- [ ] `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
- [ ] `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core maintenance`
- [ ] `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle settings_maintenance`
- [ ] 视觉验收视图：`--nav settings`（中英文 + 深浅色）
