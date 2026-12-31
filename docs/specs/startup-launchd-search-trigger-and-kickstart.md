# Spec: Launchd 自启动升级：实时检索、触发类型快筛与一键安全重载 `kickstart` (`startup-launchd-search-trigger-and-kickstart`)

## 1. 背景与痛点
macOS 开发者机器上通常存在 40–80 个 `LaunchAgents` 与 `LaunchDaemons`（Homebrew 后台服务、IDE 助手、VPN、云盘同步、定时脚本等）。当前 AppCycle 的「自启动 → Launchd」页签存在三个明显效率短板：
1. **缺少实时关键词搜索**：Extensions、BTM、BrewHub 与 Runtime 均已具备原生 IME 内联搜索框，唯独 Launchd 主列表没有搜索框，只能肉眼滚动查找；
2. **无法按触发机制筛选**：用户难以一眼区分哪些条目是「开机自启 (`RunAtLoad`)」、哪些是「定时计划 (`StartInterval` / `StartCalendarInterval`)」、哪些是「守护保活 (`KeepAlive`)」、哪些是「路径监听 (`WatchPaths` / `QueueDirectories`)」；
3. **缺少安全一键重载**：当用户级 LaunchAgent 配置变更或后台假死时，目前只能先关闭再重新开启，或手动切到终端敲 `launchctl kickstart -k gui/$(id -u)/<label>`。

## 2. 目标与边界
- **原生 IME 实时搜索**：复用现有 `InlineSearchKind` 机制新增 `InlineSearchKind::Startup`，支持按 `label`、`program`、`path` 与关联应用名模糊匹配（大小写不敏感），支持中文 IME、光标编辑与 `Esc` 清空。
- **触发类型自动识别与快筛**：基于现有安全 plist 读取（`plist_safe::read_plist_dict_safe`）提取每条 Launchd 项的触发特征位（`RunAtLoad`、`Periodic`、`KeepAlive`、`WatchPath`），在 Launchd 筛选栏提供紧凑的触发类型胶囊筛选（与现有状态筛选 `StartupFilter` 与搜索词组合生效）。
- **用户级 Agent 一键安全重载 (`kickstart`)**：
  - 仅对**已启用且非受保护的用户级 `StartupScope::UserAgent`** 开放行尾「重载 / Reload」按钮；
  - 执行 `/bin/launchctl kickstart -k gui/<uid>/<label>`，严格复用 `is_valid_launchd_label` 与 `is_allowed_startup_plist` 双重白名单护栏（绝不触碰 `com.apple.*`、软链、路径穿越或系统级 `SystemDaemon`）；
  - 重载完成后刷新 Launchd 列表（更新新 PID）、记录 `HistoryKind::Config` 并弹出双语 Toast。
- **严格行数红线**：
  - `crates/appcycle-core/src/startup.rs` 当前 790 行，本票仅允许增加 **1 行** `pub mod control;`；
  - `src/views/startup_page.rs` 当前 740 行，仅做轻量接线（≤ 775 行），触发筛选状态、胶囊渲染与重载动作全部收敛到 `src/views/startup_page/trigger_filter.rs`。

## 3. 核心领域层设计 (`crates/appcycle-core/src/startup/control.rs`)
在 `crates/appcycle-core/src/startup.rs` 新增 `pub mod control;`。

### 3.1 触发类型模型与分类
- `StartupTriggerFilter` (`Copy, Clone, Debug, PartialEq, Eq, Default`)：
  - `All`
  - `RunAtLoad`（`RunAtLoad == true`）
  - `Periodic`（存在 `StartInterval` 或 `StartCalendarInterval`）
  - `KeepAlive`（存在 `KeepAlive` 且不为 `Boolean(false)`）
  - `WatchPath`（存在非空 `WatchPaths` 或 `QueueDirectories`）
- `StartupTriggerFlags` (`Copy, Clone, Debug, Default, PartialEq, Eq`)：
  - `pub run_at_load: bool`
  - `pub periodic: bool`
  - `pub keep_alive: bool`
  - `pub watch_path: bool`
  - 提供 `pub fn matches(self, filter: StartupTriggerFilter) -> bool`。
- 纯解析与批量索引接口：
  - `pub fn parse_trigger_flags_from_dict(dict: &plist::Dictionary) -> StartupTriggerFlags`（纯函数，易于单测）
  - `pub fn inspect_startup_trigger_flags(plist_path: &str) -> StartupTriggerFlags`（通过 `expand_home` + `plist_safe::read_plist_dict_safe` 安全读取，失败返回默认全 `false`）
  - `pub fn startup_item_matches_query(item: &StartupItem, linked_app_name: Option<&str>, query: &str) -> bool`（大小写不敏感匹配 `name` / `program` / `path` / `linked_app_name`）

### 3.2 安全重载 (`kickstart_user_agent`)
- `pub fn build_kickstart_target(uid: u32, label: &str) -> Result<String, String>`（校验 `is_valid_launchd_label(label)` 后返回 `gui/<uid>/<label>`）
- `pub fn kickstart_user_agent(item: &StartupItem) -> Result<String, String>`：
  1. 强护栏检查：仅允许 `item.scope == StartupScope::UserAgent`、`!item.protected`、`item.enabled`、`!item.missing_binary`；
  2. 展开路径并用 `super::is_allowed_startup_plist(&path)` 校验；
  3. 校验 `super::is_valid_launchd_label(&item.name)` 且排除 `com.apple.` 前缀；
  4. 通过 `unsafe { libc::geteuid() }`（或等价当前用户 UID 方式，复用 `appcycle-core` 已有 UID 获取模式，不新增依赖）拼装 `gui/<uid>/<label>`；
  5. 执行 `/bin/launchctl kickstart -k <target>`，成功返回双语提示，失败返回清洗后的 stderr 摘要。

## 4. 桌面端 UI 与搜索接线
1. **原生 IME 搜索接线**：
   - `src/views/roadmap_state.rs`：`InlineSearchKind` 新增 `Startup`，`RoadmapState` 新增 `pub(crate) startup_search: TextInputField` 并在 `inline_search_field` / `inline_search_field_mut` 映射；
   - `src/search_ime.rs` 与 `src/search_input.rs`：为 `InlineSearchKind::Startup` 补齐 `ActiveTextSlot` 路由与按键/Esc 路由（与其他 4 个 `InlineSearchKind` 保持完全一致）；
   - `src/views/extensions_search.rs`：新增 `pub(crate) fn render_startup_search_box(&self, cx: &mut Context<Self>) -> AnyElement`。
2. **触发筛选与重载模块 (`src/views/startup_page/trigger_filter.rs`)**：
   - 使用 `OnceLock<Mutex<StartupTriggerUiState>>` 缓存 `active_trigger: StartupTriggerFilter`、按 `plist_path` 缓存的 `HashMap<String, StartupTriggerFlags>`（避免每帧重复读盘）以及 `reloading_label: Option<String>`；
   - 提供 `render_trigger_filter_row`（5 枚紧凑胶囊：`全部 / 开机自启 / 定时计划 / 守护保活 / 路径监听` + 命中计数，带当前搜索/筛选重置提示）；
   - 提供 `render_kickstart_button(item, cx)`（仅对符合安全条件的 `UserAgent` 渲染 `↻ 重载 / ↻ Reload` 按钮，点击后后台执行 `kickstart_user_agent`，成功后触发刷新自启动列表、写 `HistoryKind::Config` 并弹 Toast）。
3. **`src/views/startup_page.rs` 轻量接线**：
   - 声明 `mod trigger_filter;`；
   - `filtered_startup_items` 联合应用 `self.startup_filter`、搜索词 `self.roadmap.startup_search.query` 与 `trigger_filter::current_trigger_filter()`；
   - 在页头操作区挂载 `self.render_startup_search_box(cx)`，在状态筛选行下方挂载 `self.render_trigger_filter_row(cx)`，并在每行操作区接入 `self.render_kickstart_button(item, cx)`。

## 5. 测试与验收标准
- **Core 单元测试 (`crates/appcycle-core/src/startup/control.rs`)**：
  - `parse_trigger_flags_from_dict` 覆盖 `RunAtLoad=true/false`、`StartInterval`、`StartCalendarInterval`、`KeepAlive=true/false/dict`、`WatchPaths`、`QueueDirectories`；
  - `startup_item_matches_query` 覆盖 label、program、path、关联应用名及空串/大小写不敏感匹配；
  - `build_kickstart_target` 覆盖合法 label 与非法注入 label（`-bad`、空串、含空格/斜杠）；
  - `kickstart_user_agent` 护栏测试：拒绝 `SystemDaemon`、`protected=true`、`enabled=false`、`missing_binary=true`、`com.apple.*` 与非法路径（不执行真实 `launchctl`）。
- **UI 单元测试 (`src/views/startup_page/trigger_filter.rs`)**：
  - 校验触发胶囊计数统计、重载按钮可见性判定规则及中英文标签完整性。
- **门禁**：`./scripts/verify_guards.sh`、`cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked` 全绿；`startup.rs` 与 `startup_page.rs` 严格 ≤ 800 行。
