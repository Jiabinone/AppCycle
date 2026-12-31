# Ticket 01: 默认应用方案 JSON 导入、差异预览与一键批量还原

- **Spec**: `docs/specs/default-apps-plan-import-and-restore.md`
- **Owned Paths**:
  - `crates/appcycle-core/src/default_apps.rs`
  - `crates/appcycle-core/src/default_apps/plan_import.rs`
  - `src/views/default_apps_view.rs`
  - `src/views/default_apps_view/plan_import_ui.rs`
  - `docs/specs/default-apps-plan-import-and-restore.md`
  - `docs/tickets/default-apps-plan-import-and-restore/01-default-apps-plan-import-and-restore.md`

## 实施清单
1. **Core 导入校验与差异引擎**：
   - 新建 `crates/appcycle-core/src/default_apps/plan_import.rs`：
     - 定义 `DefaultAppImportStatus`、`DefaultAppImportEntry`、`DefaultAppImportPlan`、`DefaultAppImportApplyResult`（均 derive `Clone, Debug, PartialEq, Eq, Serialize, Deserialize`）。
     - 实现 `load_default_apps_export_file(path: &Path) -> Result<DefaultAppsExport, String>`：拒绝软链、限制 `<= 2 * 1024 * 1024` 字节、反序列化 `DefaultAppsExport`、校验 `slots` 非空且 `<= 128`、校验非空 `current_bundle_id` 均满足 `is_valid_bundle_id`。
     - 实现 `plan_default_apps_import(current_slots: &[DefaultAppSlot], imported: &DefaultAppsExport) -> DefaultAppImportPlan`。
     - 实现 `apply_default_apps_import_plan(plan: &DefaultAppImportPlan) -> DefaultAppImportApplyResult`（仅对 `WillChange` 调用 `super::set_default_app_for_slot`）。
     - 编写完整单元测试（至少 5 项，覆盖上述全部路径与异常分支）。
   - 在 `crates/appcycle-core/src/default_apps.rs` 声明 `pub mod plan_import;` 并做最小 `pub use` 重导出（保持 `default_apps.rs <= 750` 行）。
2. **GPUI 默认应用页导入预览 UI**：
   - 新建 `src/views/default_apps_view/plan_import_ui.rs`：
     - 使用 `std::sync::{Mutex, OnceLock}` 维护 `DefaultAppsImportUiState { plan: Option<DefaultAppImportPlan>, source_path: Option<String>, applying: bool }`。
     - 为 `AppCycleView` 实现 `trigger_import_default_apps_plan(cx)`、`apply_imported_default_apps_plan(cx)`、`dismiss_imported_default_apps_plan(cx)`、`render_default_apps_import_preview(cx)`。
     - 差异预览卡片支持深浅色与中英文双语，清晰展示摘要统计与变更前后应用名。
   - 在 `src/views/default_apps_view.rs` 声明 `mod plan_import_ui;`，页头操作栏增加「导入方案 / Import Plan」按钮并在页头下方渲染预览卡片（保持 `default_apps_view.rs <= 660` 行）。
3. **验证与护栏**：
   - 运行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core default_apps` 与 `./scripts/verify_guards.sh`。
   - 核验全部修改与新建文件 `<= 800` 行，生产代码零 `.unwrap()`/`.expect()`/`panic!()`。
