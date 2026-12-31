# Ticket: brew-hub-brewfile-uses-01

## 目标
为 AppCycle 的 Homebrew 控制台补齐确定性 `Brewfile` 一键复制/导出（`0o600` 原子写入）以及 Formula 反向依赖查询（`brew uses --installed`），提升 Homebrew 备份与安全清理体验。

## 范围与拥有文件 (`owned_paths`)
- `crates/appcycle-core/src/brew_manage.rs`
- `src/views/brew_hub_extra.rs`
- `src/views/brew_hub_view.rs`
- `docs/specs/brew-hub-brewfile-uses.md`
- `docs/tickets/brew-hub-brewfile-uses/01-brew-hub-brewfile-uses.md`

## 实施步骤
1. 在 `crates/appcycle-core/src/brew_manage.rs` 中：
   - 实现 `format_brewfile_from_inventory(inv: &BrewInventory) -> String`（过滤核心 Tap、按 `tap` / `brew` / `cask` 分段排序去重，并校验 `is_valid_tap_name` / `is_valid_brew_package_name`）；
   - 实现 `export_brewfile_to_dir(inv, dir)` 与 `export_brewfile_to_downloads(inv)`（通过 `crate::fs_utils::write_file_atomic_nofollow(..., 0o600)` 导出）；
   - 实现 `parse_brew_uses_output(output: &str) -> Vec<String>` 与 `inspect_brew_reverse_deps(formula: &str) -> Result<Vec<String>, String>`（校验合法包名后执行 `brew uses --installed -- <formula>` 并记录到 `console_log`）。
2. 在 `src/views/brew_hub_extra.rs` 中：
   - 新增 `render_brewfile_export_actions(&self, inv: &BrewInventory, cx)`，提供「复制 Brewfile」与「导出 Brewfile」按钮（复制调用 `copy_text_to_clipboard`，导出异步写入 `~/Downloads` 并记录 `HistoryKind::Config`）；
   - 新增 `trigger_inspect_brew_uses(&mut self, pkg: String, cx)` 与 `render_brew_uses_button(&self, idx: usize, pkg: &str, is_cask: bool, cx) -> Option<AnyElement>`，点击后后台查询并在 Toast 中展示反向依赖包列表摘要（双语）。
3. 在 `src/views/brew_hub_view.rs` 中做极简接线（严格控制总行数 `<= 780` 行）：
   - 在顶部工具栏挂载 `self.render_brewfile_export_actions(inv, cx)`；
   - 在 `render_removable` 卸载按钮左侧通过 `.children(self.render_brew_uses_button(i, &pkg_c, is_cask, cx))` 挂载 Formula 反向依赖查询按钮。
4. 在 `crates/appcycle-core/src/brew_manage.rs` 新增 `#[cfg(test)] mod tests`，覆盖 Brewfile 格式化、原子导出、反向依赖输出解析及非法包名拦截。

## 验收检查
- 生产代码无 `.unwrap()`、`.expect()`、`panic!()`、`xattr`，所有修改文件均严格 `<= 800` 行（尤其 `brew_hub_view.rs`）。
- `./scripts/verify_guards.sh` 与 `./scripts/check.sh` 全部通过。
- Zero-Hijack 启动 `--nav discover`（中英文深浅色）确认页面排版克制、无溢出。