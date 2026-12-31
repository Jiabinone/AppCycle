# Ticket: 换机迁移中心全栈 Mac 换机档案（migration-full-stack-bundle-01）

## 目标
为换机迁移中心增加「全栈 Mac 换机档案（JSON + Markdown 换机手册）」的导出、安全导入解析、差异摘要展示及一键还原默认应用 / 合并自定义源能力。

## 改动范围（owned_paths）
- `crates/appcycle-core/src/migration.rs`（仅新增 `#[path = "migration/bundle.rs"] pub mod bundle;` 2 行接线，严守 ≤ 800 行）
- `crates/appcycle-core/src/migration/bundle.rs`（新建，≤ 450 行：定义 `MacMigrationBundle`、`BundleToolchainEntry`、`BundleImportPreview`，实现聚合构建、0o600 原子导出、`O_NOFOLLOW` + 4 MiB 安全导入、差异分析、自定义源幂等合并、Markdown 换机手册格式化与单元测试）
- `src/views/migration_modal.rs`（声明 `#[path = "migration_bundle.rs"] mod migration_bundle;`；在导出区/导入区接入 2 枚按钮与差异摘要卡渲染，严守 ≤ 800 行）
- `src/views/migration_actions.rs`（在关闭弹窗时清理全栈档案暂存状态，或提供与 `migration_bundle.rs` 协同的最小辅助接线）
- `src/views/migration_bundle.rs`（新建，≤ 420 行：管理导入后的 `BundleImportPreview` 暂存态、异步导出/导入动作、一键还原默认应用、一键合并自定义源、复制换机手册与紧凑差异摘要卡片 UI）

## 关键实现约束
1. **复用已有安全能力**：
   - 默认应用计划与还原直接复用 `appcycle_core::default_apps::{scan_default_app_slots, plan_import::{plan_default_apps_import, apply_default_apps_import_plan}}`；
   - 自定义源读写与校验直接复用 `appcycle_core::discover::{load_custom_source_entries, save_custom_source_entries, validate_custom_source_entry}`；
   - 工具链盘点复用 `appcycle_core::toolchain_probe::inspect_installed_toolchains()`；
   - 文件弹窗复用 `appcycle_core::migration::{pick_export_path, pick_import_file_path}`。
2. **文件边界与红线**：
   - 严禁修改 `src/views/mod.rs`、`src/views/roadmap_state.rs` 或 `crates/appcycle-core/src/lib.rs`；
   - 生产代码禁止 `.unwrap()`、`.expect()`、`panic!()`、`xattr`；
   - 所有文件严格 ≤ 800 行。
3. **验证命令**：
   - `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core migration`
   - `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
   - `./scripts/verify_guards.sh`
