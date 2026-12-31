# Ticket: 无头 CLI 安全清理子命令 `appcycle clean`

## 目标
端到端实现 `docs/specs/cli-clean-automation.md`，在 `appcycle-core` 与 `src/cli_clean.rs` 交付可自动化编排的安全清理引擎与 CLI 子命令。

## 严格范围（owned_paths）
- `crates/appcycle-core/src/cleanup.rs`（仅增加子模块挂载与重导出）
- `crates/appcycle-core/src/cleanup/batch.rs`（新建）
- `src/cli.rs`（仅注册 `mod cli_clean;` 与 `"clean"` 分支，严禁修改 `src/i18n/cli.rs`）
- `src/cli_clean.rs`（新建）

## 实施清单
1. **核心清理规划层**：新建 `crates/appcycle-core/src/cleanup/batch.rs`，实现 `CleanupPlanOptions`、`CleanupPlan`、`CleanupApplyReport`、`parse_cleanup_kind_token`、`build_cleanup_plan`、`execute_cleanup_plan`、`format_cleanup_plan_markdown` 与单元测试；在 `cleanup.rs` 重导出。
2. **CLI 解析与执行**：新建 `src/cli_clean.rs`，实现 `parse_clean_options` 与 `run_cli_clean`（复用 `cli::validate_flags`、`parse_u32_flag`、`print_json`、`cli_println!` 与 `sanitize_terminal_text`），完整覆盖 dry-run、安全护栏、`--json`、`--markdown` 与参数单元测试。
3. **路由接入**：在 `src/cli.rs` 接入 `"clean"` 子命令分发。

## 验收标准
- `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core cleanup` 与 `cargo test --locked --bin appcycle cli_clean` 全部通过；
- `./scripts/verify_guards.sh` 通过（无超 800 行文件，生产代码零 `.unwrap()`/`.expect()`/`panic!()`）；
- 纯 CLI 与 Core 改动，不涉及 UI 布局变更。
