# 换机迁移中心升级：全栈 Mac 换机档案（Brewfile + 默认应用 + 自定义源 + 工具链清单）一键导出与导入还原

## 1. 背景与痛点
当前换机迁移中心（`Migration Hub`）仅覆盖 `Brewfile` 与应用清单 JSON。重度 Mac 开发者在换新机或重装系统时，往往还需要重新配置：
- 默认应用绑定（默认代码编辑器、浏览器、终端、Markdown/JSON/源代码文件打开方式）；
- AppCycle 自定义软件源（企业内部或私人 GitHub/DMG 源）；
- 本地开发工具链清单（Node/pnpm/Bun/Rustup/Cargo/uv/pipx/Go/gh 版本对照）。
分散在多个页面的导出文件无法一次性打包与对比还原。

## 2. 目标与范围
在换机迁移中心新增「全栈换机档案（Full-Stack Mac Bundle）」能力：
1. **核心领域层（`crates/appcycle-core/src/migration/bundle.rs` + `migration.rs` 最小接线）**：
   - 定义可版本化序列化的 `MacMigrationBundle`（`schema_version: 1`、`generated_at`、`brewfile_text`、`default_apps: DefaultAppsExport`、`custom_sources: Vec<CustomSourceEntry>`、`toolchains: Vec<BundleToolchainEntry>`）。
   - `build_mac_migration_bundle(apps: &[AppEntry]) -> MacMigrationBundle`：聚合当前 `build_migration_preview(apps)`、默认应用当前槽位（`scan_default_app_slots`）、自定义源（`load_custom_source_entries`）与开发工具链版本快照（`toolchain_probe::inspect_installed_toolchains`）。
   - `export_mac_migration_bundle_to_path(bundle, path)`：使用 `write_file_atomic_nofollow` 以 `0o600` 原子写入，格式化为可读 JSON。
   - `load_mac_migration_bundle_from_path(path) -> Result<MacMigrationBundle, String>`：安全读取（`O_NOFOLLOW` + 4 MiB 上限防 DoS），严格校验 `schema_version == 1` 与字段边界。
   - `analyze_bundle_import(bundle, installed_apps) -> BundleImportPreview`：纯函数计算导入差异摘要：
     - 解析 `bundle.brewfile_text` 为 `Vec<BrewfileEntry>`（标记本机已安装状态，可直接喂给现有 Brewfile 勾选安装列表）；
     - 调用 `plan_default_apps_import` 计算默认应用待变更/已匹配/缺失目标应用数；
     - 对比本机已有 `load_custom_source_entries()` 计算新增自定义源条数；
     - 汇总旧机工具链清单数量。
   - `merge_bundle_custom_sources(bundle_sources: &[CustomSourceEntry]) -> Result<usize, String>`：按 URL/名称去重并调用 `validate_custom_source_entry` 校验后幂等合并保存。
   - `format_bundle_runbook_markdown(bundle, loc) -> String`：生成带统计表、Brewfile 概览、默认应用绑定表与工具链版本表的 Markdown 换机手册。
2. **桌面端 UI（`src/views/migration_bundle.rs` + `migration_modal.rs` / `migration_actions.rs` 最小接线）**：
   - 在换机弹窗导出操作区新增「导出全栈档案 / Export Full Bundle」与「导入全栈档案 / Import Bundle」按钮。
   - 导入全栈档案后：
     - 自动将其中的 `Brewfile` 条目载入现有导入差异勾选列表（可直接沿用现有批量安装队列）；
     - 在弹窗内渲染紧凑的「全栈档案差异摘要卡」，展示默认应用差异数、新增自定义源数、旧机工具链数量，并提供：
       - 「一键还原默认应用 / Restore Defaults」（调用 `apply_default_apps_import_plan` 并记录 `HistoryKind::Config`）；
       - 「合并自定义源 / Merge Sources」（调用 `merge_bundle_custom_sources` 并刷新发现页）；
       - 「复制换机手册 / Copy Runbook」（复制 Markdown 换机手册至剪贴板）。
   - 模块内部使用轻量状态封装（`migration_bundle.rs`），不触碰 `roadmap_state.rs` 或 `views/mod.rs`，确保与其他在途工作完全正交。
3. **双语与红线约束**：
   - 全流程中英文双语对齐；
   - 严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`，所有文件严格 ≤ 800 行，零新增外部 crate。

## 3. 验收标准
- `crates/appcycle-core` 新增单元测试覆盖：`MacMigrationBundle` JSON 往返、超限文件与非法 `schema_version` 拒绝、自定义源去重合并、Markdown 换机手册生成与转义。
- 在换机弹窗中可完成导出全栈 JSON 档案、导入档案后自动加载 Brewfile 差异并展示默认应用/自定义源/工具链摘要卡与一键还原按钮。
- 通过 `./scripts/verify_guards.sh`、`cargo clippy --locked --workspace --all-targets -- -D warnings` 与定向/全量单测。
