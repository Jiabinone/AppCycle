# Ticket 01: UI 红线拆分、弹窗 Esc 状态一致性与命令面板直达补齐

- **Ticket ID**: `ui-modularize-esc-consistency-and-palette-01`
- **对应 Spec**: `docs/specs/ui-modularize-esc-consistency-and-palette.md`
- **类型**: 整理与加固（`is_cleanup: true`）
- **复杂度**: `standard`
- **是否涉及 UI**: `true`

## Owned Paths（严禁越界修改）
- `src/views/startup_page/inspector_drawer.rs`
- `src/views/startup_page/inspector_drawer_tests.rs`（新建）
- `src/search_input.rs`
- `src/views/adopt_modal.rs`
- `src/views/adopt_actions.rs`
- `src/views/command_palette.rs`
- `src/views/command_palette_actions.rs`
- `docs/specs/ui-modularize-esc-consistency-and-palette.md`
- `docs/tickets/ui-modularize-esc-consistency-and-palette/01-ui-modularize-esc-consistency-and-palette.md`

## 实施步骤

1. **拆分 `src/views/startup_page/inspector_drawer.rs` 单元测试**：
   - 将 `#[cfg(test)] mod tests` 内部实现移至 `src/views/startup_page/inspector_drawer_tests.rs`（顶部 `use super::*;`）；
   - 在 `inspector_drawer.rs` 尾部保留 `#[cfg(test)] #[path = "inspector_drawer_tests.rs"] mod tests;`；
   - 确认 `inspector_drawer.rs` 行数 ≤ 690 行。
2. **修复 `src/search_input.rs` Esc 关闭弹窗状态一致性**：
   - 在 `handle_key_down` 的 `key == "escape"` 分支中：
     - 将 `self.reset_confirm_app_id.take().is_some()` 拆出或在命中时同步执行 `self.roadmap.reset_modal = None;`；
     - 在关闭 `self.roadmap.migration.open` 时同步调用 `self.clear_bundle_import_state();`。
3. **修复 `open_batch_adopt_modal` 策略筛选重置**：
   - 在 `src/views/adopt_modal.rs` 暴露 `pub(crate) fn reset_adopt_strategy_filter() { plan_ui::reset_adopt_strategy_filter(); }`；
   - 在 `src/views/adopt_actions.rs` 的 `open_batch_adopt_modal` 中调用 `crate::views::adopt_modal::reset_adopt_strategy_filter();`。
4. **在 `⌘K` 命令面板补齐三大新工作台直达入口**：
   - 在 `src/views/command_palette.rs`：
     - 为 `PaletteAction` 增加 `OpenUniversalSlim` 与 `OpenSystemDoctor`；
     - 在 `execute_palette_action` 中分别跳转至 `CleanupSubTab::UniversalSlim`（并按需触发扫描）与 `SettingsSubTab::SystemDoctor`（并按需触发体检）；
     - 核对 `PaletteAction::OpenRuntimeTab(tab, query)` 分支：当 `tab == RuntimeSubTab::SleepBlockers` 时自动调用 `self.trigger_refresh_sleep_blockers(cx)`。
   - 在 `src/views/command_palette_actions.rs`：
     - 在静态命令表中追加「Universal 二进制批量瘦身 / Universal Binary Slimmer」「休眠拦截雷达 / Sleep Blockers Radar」「全机健康体检工作台 / System Doctor Dashboard」3 条双语命令与关键词；
     - 补充单元测试验证中英文关键词检索命中上述 3 个新命令；
     - 核对 `command_palette.rs` 与 `command_palette_actions.rs` 均严格 ≤ 800 行。

## 验证命令

```bash
./scripts/verify_guards.sh
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --bin appcycle --all-targets -- -D warnings
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle command_palette
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle inspector_drawer
```
