# UI 红线拆分、弹窗 Esc 状态一致性与命令面板直达补齐

## 1. 背景与目标

本轮整理聚焦 UI 层的三处高频技术债与交互一致性缺口：
1. **800 行硬红线临近溢出**：`src/views/startup_page/inspector_drawer.rs` 已达 796 行，需拆出 `#[cfg(test)]` 单元测试子模块释放维护空间。
2. **弹窗关闭/重开状态残留不一致**：
   - `src/search_input.rs` 中按 `Esc` 关闭应用重置确认框（`reset_confirm_app_id`）时，未同步清理 `self.roadmap.reset_modal`；
   - `src/search_input.rs` 中按 `Esc` 关闭换机迁移弹窗（`self.roadmap.migration.open`）时，未同步调用 `self.clear_bundle_import_state()`；
   - `src/views/adopt_actions.rs` 的 `open_batch_adopt_modal` 重新打开批量接管弹窗时，未同步重置 `adopt_modal` 内的策略筛选状态。
3. **`⌘K` 命令面板直达入口补齐**：新近交付的三大高频工作台——「清理 → 二进制瘦身（UniversalSlim）」「运行监控 → 休眠拦截（SleepBlockers）」「设置 → 健康体检（SystemDoctor）」尚未接入全局命令面板，导致键盘极客无法通过 `⌘K` 一键直达。

## 2. 技术方案

### 2.1 `inspector_drawer.rs` 单测拆分
- 将 `src/views/startup_page/inspector_drawer.rs` 自 `#[cfg(test)]` 起的测试代码迁出至 `src/views/startup_page/inspector_drawer_tests.rs`；
- 在 `inspector_drawer.rs` 尾部保留：
  ```rust
  #[cfg(test)]
  #[path = "inspector_drawer_tests.rs"]
  mod tests;
  ```
- 拆分后 `inspector_drawer.rs` 降至 ≤ 690 行。

### 2.2 弹窗 Esc 与重开状态一致性
- **`src/search_input.rs`**：
  - 当 `key == "escape"` 触发关闭 `self.reset_confirm_app_id` 时，同步执行 `self.roadmap.reset_modal = None;`（与 Cancel/遮罩逻辑完全一致）；
  - 当 `key == "escape"` 关闭 `self.roadmap.migration.open`（且 `!self.roadmap.migration.installing`）时，同步调用 `self.clear_bundle_import_state();`。
- **`src/views/adopt_modal.rs` & `src/views/adopt_actions.rs`**：
  - 在 `adopt_modal.rs` 暴露轻量 crate 级辅助函数 `pub(crate) fn reset_adopt_strategy_filter() { plan_ui::reset_adopt_strategy_filter(); }`；
  - 在 `adopt_actions.rs` 的 `open_batch_adopt_modal` 中打开弹窗前调用 `crate::views::adopt_modal::reset_adopt_strategy_filter();`，确保每次重开批量接管中心均处于默认「全部」策略筛选态。

### 2.3 `⌘K` 命令面板补齐 3 枚直达工作台命令
- 在 `src/views/command_palette.rs` 的 `PaletteAction` 新增：
  - `OpenUniversalSlim`
  - `OpenSystemDoctor`
  （`OpenRuntimeTab(RuntimeSubTab::SleepBlockers, None)` 可直接复用既有变体 `OpenRuntimeTab`！）
- 在 `execute_palette_action` 中分别接线：
  - `PaletteAction::OpenUniversalSlim` → 切换至 `NavSection::Cleanup` 且 `self.roadmap.cleanup_tab = CleanupSubTab::UniversalSlim`，若尚未加载则触发扫描/刷新；
  - `PaletteAction::OpenSystemDoctor` → 切换至 `NavSection::Settings` 且 `self.roadmap.settings_tab = SettingsSubTab::SystemDoctor`，并触发健康体检刷新（若未在运行中）；
  - `PaletteAction::OpenRuntimeTab(RuntimeSubTab::SleepBlockers, None)` → 确认既有 `OpenRuntimeTab` 分支在切到 `SleepBlockers` 时自动调用 `self.trigger_refresh_sleep_blockers(cx)`（若尚未自动触发则一并补齐）。
- 在 `src/views/command_palette_actions.rs` 的 `PowerCmdSpec` 静态命令表补充 3 条中英文双语对齐且含高命中关键词的条目：
  1. **Universal 二进制批量瘦身 / Universal Binary Slimmer**（关键词：`slim universal macho arm64 x86_64 瘦身 二进制`）→ `PaletteAction::OpenUniversalSlim`
  2. **休眠拦截雷达 / Sleep Blockers Radar**（关键词：`sleep pmset caffeinate assertion blocker 休眠 拦截 唤醒`）→ `PaletteAction::OpenRuntimeTab(RuntimeSubTab::SleepBlockers, None)`
  3. **全机健康体检工作台 / System Doctor Dashboard**（关键词：`doctor health audit checkup 体检 健康 诊断`）→ `PaletteAction::OpenSystemDoctor`
- 补充单元测试：验证中英文关键词检索（如 `"slim"`、`"休眠"`、`"doctor"`、`"体检"`）均能精准命中上述 3 枚命令，且两个文件均严格 ≤ 800 行。

## 3. 验收标准

1. `src/views/startup_page/inspector_drawer.rs` ≤ 690 行，`src/views/command_palette.rs` 与 `src/views/command_palette_actions.rs` 均 ≤ 800 行，生产代码零 `.unwrap()` / `.expect()` / `panic!()`。
2. Esc 关闭重置弹窗与换机弹窗时状态彻底清理，重开批量接管弹窗自动重置筛选策略。
3. `⌘K` 命令面板中英文关键词搜索可精准命中「二进制瘦身」「休眠拦截」「健康体检」并正确跳转对应二级标签页。
4. 通过 `./scripts/verify_guards.sh`、`cargo clippy --locked --bin appcycle --all-targets -- -D warnings` 与定向单元测试。
