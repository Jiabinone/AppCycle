# Spec: 运行监控进程深度检视升级 — 打开文件句柄/卷宗锁定透视与单进程家族直达检视

## 1. 背景与痛点
1. 在 macOS 上排查「外置硬盘无法安全推出」「文件夹无法删除」「某进程句柄泄漏或锁死数据库/日志文件」时，重度用户和开发者只能切回终端反复执行 `lsof -p <pid>`；
2. 目前 `运行监控 -> 应用家族` 的进程内联检视抽屉（`src/views/runtime_page/focus_freeze.rs`）仅展示命令行参数与工作目录（`argv` / `cwd`），缺少对进程当前打开文件句柄、外置卷宗（`/Volumes/...`）占用与 Socket/管道数量的透视；
3. 同时，单进程应用家族（`process_count == 1`）当前不可展开，无法打开内联检视器查看其命令行、工作目录与打开文件（对应挂账 #68）。

## 2. 目标能力
### 2.1 核心领域层 (`crates/appcycle-core/src/runtime/open_files.rs`)
在 `crates/appcycle-core/src/runtime.rs` 仅新增模块挂载与最小重导出：
`pub mod open_files;`
`pub use open_files::{OpenFileCategory, OpenFileEntry, ProcessOpenFilesSummary, format_open_files_markdown, inspect_process_open_files, parse_lsof_field_output};`

1. **数据结构**：
   - `OpenFileCategory`: `Volume`（命中 `/Volumes/`）、`UserFile`（用户主目录非缓存常规文件）、`CacheOrLog`（`Caches`/`Logs`/`.log`/`.tmp`/`/tmp`）、`System`（其他路径）、`SocketOrPipe`（IPv4/IPv6/unix/PIPE/KQUEUE 等）。
   - `OpenFileEntry`: `{ pub fd: String, pub file_type: String, pub path: String, pub category: OpenFileCategory }`。
   - `ProcessOpenFilesSummary`: `{ pub pid: u32, pub total_fds: usize, pub regular_file_count: usize, pub volume_lock_count: usize, pub socket_or_pipe_count: usize, pub entries: Vec<OpenFileEntry>, pub truncated: bool }`。
2. **纯解析引擎 `parse_lsof_field_output(pid: u32, raw: &str, max_entries: usize) -> ProcessOpenFilesSummary`**：
   - 解析 `/usr/sbin/lsof -n -P -p <pid> -F ftn` 标准机器可读字段流（`f<fd>`、`t<type>`、`n<name>`）；
   - 自动统计总句柄数、常规文件数（`REG`/`DIR`）、外置卷宗锁定数（`path.starts_with("/Volumes/")`）、Socket/管道数（`IPv4`/`IPv6`/`unix`/`PIPE`/`FIFO`）；
   - `entries` 仅收录具有可读路径或网络端点的有效句柄（去重 `(fd, path)`），并按排障价值稳定排序：`Volume` > `UserFile` > `CacheOrLog` > `SocketOrPipe` > `System`，超出 `max_entries`（UI 默认 40）时截断并置 `truncated = true`。
3. **只读系统查询 `inspect_process_open_files(pid: u32, max_entries: usize) -> Result<ProcessOpenFilesSummary, String>`**：
   - 校验 `pid > 0`；使用绝对路径 `/usr/sbin/lsof -n -P -p <pid> -F ftn`（带 `-w` 抑制警告，只读无副作用）；
   - 若进程已退出或权限不足返回双语友好错误提示，不 panic。
4. **Markdown 报告 `format_open_files_markdown(summary: &ProcessOpenFilesSummary, proc_name: &str, loc: Locale) -> String`**：
   - 输出包含进程名、PID、总句柄数、外置卷宗锁定数与 Markdown 表格（已对单元格管道符/换行做安全转义），支持一键复制到剪贴板。

### 2.2 桌面端 UI
1. **独立子面板 `src/views/runtime_page/open_files_panel.rs`**（由 `src/views/runtime_page/focus_freeze.rs` 挂载 `mod open_files_panel;`）：
   - 使用模块内 `thread_local!` 缓存当前按需探测的 `OpenFilesState { pid, seq, load }`（与 `INSPECTED_PROC` 联动，切换或关闭检视进程时自动重置，零改动 `roadmap_state.rs`）；
   - 在内联检视抽屉底部新增「打开文件与卷宗 / Open Files & Volumes」按需区：
     - 初始为轻量按钮「扫描打开文件 / Scan Open Files」，点击后在后台线程执行 `inspect_process_open_files(pid, 40)`，避免默认打开检视器产生额外开销；
     - 加载完成后展示紧凑统计徽章（总句柄 / 文件 / 卷宗锁定 / Socket），若 `volume_lock_count > 0` 以醒目 `warning` 语义徽章高亮提示；
     - 列表展示前若干关键打开文件（路径缩短为 `~` 显示），常规文件/卷宗行支持一键「定位 / Reveal」调用 `reveal_in_finder`；顶部提供「重新扫描 / Refresh」与「复制句柄清单 / Copy FDs」按钮。
2. **单进程家族直达检视 (`src/views/runtime_family_row.rs`)**：
   - 当 `fam.process_count == 1` 且 `fam.members.first()` 存在时，在家族主行右侧操作栏补充紧凑「检视 / Inspect」按钮（高亮当前已检视态）；
   - 当该单进程被选中检视时，直接在家族卡片底部渲染内联进程检视抽屉（复用 `render_process_inspector_drawer`，同时包含命令行、工作目录与打开文件/卷宗面板）。
3. **中英文 i18n**：全部新增按钮、徽章、空态与 Toast 通过 `pick_for(loc, zh, en)` 完整双语对齐。

## 3. 安全与技术护栏
- 仅使用绝对路径 `/usr/sbin/lsof`，严格传递数组参数，禁止经由 shell 拼接命令。
- 生产代码（`#[cfg(test)]` 之前）严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- `crates/appcycle-core/src/runtime.rs`（761 行）、`src/views/runtime_page/focus_freeze.rs`（524 行）、`src/views/runtime_family_row.rs`（564 行）均须严格 ≤ 800 行，新逻辑集中在新建的 `open_files.rs` 与 `open_files_panel.rs`。
- 严禁修改 `src/views/mod.rs`、`src/views/roadmap_state.rs`、`src/views/runtime_page.rs` 及任何 `cli_runtime*` 文件。

## 4. 验收标准
- 核心单测覆盖：`parse_lsof_field_output` 对外置卷宗 `/Volumes/` 优先排序与计数、用户文件/缓存日志/Socket 分类、重复 `(fd, path)` 去重、`max_entries` 截断标记、空/畸形输入容错、`format_open_files_markdown` 表格转义与双语输出。
- `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace` 与 `./scripts/verify_guards.sh` 全绿。
- Zero-Hijack `--nav runtime` 中英文与深浅色模式下，单进程家族「检视」按钮与打开文件面板排版无溢出或遮挡。