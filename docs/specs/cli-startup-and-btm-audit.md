# 无头 CLI 自启动与后台任务审计：`appcycle startup` 筛选、安全启停与报告导出

## 1. 背景与目标
AppCycle 的无头 CLI 矩阵已覆盖应用扫描、更新、清理、进程、端口、大文件、APFS 快照、空间趋势、安全审计、体检与瘦身，唯独缺失自启动与后台任务（launchd / BTM）子命令。开发者与 macOS 重度用户在排查开机变慢、清理残留后台代理或编写自动化巡检脚本时，迫切需要终端直出的 `appcycle startup` 闭环。

本需求新增 `appcycle startup` 子命令，直接复用 `appcycle-core` 现有 `startup`、`startup::audit`、`security_profile` 与 `security_profile::btm_report` 能力，提供零额外依赖的只读审计、报告导出与安全启停。

## 2. 命令规格
```text
appcycle startup [--broken] [--enabled] [--disabled] [--json | --markdown]
appcycle startup --btm [--zombies] [--json | --markdown]
appcycle startup --disable <label> [--json]
appcycle startup --enable <label> [--json]
```

### 2.1 参数与冲突校验规则
- 所有未知 `-*` 参数与多余位置参数必须立即报错并返回 `ExitCode::FAILURE`；
- 互斥规则（均显式报错拒绝，绝不静默忽略）：
  - `--json` 与 `--markdown` 不可同时指定；
  - `--enabled` 与 `--disabled` 不可同时指定；
  - `--disable` 与 `--enable` 不可同时指定；
  - `--btm` 与 `--broken` / `--enabled` / `--disabled` / `--disable` / `--enable` 互斥；
  - `--zombies` 仅允许与 `--btm` 搭配使用；
  - `--disable` / `--enable` 不可与 `--markdown` 或筛选标志（`--broken`/`--enabled`/`--disabled`）混用；
  - `--disable <label>` / `--enable <label>` 的 `<label>` 必须通过 `appcycle_core::startup::is_valid_launchd_label` 校验。

### 2.2 功能行为
1. **默认 launchd 列表模式（`appcycle startup`）**：
   - 调用 `appcycle_core::startup::scan_startup_items()`；
   - 按 `--broken`（`item.broken`）、`--enabled`（`item.enabled`）、`--disabled`（`!item.enabled`）过滤；
   - `--json`：输出 `serialize_pretty_json(&filtered)`；
   - `--markdown`：调用 `appcycle_core::startup::audit::format_startup_audit_markdown(&filtered, &scope_label, loc)` 输出标准 Markdown 审计报告；
   - 文本模式：输出双语汇总头（总数、启用数、破损数）与逐行列表（状态标签、作用域、label、程序路径，所有字符串经 `sanitize_terminal_text` 清洗）。
2. **BTM 后台任务审计模式（`appcycle startup --btm [--zombies]`）**：
   - 加载设置并扫描本机应用与 launchd 启动项，调用 `appcycle_core::security_profile::scan_btm_entries(&snap.apps, &startup_items)`；
   - 若传入 `--zombies`，仅保留 `entry.is_zombie` 项；
   - `--json`：输出结构化 JSON（含 `summary: summarize_btm_entries(&entries)` 与 `entries`）；
   - `--markdown`：调用 `appcycle_core::security_profile::btm_report::format_btm_audit_markdown(&entries, &scope_label, loc)`；
   - 文本模式：输出双语摘要（总计、允许、禁用、僵尸）及逐条明细。
3. **安全启停模式（`--disable <label>` / `--enable <label>`）**：
   - 扫描当前 `scan_startup_items()` 并按精确 `label` 查找匹配项；
   - **安全红线**：
     - 找不到匹配项 -> 报错返回 `ExitCode::FAILURE`；
     - 属于系统级受保护项（`item.scope != StartupScope::UserAgent` 或 `label.starts_with("com.apple.")`）-> 明确拒绝修改并返回 `ExitCode::FAILURE`（避免误操作需要提权或系统核心服务）；
     - 若目标状态已一致（如已禁用再次 `--disable`），幂等返回成功并在输出中标明 `changed: false`；
     - 否则调用 `appcycle_core::startup::toggle_startup_item(&item.path, &item.label, enable)`，支持 `--json` 输出 `{ label, action, changed, message }`。

## 3. 文件与模块边界
- `src/cli.rs`：新增 `#[path = "cli_startup.rs"] mod cli_startup;`、分发 `"startup" => Some(cli_startup::run_cli_startup(rest, as_json))` 及在帮助单测断言列表中加入 `"appcycle startup"`（保持 ≤ 710 行）；
- `src/cli_startup.rs`：新建独立子模块（约 320–450 行），承载选项解析、互斥校验、过滤函数、执行器、双语输出与完整单元测试；
- `src/i18n/cli.rs`：在 `help_text` 中英文帮助信息中补充 `appcycle startup` 一行说明（保持 ≤ 720 行）；
- 零改动 `crates/appcycle-core/` 与 UI 文件。

## 4. 安全与工程红线
- 使用 `cli_println!` 防止下游管道 `BrokenPipe` panic；
- 所有输出字符串经 `sanitize_terminal_text` 清洗防 ANSI 终端注入；
- 生产代码零 `.unwrap()`、`.expect()`、`panic!()`、`xattr`；
- 零新增外部 crate。

## 5. 测试验收标准
- `src/cli_startup.rs` 单元测试覆盖：
  - 参数解析（默认、`--broken`、`--enabled`、`--disabled`、`--btm --zombies`、`--markdown`、`--json`、`--disable com.example.agent`、`--enable=com.example.agent`）；
  - 所有互斥冲突与非法 label / 未知选项 / 多余位置参数的拒绝；
  - `filter_startup_items` 与 `resolve_toggle_target` 对用户级/系统级/`com.apple.*`/缺失项的安全拦截；
- `src/cli.rs` 既有 `help_text_switches_between_locales_and_lists_core_commands` 单测包含 `"appcycle startup"` 并全绿。
