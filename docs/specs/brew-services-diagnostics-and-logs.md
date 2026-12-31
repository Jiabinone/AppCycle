# Spec: Homebrew 后台服务 plist 诊断、尾部日志直览与诊断单复制

## 1. 背景与痛点
macOS 开发者高频使用 `brew services` 运行 PostgreSQL、Redis、MySQL、Nginx、Ollama 等本地后台服务。当服务状态异常（`error` / `stopped`）或端口/配置行为不符合预期时，目前 Brew Hub 仅支持「启动 / 停止 / 重启」，无法直接查看该服务对应的 `launchd` plist 启动参数、工作目录以及 stdout/stderr 尾部日志，开发者仍需切回终端手动查找路径并 `tail` 日志。

## 2. 目标与范围
1. **Core 领域层 (`crates/appcycle-core/src/brew_manage/diagnostics.rs`)**：
   - 新增只读结构体 `BrewServiceDiagnostics`：包含 `service_name`、`status`、`user`、`plist_path`、`program_arguments`、`working_directory`、`run_at_load`、`keep_alive`、`stdout_path`、`stderr_path`、`stdout_tail`、`stderr_tail`、`error_hint`。
   - **安全 plist 解析**：复用 `crate::plist_safe` 读取并解析服务 `.plist`（严禁符号链接越界、FIFO 阻塞与超大文件；兼容 XML/bplist；对缺失或不可读 plist 优雅降级不报错崩溃）。
   - **安全尾部日志限流读取**：实现 `read_log_tail_safe(path: &Path, max_bytes: usize, max_lines: usize) -> Result<String, String>`，使用 `symlink_metadata` 校验非符号链接常规文件，若文件超过 `max_bytes`（默认 8 KiB）则 `SeekFrom::End(-(max_bytes as i64))` 仅读取尾部，按行截取最后 `max_lines`（默认 40 行），并通过 `crate::plist_safe::sanitize_terminal_text` 或等效控制字符净化逻辑清除 ANSI/OSC 转义序列，防止大日志 OOM 或终端注入。
   - **一键诊断单格式化**：提供 `format_brew_service_diagnostics_markdown(diag: &BrewServiceDiagnostics, loc: Locale) -> String`，生成可直接粘贴给同事或 AI 排障的 Markdown 诊断摘要（含状态、命令、工作目录、日志路径与尾部日志代码块）。
   - 在 `crates/appcycle-core/src/brew_manage.rs` 中仅增加 `#[path = "brew_manage/diagnostics.rs"] pub mod diagnostics;` 与必要 re-export（严守 ≤ 800 行）。
2. **UI 接入 (`src/views/brew_hub_view/service_logs.rs` + 最小接入 `src/views/brew_hub_view.rs`)**：
   - 在 Brew Hub「后台服务（Services）」每一行操作区新增紧凑按钮：「日志 / Logs」与「复制诊断 / Copy Diag」（均 `whitespace_nowrap()`、`flex_shrink_0()`，避免窄窗折行）。
   - 点击「日志 / Logs」后，在后台线程调用 `inspect_brew_service_diagnostics`，将结构化诊断摘要与 stdout/stderr 尾部日志通过 `appcycle_core::console_log::append_console_block` 写入 Brew Hub 现有内置折叠控制台，自动展开 `self.roadmap.console_open = true`，并弹出双语 Toast 提示（若日志路径存在且可读，提示已载入尾部日志；否则提示仅载入 plist 参数）。
   - 点击「复制诊断 / Copy Diag」后，在后台生成 Markdown 诊断单并写入剪贴板（`appcycle_core::process::copy_to_clipboard`），弹出双语成功/失败 Toast。
   - 不改动 `src/views/roadmap_state.rs`、`src/views/mod.rs` 或 `src/app_view.rs`。

## 3. 安全与硬性红线
- 零新增外部 crate；生产代码严禁 `.unwrap()` / `.expect()` / `panic!()`。
- 日志与 plist 读取均为纯只读操作，严格校验常规文件且拒绝符号链接，单次日志读取上限 ≤ 8 KiB。
- 中英文双语文案完整对齐（使用 `pick_for(loc, zh, en)`）。
- 所有修改文件严格 ≤ 800 行。

## 4. 验证方案
- 单元测试覆盖：plist 字段解析（XML plist 含 `ProgramArguments` / `StandardOutPath` / `StandardErrorPath` / `WorkingDirectory` / `RunAtLoad` / `KeepAlive`）、尾部日志限流截取（> 8 KiB 文件仅取尾部 + 行数上限 + 拒绝 symlink）、中英文 Markdown 诊断单输出格式。
- 执行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core brew_manage` 与 `./scripts/verify_guards.sh`。
