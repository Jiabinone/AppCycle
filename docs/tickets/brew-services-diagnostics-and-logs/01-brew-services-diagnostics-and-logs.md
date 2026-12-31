# Ticket: brew-services-diagnostics-and-logs-01

## 目标
为 AppCycle 的 Homebrew 控制台（Brew Hub → 后台服务）补齐原生级服务排障闭环：免切终端直接解析服务 plist 与尾部日志并在内置折叠控制台查看，支持一键复制 Markdown 服务排障诊断单。

## 所属文件路径 (`owned_paths`)
- `crates/appcycle-core/src/brew_manage.rs`
- `crates/appcycle-core/src/brew_manage/diagnostics.rs`
- `src/views/brew_hub_view.rs`
- `src/views/brew_hub_view/service_logs.rs`
- `docs/specs/brew-services-diagnostics-and-logs.md`
- `docs/tickets/brew-services-diagnostics-and-logs/01-brew-services-diagnostics-and-logs.md`

## 实现步骤
1. 在 `crates/appcycle-core/src/brew_manage/diagnostics.rs` 实现：
   - `BrewServiceDiagnostics` 数据结构；
   - `parse_service_plist_bytes(bytes: &[u8])` 与 `inspect_brew_service_diagnostics(entry: &BrewServiceEntry)`（复用 `plist_safe` 安全读取 plist，缺失或非标准格式时优雅降级）；
   - `read_log_tail_safe(path: &Path, max_bytes: usize, max_lines: usize)`（拒绝 symlink / 非普通文件，大文件仅 `SeekFrom::End` 读取尾部并净化控制字符）；
   - `format_brew_service_diagnostics_markdown(diag: &BrewServiceDiagnostics, loc: Locale) -> String`；
   - `#[cfg(test)]` 完整单元测试（覆盖 plist 解析、大日志尾截断、symlink 拒绝、中英文 Markdown 输出）。
2. 在 `crates/appcycle-core/src/brew_manage.rs` 声明 `#[path = "brew_manage/diagnostics.rs"] pub mod diagnostics;`（注意保持文件 ≤ 800 行）。
3. 在 `src/views/brew_hub_view/service_logs.rs` 实现：
   - `AppCycleView::trigger_brew_service_logs(&mut self, entry: BrewServiceEntry, cx: &mut Context<Self>)`：后台采集诊断与尾部日志，通过 `append_console_block` 写入折叠控制台，自动展开 `self.roadmap.console_open = true` 并给出双语 Toast；
   - `AppCycleView::trigger_copy_brew_service_diag(&mut self, entry: BrewServiceEntry, cx: &mut Context<Self>)`：后台生成 Markdown 诊断单并复制到剪贴板；
   - `AppCycleView::render_brew_service_diag_buttons(&self, idx: usize, svc: &BrewServiceEntry, cx: &mut Context<Self>) -> AnyElement`：渲染「日志 / Logs」与「诊断 / Diag」两枚紧凑按钮（带 `whitespace_nowrap()`、`flex_shrink_0()` 与 hover 态）。
4. 在 `src/views/brew_hub_view.rs` 声明 `#[path = "brew_hub_view/service_logs.rs"] mod service_logs;` 并在 `BrewHubFilter::Services` 行尾按钮组中挂载 `self.render_brew_service_diag_buttons(i, svc, cx)`（确保 `brew_hub_view.rs` ≤ 800 行）。

## 验收标准
- [ ] `crates/appcycle-core/src/brew_manage/diagnostics.rs` 全部单测通过，覆盖 plist 解析、大文件尾读、symlink 拒绝与双语 Markdown。
- [ ] 无 `.unwrap()` / `.expect()` / `panic!()` 于生产代码；零新增外部依赖；所有修改文件 ≤ 800 行。
- [ ] 通过 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`./scripts/verify_guards.sh` 及定向测试。
- [ ] UI 视觉规范：中英文模式下服务行按钮无折行截断，深浅色主题对比度清晰。
