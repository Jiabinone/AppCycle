# Ticket 01: launchd 自启动深度检视器与日志尾部直览

- **ID**: `startup-launchd-inspector-and-logs-01`
- **Spec**: `docs/specs/startup-launchd-inspector-and-logs.md`
- **Owned Paths**:
  - `crates/appcycle-core/src/startup.rs`
  - `crates/appcycle-core/src/startup/logs.rs`
  - `src/views/startup_page.rs`
  - `src/views/startup_page/inspector_drawer.rs`
  - `docs/specs/startup-launchd-inspector-and-logs.md`
  - `docs/tickets/startup-launchd-inspector-and-logs/01-startup-launchd-inspector-and-logs.md`

## 实施步骤
1. **核心日志与排障引擎**
   - 新建 `crates/appcycle-core/src/startup/logs.rs`：
     - 定义 `LogTailStatus`、`LaunchdLogTail`、`StartupDetailSnapshot`；
     - 实现 `read_launchd_log_tail(raw_path: &str, max_lines: usize, max_bytes: usize) -> LaunchdLogTail`（`symlink_metadata` 严格校验常规文件，拦截 symlink/目录/`..`/控制字符；`SeekFrom::End` 有界尾部读取，UTF-8 容错解码与控制字符清洗）；
     - 实现 `inspect_startup_item_with_logs(plist_path: &Path, max_lines: usize) -> Result<StartupDetailSnapshot, String>`（复用 `super::audit::inspect_startup_plist`）；
     - 实现 `format_startup_detail_markdown(snapshot: &StartupDetailSnapshot, loc: Locale) -> String`；
     - 编写完整单元测试（至少 6 个用例覆盖安全拦截、大文件尾部截断、缺省/不存在态、双语 Markdown）。
   - 在 `crates/appcycle-core/src/startup.rs` 顶部仅添加 `pub mod logs;`（确认文件 ≤ 800 行）。
2. **UI 行内检视抽屉**
   - 新建 `src/views/startup_page/inspector_drawer.rs`：
     - 使用模块内轻量状态管理当前展开项、加载态、结果缓存与日志页签（`Stdout` / `Stderr`），不触碰 `src/app_view.rs`；
     - 在 `impl AppCycleView` 中实现 `render_startup_inspect_btn`、`render_startup_inspector_drawer` 及异步加载/刷新/复制/Finder 定位动作；
     - 中英文双语文案完整覆盖，所有按钮使用 `whitespace_nowrap()`，深浅色对比度清晰。
   - 在 `src/views/startup_page.rs` 仅添加 `mod inspector_drawer;` 并在条目行尾挂载「检视 / Inspect」按钮、条目下方条件渲染展开抽屉（主文件严格 ≤ 800 行）。
3. **验证门禁**
   - 运行 `./scripts/verify_guards.sh`；
   - 运行定向与核心测试：`APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings` 与 `cargo test --locked -p appcycle-core startup`、`cargo test --locked --bin appcycle`。
