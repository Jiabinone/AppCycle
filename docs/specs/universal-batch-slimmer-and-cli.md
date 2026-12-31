# 全机 Universal 二进制批量瘦身引擎与 `appcycle slim` 无头 CLI 规格书

## 1. 背景与痛点
- Apple Silicon（ARM64）Mac 上大量 `/Applications` 第三方应用以 Universal（`arm64` + `x86_64`）胖二进制分发，冗余的 `x86_64` 切片常额外占用 2–10 GB 空间。
- AppCycle 已具备单应用纯 Rust Mach-O Fat 解析（`estimate_universal_slim`）与带 `ditto` 备份回滚保护的瘦身能力（`slim_universal_app`），但用户仍需逐个打开应用详情操作，且缺少无头 CLI 能力，无法快速盘点全机可瘦身空间或在脚本中安全批量执行。
- 同时，上轮交付的 `appcycle clean` 尚未补录到 `src/i18n/cli.rs` 的 `help_text` 中，本次可一并对齐。

## 2. 目标与范围
1. **Core 批量瘦身引擎（`crates/appcycle-core/src/slimmer/batch.rs`）**：
   - 在 `crates/appcycle-core/src/slimmer.rs` 仅新增 1 行 `pub mod batch;`（保持 `slimmer.rs` ≤ 760 行）。
   - 提供数据结构与核心函数：
     - `UniversalSlimCandidate`：`app_name`, `bundle_id`, `version`, `app_path`, `running`, `binary_count`, `total_universal_bytes`, `estimated_reclaim_bytes`, `blocked_reason: Option<String>`。
     - `UniversalSlimReport`：`scanned_apps`, `eligible_count`, `blocked_count`, `total_universal_bytes`, `total_reclaim_bytes`, `candidates: Vec<UniversalSlimCandidate>`（按 `estimated_reclaim_bytes` 降序，其次 `app_name` 升序）。
     - `BatchSlimItemOutcome` 与 `BatchSlimSummary`：`attempted`, `succeeded`, `skipped`, `failed`, `reclaimed_bytes`, `outcomes: Vec<BatchSlimItemOutcome>`。
     - `scan_universal_apps(apps: &[AppEntry], min_reclaim_bytes: u64, app_query: Option<&str>) -> UniversalSlimReport`：
       - 跳过受保护系统应用（`app.is_system`）或路径不存在的应用；
       - 若传入 `app_query`（不区分大小写），按 `app.name` 或 `app.bundle_id` 子串精确过滤；
       - 调用纯 Rust `estimate_universal_slim(&app.path)`，过滤掉 `binary_count == 0` 且无 `blocked_reason` 的纯单架构应用；
       - 过滤 `estimated_reclaim_bytes < min_reclaim_bytes` 的可瘦身项（但若用户显式指定了 `app_query` 且命中受限应用，保留其 `blocked_reason` 便于排障）。
     - `format_slim_report_markdown(report: &UniversalSlimReport, limit: usize, loc: Locale) -> String`：输出双语 Markdown 表格与总计摘要，单元格安全转义管道符/换行。
     - `slim_apps_batch(candidates: &[UniversalSlimCandidate]) -> BatchSlimSummary`：
       - 对每条候选先做前置安全判定：若 `blocked_reason.is_some()` 或 `running == true`，归入 `skipped` 并给出双语原因（绝不强杀或破坏运行中的应用）；
       - 对允许项调用 `slim_universal_app(&c.app_path)`（复用内置 `ditto` 备份与失败自动回滚逻辑），单应用失败不中断整批，记录错误并汇总 `reclaimed_bytes`。
2. **无头 CLI 子命令 `appcycle slim`（`src/cli_slim.rs`）**：
   - 在 `src/cli.rs` 仅新增 `mod cli_slim;` 与 `"slim" => Some(cli_slim::run_cli_slim(rest, as_json)),` 2 行挂载。
   - 命令语法：
     - `appcycle slim [--min-mb N] [--app <name_or_bundle_id>] [--limit N] [--json | --markdown]`（默认只读安全预览，`--min-mb` 默认 `10`，`--limit` 默认 `30`）。
     - `appcycle slim --apply --yes [--min-mb N] [--app <name_or_bundle_id>] [--limit N] [--json]`：
       - 若仅传 `--apply` 未传 `--yes`，拒绝执行并返回 `ExitCode::FAILURE` 及双语风险提示（提醒将重签 Ad-hoc 签名）；
       - `--json` 与 `--markdown` 互斥，同时传入时报错退出；`--apply` 与 `--markdown` 互斥；
       - 校验所有未知参数与非法数值，绝不静默回退；所有终端输出经 `sanitize_terminal_text` 清洗。
3. **CLI 帮助文案同步（`src/i18n/cli.rs`）**：
   - 在中英文 `help_text` 中补充 `appcycle clean` 与 `appcycle slim` 的清晰用法说明，并在 `src/cli.rs` 的 `help_text_switches_between_locales_and_lists_core_commands` 单测中补充断言。

## 3. 安全与技术红线
- 零新增外部 crate；生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- `slimmer.rs`、`cli.rs`、`i18n/cli.rs` 均须严格 ≤ 800 行；新逻辑与单元测试全部集中在 `slimmer/batch.rs` 与 `cli_slim.rs`。
- 单元测试覆盖：Mach-O Fat 临时 `.app` 扫描排序与 `min_reclaim_bytes` / `app_query` 过滤、运行中/受限应用自动跳过、Markdown 双语渲染、CLI 参数解析与 `--apply` 缺 `--yes` 安全拦截、格式互斥校验。
