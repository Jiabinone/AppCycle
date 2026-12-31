# 默认应用方案 JSON 导入、差异预览与一键批量还原（Spec）

## 1. 背景与用户痛点
AppCycle 已在「设置 → 默认应用」支持 16 种 macOS LaunchServices 协议/文件类型（浏览器、邮件、Markdown/JSON/YAML/XML/CSV/Shell/HTML、媒体与归档）的实时查询、切换、一键统一代码编辑器，以及导出 `AppCycle-DefaultApps-*.json` 方案。
然而当前能力是「只导不入」的单行道：用户在换机、重装 macOS 或同步公司/个人双机开发环境时，无法直接导入先前导出的 JSON 方案并预览差异后一键还原。

## 2. 目标与范围
1. **核心导入与差异引擎（`crates/appcycle-core/src/default_apps/plan_import.rs`）**：
   - 安全读取并校验外部 `DefaultAppsExport` JSON 文件：
     - 使用 `symlink_metadata` 拒绝符号链接，要求常规文件且体积 `<= 2 MiB`；
     - 校验 `slots` 非空且条目数 `<= 128`；
     - 若某条目包含 `current_bundle_id`，严格调用 `crate::security_profile::is_valid_bundle_id` 校验，非法 ID 直接拒绝解析或标为错误，严禁透传至 CoreServices。
   - 提供纯函数 `plan_default_apps_import(current_slots: &[DefaultAppSlot], imported: &DefaultAppsExport) -> DefaultAppImportPlan`：
     - 按 `slot.id` 与当前本机槽位对齐，生成逐项 `DefaultAppImportEntry` 及状态 `DefaultAppImportStatus`：
       - `WillChange`：导入方案指定了合法 `target_bundle_id`，与当前不同，且该 `bundle_id` 存在于当前槽位的 `candidates`（说明本机已安装并注册支持该类型）；
       - `AlreadyMatched`：当前本机默认 `bundle_id` 已与导入方案一致；
       - `UninstalledOnHost`：导入方案指定了 `target_bundle_id`，但本机该槽位未注册该应用（安全跳过，避免写入失效 handler）；
       - `UnsetInPlan`：导入方案中该槽位未设置 `current_bundle_id`；
       - `UnknownSlot`：导入方案包含当前版本不认识的 `slot.id`。
     - 汇总计数：`will_change_count`、`already_matched_count`、`uninstalled_count`、`skipped_other_count`。
   - 提供执行函数 `apply_default_apps_import_plan(plan: &DefaultAppImportPlan) -> DefaultAppImportApplyResult`：
     - 仅对 `WillChange` 项调用既有 `set_default_app_for_slot(spec, is_url_scheme, &target_bundle_id)`；
     - 返回 `updated: usize`、`skipped: usize`、`failed: Vec<String>`。
2. **桌面端 UI 闭环（`src/views/default_apps_view.rs` + `src/views/default_apps_view/plan_import_ui.rs`）**：
   - 在「默认应用」页头按钮区新增「导入方案 / Import Plan」按钮（与「复制方案 (MD)」「导出 JSON」「刷新」并列，均保持 `whitespace_nowrap` 与紧凑间距）。
   - 使用模块级 `OnceLock<Mutex<DefaultAppsImportUiState>>` 托管预览状态与执行中标记（不修改 `roadmap_state.rs`）。
   - 点击「导入方案」通过 `appcycle_core::discover::pick_import_json_path` 选择 JSON 文件，后台线程读取校验并与当前 `self.roadmap.default_apps` 计算 `DefaultAppImportPlan`，在页头下方展示内联差异预览卡片：
     - 顶部摘要徽章：待变更 N / 已匹配 N / 本机未装 N；
     - 列出待变更项（槽位名：`当前应用 -> 目标应用`）及少量本机未安装提示项；
     - 操作按钮：「一键应用变更 (N) / Apply Changes (N)」（无待变更项时禁用）与「取消 / Cancel」。
   - 应用完成后写入 `HistoryKind::Config` 操作记录、弹出双语 Toast，清空预览并自动调用 `refresh_default_apps(cx)`。

## 3. 非目标与技术红线
- 不改动 `crates/appcycle-core/src/lib.rs`、`src/views/mod.rs`、`src/views/roadmap_state.rs`。
- 不新增外部 crate。
- 所有改动/新建 Rust 文件严格 `<= 800` 行；生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- 中英文 UI 文案 100% 对齐，英文模式下无中文残留。

## 4. 验证标准
- `crates/appcycle-core` 新增单元测试覆盖：合法 JSON 读取与差异分类（`WillChange` / `AlreadyMatched` / `UninstalledOnHost` / `UnsetInPlan` / `UnknownSlot`）、软链与超大文件拒绝、非法 `bundle_id` 拒绝、空变更 `apply_default_apps_import_plan` 短路。
- `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core default_apps` 与 `./scripts/verify_guards.sh` 全绿。
