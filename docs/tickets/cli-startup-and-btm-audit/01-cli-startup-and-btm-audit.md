# Ticket 01: cli-startup-and-btm-audit

## 目标
新增 `appcycle startup` 无头 CLI 子命令，补齐 AppCycle CLI 矩阵在 macOS 自启动（launchd）与后台任务（BTM）领域的审计、报告导出与安全启停能力。

## 严格范围（Owned Paths）
仅允许新建或修改以下文件：
- `docs/specs/cli-startup-and-btm-audit.md`
- `docs/tickets/cli-startup-and-btm-audit/01-cli-startup-and-btm-audit.md`
- `src/cli.rs`（仅注册 `cli_startup` 模块、`"startup"` 分支及帮助单测断言）
- `src/cli_startup.rs`（新建）
- `src/i18n/cli.rs`（在 `help_text` 中英文补充 `appcycle startup` 用法）

## 实施步骤
1. **新建 `src/cli_startup.rs`**：
   - 定义 `StartupCliOpts` 与 `parse_startup_args(rest: &[String], as_json: bool) -> Result<StartupCliOpts, String>`，复用 `crate::cli::validate_flags` 并严格拦截多余位置参数与全部互斥组合（`--json` vs `--markdown`、`--enabled` vs `--disabled`、`--disable` vs `--enable`、`--btm` 与 launchd 筛选/启停、`--zombies` 必须搭配 `--btm`）。
   - 实现纯函数 `filter_startup_items(items: Vec<StartupItem>, opts: &StartupCliOpts) -> Vec<StartupItem>` 与 `validate_toggle_target(items: &[StartupItem], label: &str, loc: Locale) -> Result<&StartupItem, String>`（强制仅允许 `StartupScope::UserAgent` 且非 `com.apple.` 前缀）。
   - 实现 `run_cli_startup(rest: &[String], as_json: bool) -> ExitCode`：
     - 覆盖 launchd 列表 / `--markdown` / `--json`；
     - 覆盖 `--btm` / `--zombies` / `--markdown` / `--json`；
     - 覆盖 `--disable <label>` / `--enable <label>` 幂等启停与 `--json` 结构化输出。
   - 编写完整单元测试（参数解析、互斥拒绝、过滤逻辑、用户/系统级启停安全护栏）。
2. **接线 `src/cli.rs` 与 `src/i18n/cli.rs`**：
   - `src/cli.rs` 顶部添加 `#[path = "cli_startup.rs"] mod cli_startup;`，`match first` 添加 `"startup" => Some(cli_startup::run_cli_startup(rest, as_json)),`，单测 `help_text_switches_between_locales_and_lists_core_commands` 数组追加 `"appcycle startup"`。
   - `src/i18n/cli.rs` 在中英文 `help_text` 中追加 `appcycle startup` 说明（确保英文版不含中文字符）。

## 验收标准
- [ ] `src/cli_startup.rs` 所有单测通过，`src/cli.rs` 帮助单测通过；
- [ ] 所有改动文件 ≤ 800 行，生产代码零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`；
- [ ] `bash scripts/verify_guards.sh`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace` 全绿。
