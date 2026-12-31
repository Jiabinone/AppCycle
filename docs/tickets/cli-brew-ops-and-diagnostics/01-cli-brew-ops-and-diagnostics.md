# Ticket 01: 无头 CLI Homebrew 深度运维与健康诊断升级 (`appcycle brew`)

## 目标
基于 [cli-brew-ops-and-diagnostics.md](../../specs/cli-brew-ops-and-diagnostics.md)，实现 `crates/appcycle-core/src/brew_manage/report.rs` 与 `src/cli_brew.rs`，升级 `appcycle brew` 无头运维能力，并更新 `src/cli.rs` 与 `src/i18n/cli.rs`。

## 允许修改文件 (`owned_paths`)
- `crates/appcycle-core/src/brew_manage.rs`
- `crates/appcycle-core/src/brew_manage/report.rs`（新建）
- `src/cli.rs`
- `src/cli_brew.rs`（新建）
- `src/i18n/cli.rs`
- `docs/specs/cli-brew-ops-and-diagnostics.md`
- `docs/tickets/cli-brew-ops-and-diagnostics/01-cli-brew-ops-and-diagnostics.md`

## 实施步骤
1. **Core 层 Markdown 报告模块**：
   - 新建 `crates/appcycle-core/src/brew_manage/report.rs`，实现：
     - `format_brew_inventory_markdown(&BrewInventory, Locale) -> String`
     - `format_brew_services_markdown(&[BrewServiceEntry], Option<&str>, Locale) -> String`
     - `format_brew_cleanup_preview_markdown(&BrewCleanupPreview, Locale) -> String`
   - 复用 `crate::fs_utils::escape_markdown_cell`、`crate::plist_safe::sanitize_terminal_text` 与 `crate::models::format_size`，补充中英文完整单元测试。
   - 在 `crates/appcycle-core/src/brew_manage.rs` 中仅增加 `#[path = "brew_manage/report.rs"] pub mod report;` 及对应 `pub use`。
2. **CLI 子命令实现**：
   - 新建 `src/cli_brew.rs`，定义结构化解析函数 `parse_brew_cli_args` 与执行入口 `pub(crate) fn run_cli_brew(rest: &[String], as_json: bool) -> ExitCode`。
   - 支持子命令：`inventory`（默认）、`doctor [--strict]`、`services [--running|--stopped]`、`info <pkg>`、`cleanup [--dry-run]`、`autoremove`、`brewfile`。
   - 严格拦截 `--json` 与 `--markdown` 共存、`--running` 与 `--stopped` 共存、`info` 缺失或非法包名、多余位置参数。
   - 在 `src/cli_brew.rs` 内补充无副作用单元测试（覆盖解析、拦截、服务过滤与退出码决策）。
3. **接线与帮助文本**：
   - 在 `src/cli.rs` 中声明 `#[path = "cli_brew.rs"] mod cli_brew;`，将 `"brew"` 分支委托给 `cli_brew::run_cli_brew(rest, as_json)`。
   - 在 `src/i18n/cli.rs` 的 `help_text` 中更新 `appcycle brew` 行并补充 `appcycle apps` 帮助行，注意检查 `wc -l src/i18n/cli.rs` 严格 ≤ 800 行（建议 ≤ 795 行）。
   - 若 `src/cli.rs` 单测校验帮助文本关键词，同步补充验证。

## 验证清单
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core brew_manage`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle cli`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
- `./scripts/verify_guards.sh`
