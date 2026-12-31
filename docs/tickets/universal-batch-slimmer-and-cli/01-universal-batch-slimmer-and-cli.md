# Ticket 01: 全机 Universal 二进制批量瘦身引擎与 `appcycle slim` 无头 CLI

## 目标
落地纯 Rust 全机 Universal 二进制批量瘦身评估/安全执行模块及 `appcycle slim` 无头 CLI，并补齐 `clean`/`slim` 双语帮助文案。

## 允许修改文件（owned_paths）
- `crates/appcycle-core/src/slimmer.rs`（仅加 1 行 `pub mod batch;`）
- `crates/appcycle-core/src/slimmer/batch.rs`（新建）
- `src/cli.rs`（仅加 2 行挂载 + 帮助单测补充 `appcycle clean` / `appcycle slim`）
- `src/cli_slim.rs`（新建）
- `src/i18n/cli.rs`（仅在 `help_text` 中英文分支补充 `clean` 与 `slim` 说明）
- `docs/specs/universal-batch-slimmer-and-cli.md`
- `docs/tickets/universal-batch-slimmer-and-cli/01-universal-batch-slimmer-and-cli.md`

## 实现步骤
1. 在 `crates/appcycle-core/src/slimmer/batch.rs` 实现 `UniversalSlimCandidate`、`UniversalSlimReport`、`BatchSlimItemOutcome`、`BatchSlimSummary`、`scan_universal_apps`、`format_slim_report_markdown` 与 `slim_apps_batch`，并在 `slimmer.rs` 挂载 `pub mod batch;`。
2. 在 `src/cli_slim.rs` 实现 `SlimCliOptions`、`parse_slim_options` 与 `run_cli_slim`，支持预览（默认 / `--json` / `--markdown`）与安全批量执行（`--apply --yes`），并在 `src/cli.rs` 接入 `"slim"` 分支。
3. 在 `src/i18n/cli.rs` 的中英文 `help_text` 补齐 `appcycle clean` 与 `appcycle slim` 用法，并更新 `src/cli.rs` 单测。
4. 编写核心与 CLI 单元测试：
   - 构造临时 `.app`（含伪造 Fat Mach-O 头部与单架构文件）测试 `scan_universal_apps` 排序、阈值过滤、`app_query` 匹配与受限项保留；
   - 测试 `slim_apps_batch` 对 `running == true` 与 `blocked_reason.is_some()` 的安全跳过行为；
   - 测试 `format_slim_report_markdown` 中英文输出及 Markdown 单元格转义；
   - 测试 `parse_slim_options` 的 `--apply` 缺 `--yes` 拦截、`--json`/`--markdown` 互斥、`--limit 0` 拒绝与 `--app` 值解析。

## 验收标准
- `cargo fmt --all -- --check` 通过；
- `cargo clippy --locked --workspace --all-targets -- -D warnings` 通过；
- `cargo test --locked -p appcycle-core slimmer` 与 `cargo test --locked --bin appcycle cli` 全绿；
- 所有改动文件严格 ≤ 800 行，生产代码零 `.unwrap()` / `.expect()` / `panic!()`。
