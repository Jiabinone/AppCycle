# Spec: launchd 自启动深度检视器与日志尾部直览 (`startup-launchd-inspector-and-logs`)

## 1. 背景与痛点
当前「自启动管理 → launchd」页面仅支持开关启停、删除与将 plist 摘要复制到剪贴板。当开发者排查后台守护进程反复拉起失败、定时任务未按预期执行或未知 `LaunchAgent` 实际执行的命令与报错时，仍需复制内容到外部编辑器再手工查找并 `tail` 对应的 `StandardOutPath` / `StandardErrorPath` 日志。

## 2. 目标与范围
1. **核心层安全日志读取与排障快照（`crates/appcycle-core/src/startup/logs.rs`）**：
   - 在 `crates/appcycle-core/src/startup.rs` 新增 1 行 `pub mod logs;`（保持文件 ≤ 792 行）。
   - 复用 `startup::audit::inspect_startup_plist(Path)` 解析 `StartupPlistInspection`，并结合 `stdout_path` / `stderr_path` 组装 `StartupDetailSnapshot`：
     - `inspection: StartupPlistInspection`
     - `stdout_tail: Option<LaunchdLogTail>`
     - `stderr_tail: Option<LaunchdLogTail>`
   - 提供 `read_launchd_log_tail(raw_path: &str, max_lines: usize, max_bytes: usize) -> LaunchdLogTail`：
     - 支持 `~` 展开但**仅允许绝对路径且严禁 `..` 路径穿越、控制字符与符号链接**（使用 `symlink_metadata` 校验常规文件，拒绝目录/FIFO/设备文件，防止挂起或越权读取）；
     - 从文件尾部最多读取 `max_bytes`（默认 64 KiB）并截取最后 `max_lines`（默认 40 行），彻底避免读取数 GB 大日志导致 OOM；
     - 对每行调用 `sanitize_terminal_text`（或去除不可见控制字符）保证安全渲染；
     - 区分状态枚举 `LogTailStatus::{Ok, NotConfigured, NotFound, PermissionDenied, UnsafePath, ReadError(String)}` 并附带文件总字节数 `file_size_bytes` 与截断标记 `truncated`。
   - 提供纯函数 `format_startup_detail_markdown(&StartupDetailSnapshot, Locale) -> String`，一键生成包含启动命令、触发策略、工作目录与 stdout/stderr 尾部日志的完整排障 Markdown。
2. **UI 层行内展开检视抽屉（`src/views/startup_page/inspector_drawer.rs`）**：
   - 在 `src/views/startup_page.rs` 新增 `mod inspector_drawer;` 及行尾轻量「检视 / Inspect」按钮与行内抽屉渲染调用（主文件增量 ≤ 18 行，严控 ≤ 750 行）。
   - 抽屉状态（当前展开的 `plist_path`、异步加载态、缓存结果、`stdout`/`stderr` 切换标签）采用模块内局部 `Mutex` 状态（与 `cleanup_page/peek_drawer.rs` 同构），**不修改 `src/app_view.rs`**。
   - 展开后卡片式展示：
     - **触发策略胶囊**：`RunAtLoad`、`KeepAlive`、`StartInterval`、`StartCalendarInterval`、工作目录；
     - **启动命令行**：等宽代码块 + 「复制命令 / Copy Cmd」按钮；
     - **日志尾部预览**：提供 `stdout` / `stderr` 切换胶囊（带路径显示与文件大小）、只读等宽滚动日志框（最多 180px 高）、空态/无权限/未配置友好双语提示，以及「刷新日志 / Refresh」「定位日志 / Reveal」「复制排障单 / Copy Diag」操作按钮；
     - 全部按钮加 `whitespace_nowrap()`，深浅色模式与中英文双语完整适配。

## 3. 安全与非目标
- 全程只读，严禁修改或截断用户日志文件；
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`；
- 零新增外部 crate 依赖；
- 不修改 `src/app_view.rs`、`crates/appcycle-core/src/lib.rs`。

## 4. 验收标准
- `crates/appcycle-core/src/startup/logs.rs` 覆盖单测：正常尾部读取与 `max_bytes`/`max_lines` 截断、符号链接/目录/`..` 路径拒绝、文件不存在状态、控制字符清理、中英文 Markdown 排障单生成；
- `./scripts/verify_guards.sh`、`cargo clippy`、`cargo test` 全绿；
- `--nav startup`（zh-Hans/en、dark/light）视觉无溢出、无截断。
