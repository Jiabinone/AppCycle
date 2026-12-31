# Spec: 系统扩展中心升级 — AppPlugin 一键启停（`pluginkit`）与用户级孤儿扩展批量安全清理

## 1. 背景与痛点
- 在 `Startup -> 系统扩展` 中：
  1. 第三方 `AppPlugin`（如 Finder Sync、共享菜单、操作扩展，来源于 `/usr/bin/pluginkit -mv`）当前仅可只读查看，用户想停用冗余扩展仍需层层进入 macOS 系统设置。
  2. 系统扩展中心已支持识别「未匹配宿主（孤儿扩展）」，但目前只能逐条点击「移除」并反复确认，缺少类似 BTM 僵尸项的一键批量安全清理闭环。

## 2. 目标能力
### 2.1 核心领域层 (`crates/appcycle-core/src/extensions_clean/ops.rs`)
在 `crates/appcycle-core/src/extensions_clean.rs` 挂载 `pub mod ops;` 并重导出公开 API（不触碰 `extensions.rs`）：
1. **AppPlugin 安全启停 (`pluginkit`)**：
   - `pub fn is_valid_pluginkit_identifier(id: &str) -> bool`：严格校验非空、包含 `.`、仅含 ASCII 字母/数字/`.`/`-`/`_`、不以 `-` 或 `.` 开头、不含 `..`，且拒绝 `com.apple.` 前缀（忽略大小写）。
   - `pub fn is_toggleable_app_plugin(item: &ExtensionItem) -> bool`：仅当 `item.kind == ExtensionKind::AppPlugin && is_valid_pluginkit_identifier(&item.identifier)` 返回 `true`。
   - `pub fn is_app_plugin_enabled(item: &ExtensionItem) -> bool`：基于 `item.state_display_for(Locale::En).1` 判断是否处于 `ExtensionStateTone::Active | ExtensionStateTone::Enabled`。
   - `pub fn toggle_app_plugin(identifier: &str, enable: bool) -> Result<String, String>`：校验 `is_valid_pluginkit_identifier`，调用 `/usr/bin/pluginkit -e <use|ignore> -i <identifier>`，失败返回明确双语错误。
2. **用户级孤儿扩展批量安全清理**：
   - `pub struct UserOrphanCleanCandidate { pub name: String, pub path: String }`
   - `pub struct BatchOrphanCleanSummary { pub removed: Vec<String>, pub skipped: Vec<(String, String)>, pub failed: Vec<(String, String)> }`
   - `pub fn collect_user_orphan_cleanup_candidates(items: &[ExtensionItem]) -> Vec<UserOrphanCleanCandidate>`：严格限定 `item.orphan_residual && item.is_removable() && !item.is_system_scope()`（即仅 `~/Library/QuickLook`、`~/Library/Spotlight`、`~/Library/Input Methods` 直接子项，绝不自动批量触碰 `/Library/` 系统级目录），并按路径去重。
   - `pub fn batch_remove_user_orphan_extensions(items: &[ExtensionItem]) -> BatchOrphanCleanSummary`：逐项复用现有 `remove_standalone_extension` 安全链（自动拒绝软链与运行中输入法、移入废纸篓可逆），汇总移除/跳过/失败统计。

### 2.2 桌面端 UI (`src/views/extensions_view/ops_ui.rs` + `src/views/extensions_view.rs` 极简接线)
- 使用模块内 `thread_local!` 状态机管理：
  - `toggling_identifier: Option<String>`；
  - `orphan_batch_confirm_open: bool`、`orphan_batch_busy: bool`。
- **AppPlugin 行尾一键启停**：
  - 在 `render_extension_item_row` 行尾为满足 `is_toggleable_app_plugin(e)` 的扩展渲染紧凑按钮「停用 / Disable」或「启用 / Enable」（`whitespace_nowrap()` + `flex_shrink_0()`）；
  - 点击后异步调用 `toggle_app_plugin`，成功后刷新扩展列表、记录 `HistoryKind::Config` 历史并 Toast 提示。
- **顶部用户级孤儿批量清理入口与内联确认条**：
  - 当 `collect_user_orphan_cleanup_candidates(all)` 非空时，在扩展中心工具栏展示「批量清理用户孤儿 (N) / Clean User Orphans (N)」按钮；
  - 点击后展开内联确认提示条（列出待移入废纸篓的条目数量与前 5 项名称，明确说明仅限用户目录且移入废纸篓可恢复），提供「确认清理 / Confirm」与「取消 / Cancel」；
  - 确认后异步执行 `batch_remove_user_orphan_extensions`，成功后刷新扩展列表、记录 `HistoryKind::Clean` 历史并 Toast 反馈移除/跳过数量。
- **中英文 i18n**：所有新增文案通过 `pick_for(loc, zh, en)` 双语对齐。

## 3. 安全与技术护栏
- 严禁对 `com.apple.*` 执行 `pluginkit` 开关操作；严禁批量清理 `/Library/` 系统级扩展。
- 所有新增逻辑拆入 `ops.rs` 与 `ops_ui.rs`，`src/views/extensions_view.rs`（当前 729 行）仅做 ≤ 15 行最小接线，严格 ≤ 800 行。
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()`。

## 4. 验收标准
- 核心单测覆盖：`is_valid_pluginkit_identifier` 拦截非法字符/选项注入/`com.apple.*`、`is_toggleable_app_plugin` 与 `is_app_plugin_enabled` 分类判定、`collect_user_orphan_cleanup_candidates` 严格过滤系统级/非孤儿/不可移除项并去重、`toggle_app_plugin` 安全拦截分支。
- `cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace` 与 `./scripts/verify_guards.sh` 全绿。
- Zero-Hijack `--nav startup`（切至系统扩展）中英文深浅色模式渲染无溢出。
