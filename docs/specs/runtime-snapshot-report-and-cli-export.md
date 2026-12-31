# 运行监控（Runtime）内存与进程家族诊断报告导出及 CLI `--markdown` 支持

## 1. 背景与痛点
- 当前「运行监控」的本地端口雷达已支持浏览器直达与报告导出，但最核心的 **统一内存/Swap 态势、应用家族物理内存/CPU Top 榜与孤儿后台进程（Orphans）** 尚无一键诊断导出能力。
- 当 macOS 出现内存压力飙升、Swap 暴涨或后台孤儿进程异常占用时，开发者需要将当前运行态快照快速复制为结构化 Markdown 贴入 Issue/排查记录，或导出 JSON 快照用于前后对比；在自动化脚本与终端排查场景下，也需要 `appcycle ps --markdown` 直接输出可读诊断报告。

## 2. 目标与范围
### 2.1 核心领域层 (`crates/appcycle-core/src/runtime/report.rs`)
- 通过 `crates/appcycle-core/src/runtime.rs` 声明 `#[path = "runtime/report.rs"] mod report;` 并 `pub use` 导出，严禁修改 `lib.rs`，保持 `runtime.rs` ≤ 760 行。
- 定义 `RuntimeReportSummary`（`Serialize`），聚合：
  - 系统统一内存总量、已用量、使用率百分比、压力等级标签、App/Wired/Compressed 内存；
  - Swap 已用量、总量、缓存文件大小；
  - 活跃应用家族总数、总进程数、冻结家族数、孤儿进程总数与孤儿总物理占用字节数。
- 提供纯函数：
  - `summarize_runtime_snapshot(snap: &RuntimeSnapshot) -> RuntimeReportSummary`
  - `format_runtime_markdown(snap: &RuntimeSnapshot, sort_by_cpu: bool, only_orphans: bool, limit: usize, locale: Locale) -> String`
    - 输出中英双语 Markdown 诊断报告：标题与概览（统一内存/压力/Swap/活跃负载）、Top 应用家族表格（按物理内存或 CPU 降序，含进程数、物理内存、CPU%、冻结状态）、以及孤儿后台进程清单（含 PID、进程名、物理内存、CPU%、关联归属/路径）。
    - 对所有外部进程名、路径、Bundle ID 执行管道符 `|`、换行符与控制字符安全清洗（`sanitize_terminal_text` 及 Markdown 表格转义），防止表格错位或终端注入。
  - `export_runtime_json_to_downloads(snap: &RuntimeSnapshot) -> Result<PathBuf, String>`
    - 构造包含 `generated_at`、`summary: RuntimeReportSummary` 与 `snapshot: &RuntimeSnapshot` 的导出载荷，使用 `write_file_atomic_nofollow` 写入 `~/Downloads/AppCycle-Runtime-<YYYYMMDD-HHMMSS>.json` 并设置 `0o600` 权限（防符号链接穿越）。

### 2.2 桌面端 UI (`src/views/runtime_page.rs` & `src/views/runtime_page/report_actions.rs`)
- 在 `src/views/runtime_page.rs` 引入 `#[path = "runtime_page/report_actions.rs"] mod report_actions;`。
- 在 `render_runtime_sub_toolbar` 右侧（当 `cur != RuntimeSubTab::Ports` 时，紧邻排序切换按钮）新增两枚克制紧凑按钮（遵循 macOS 原生深浅色主题规范，不溢出、不换行挤压）：
  - **复制诊断 / Copy Report**：调用 `format_runtime_markdown(&self.runtime.snapshot, self.runtime.sort_by_cpu, cur == RuntimeSubTab::Orphans, 25, loc)` 并写入系统剪贴板，弹出双语 Toast。
  - **导出 JSON / Export JSON**：在后台线程调用 `export_runtime_json_to_downloads`，成功后记录 `HistoryKind::Config` 操作历史并弹出带短路径的双语 Toast。
- 保持 `src/views/runtime_page.rs` ≤ 580 行，绝不触碰 `src/views/roadmap_state.rs`。

### 2.3 CLI 接线 (`src/cli_runtime.rs`)
- 为 `appcycle ps` 新增 `--markdown` 布尔标志：
  - `validate_flags(rest, &["--orphans", "--cpu", "--json", "--markdown"], &["--limit"])`
  - 若同时传入 `--json` 与 `--markdown`，返回明确的双语互斥错误与 `ExitCode::FAILURE`。
  - 传入 `--markdown` 时，调用 `format_runtime_markdown(&snap, sort_cpu, only_orphans, limit, current_locale())` 并通过 `cli_println!` 安全输出（处理 `BrokenPipe`）。

## 3. 安全与质量红线
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- 零新增外部 crate，保持 `--locked` 可复现构建。
- 所有新增与修改文件严格 ≤ 800 行。
- 单元测试覆盖：
  1. 空快照与含冻结家族/孤儿进程快照的 `summarize_runtime_snapshot` 数值正确性；
  2. `format_runtime_markdown` 在中文/英文、按内存排序/按 CPU 排序、`only_orphans = true` 及特殊字符（`|`、`\n`、ANSI 控制符）转义场景下的输出校验；
  3. JSON 导出辅助逻辑的原子写入与 `0o600` 文件权限校验（使用临时目录，不污染用户真实 `~/Downloads`）；
  4. `cli_runtime` 中 `--markdown` 合法性及与 `--json` 互斥校验单元测试。
