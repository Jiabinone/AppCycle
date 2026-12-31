# Ticket 01: 运行监控打开文件/卷宗锁定透视与单进程家族直达检视

## 目标
基于 [Spec](../../specs/runtime-open-files-and-single-proc-inspector.md)，为「运行监控 -> 应用家族」补齐进程打开文件句柄与 `/Volumes/` 外置卷宗锁定透视能力，并支持单进程应用家族一键打开内联检视抽屉。

## 仅允许修改/新建的文件（owned_paths）
- 新建 `crates/appcycle-core/src/runtime/open_files.rs`
- 修改 `crates/appcycle-core/src/runtime.rs`（仅加 `pub mod open_files;` 与 `pub use` 重导出）
- 新建 `src/views/runtime_page/open_files_panel.rs`
- 修改 `src/views/runtime_page/focus_freeze.rs`（挂载 `open_files_panel` 并在内联检视抽屉底部接入打开文件区，切换/关闭检视时同步重置状态）
- 修改 `src/views/runtime_family_row.rs`（为 `process_count == 1` 的单进程家族增加「检视 / Inspect」触发按钮与底部内联抽屉挂载）
- 规格与工单文档：`docs/specs/runtime-open-files-and-single-proc-inspector.md`、`docs/tickets/runtime-open-files-and-single-proc-inspector/01-runtime-open-files-and-single-proc-inspector.md`

## 实施步骤
1. **核心层 (`crates/appcycle-core/src/runtime/open_files.rs`)**：
   - 实现 `OpenFileCategory`、`OpenFileEntry`、`ProcessOpenFilesSummary`、`parse_lsof_field_output`、`inspect_process_open_files`、`format_open_files_markdown`；
   - 在 `runtime.rs` 导出上述公开符号；
   - 编写完整单元测试（覆盖 `/Volumes/` 优先排序、分类计数、去重、截断、畸形输入与双语 Markdown 转义，不依赖宿主机真实进程状态）。
2. **UI 层 (`open_files_panel.rs` + `focus_freeze.rs` + `runtime_family_row.rs`)**：
   - 在 `open_files_panel.rs` 使用 `thread_local!` 管理异步加载态，接入后台 `inspect_process_open_files(pid, 40)`、卷宗锁定高亮徽章、Finder 定位（`reveal_in_finder`）与一键复制 Markdown；
   - 在 `focus_freeze.rs` 的 `render_process_inspector_drawer` 底部挂载 `self.render_open_files_section(detail.pid, &detail.name, cx)`，并在切换/关闭进程检视时调用 `open_files_panel::clear_open_files_state()`；
   - 在 `runtime_family_row.rs` 为单进程家族（`fam.process_count == 1`）添加「检视 / Inspect」按钮，点击调用 `this.toggle_process_inspector(m.pid, m.start_tvsec, cx)`，当 `focus_freeze::is_process_inspected(m.pid)` 时在卡片底部渲染 `self.render_process_inspector_drawer(m.pid, cx)`。
3. **验证与门禁**：
   - 运行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace` 与 `./scripts/verify_guards.sh`；
   - 确认所有改动文件严格 ≤ 800 行且生产代码零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。