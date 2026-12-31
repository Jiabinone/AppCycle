# Ticket 01: 无头 CLI 更新自动化与项目清理增强

- **ID**: `cli-updates-and-purge-automation-01`
- **规格书**: `docs/specs/cli-updates-and-purge-automation.md`
- **Owned Paths**:
  - `src/cli.rs`
  - `src/cli_updates.rs`
  - `src/cli_purge.rs`
  - `docs/specs/cli-updates-and-purge-automation.md`
  - `docs/tickets/cli-updates-and-purge-automation/01-cli-updates-and-purge-automation.md`

## 实施清单
1. 新建 `src/cli_updates.rs`：
   - 实现 `pub(crate) fn run_cli_updates(rest: &[String], as_json: bool) -> ExitCode`；
   - 实现纯函数参数解析与过滤：`parse_update_source_flag`、`filter_cli_updates`、`plan_cli_updates_apply`；
   - 支持 `--source`、`--toolchain`、`--include-ignored`、`--skip-running`、`--markdown`、`--json`、`--apply`、`--yes`；
   - `--apply` 强制要求 `--yes`，串行调用 `upgrade_homebrew_package` / `upgrade_toolchain_item_to`，汇总 `CliUpdatesApplyReport` 并按错误数返回退出码；
   - 补齐 6+ 个无副作用单元测试（覆盖解析、互斥、过滤、运行态跳过与安全门禁）。
2. 新建 `src/cli_purge.rs`：
   - 实现 `pub(crate) fn run_cli_purge(rest: &[String], as_json: bool) -> ExitCode`；
   - 实现纯函数解析与过滤：`parse_purge_kinds`、`filter_purge_items`、`resolve_purge_roots`；
   - 支持 `--days`、`--dir`、`--kind`（逗号分隔多选）、`--min-mb`、`--markdown`、`--json`、`--apply`、`--yes`；
   - 复用 `format_purge_markdown` 与既有 `clean_purge_artifacts` 安全护栏；
   - 补齐 6+ 个无副作用单元测试（覆盖生态别名解析、体积阈值、目录校验、互斥与安全门禁）。
3. 精简 `src/cli.rs`：
   - 注册 `mod cli_updates;` 与 `mod cli_purge;`；
   - 将 `"updates"` 与 `"purge"` 分支替换为调用 `cli_updates::run_cli_updates(rest, as_json)` 与 `cli_purge::run_cli_purge(rest, as_json)`，清理不再使用的顶层 import。
4. 门禁验证：
   - 运行 `./scripts/verify_guards.sh`；
   - 运行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`；
   - 运行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --bin appcycle --all-targets -- -D warnings`；
   - 运行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle cli`。
