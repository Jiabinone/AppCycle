# Spec: 无头 CLI 空间与 APFS 快照运维升级 (`cli-large-files-and-snapshots-ops`)

## 1. 背景与痛点
AppCycle GUI 端的大文件雷达与 APFS 本地快照工作台已具备自定义目录扫描、类型/陈旧/重复副本筛选、保留策略批量裁剪与 Markdown 报告导出能力；但无头 CLI 端的 `appcycle large-files` 与 `appcycle snapshots` 仍停留在基础只读列表阶段，无法满足开发者通过 SSH、CI 或 `launchd` 定时任务进行磁盘空间审计与 APFS 本地快照策略裁剪的高频自动化需求。

## 2. 目标与范围
1. **核心层大文件纯过滤引擎（`crates/appcycle-core/src/large_files/filter.rs`）**：
   - 在 `crates/appcycle-core/src/large_files.rs` 顶部增加 1 行 `pub mod filter;`（保持文件 ≤ 770 行）。
   - 定义 `LargeFileQueryFilter`：`kind: Option<LargeFileKind>`、`stale_days: Option<u32>`、`duplicates_only: bool`。
   - 提供 `parse_large_file_kind_arg(raw: &str) -> Result<LargeFileKind, String>`（大小写不敏感支持 `ai`/`ai-model`、`video`、`archive`、`dmg`/`disk-image`、`audio`、`doc`/`document`、`other`）。
   - 提供纯函数 `filter_large_files_report(report: &LargeFilesReport, filter: &LargeFileQueryFilter) -> LargeFilesReport`：
     - 按类别、陈旧天数（`age_days >= stale_days`）与是否属于精确重复副本组过滤 `items`；
     - 同步重算 `total_bytes`，并过滤保留与剩余文件匹配的 `duplicate_groups` 与 `duplicate_reclaimable_bytes`。
2. **无头 CLI 能力升级（`src/cli_evolution_ops.rs` + `src/cli_evolution.rs` + `src/i18n/cli.rs`）**：
   - 新建 `src/cli_evolution_ops.rs` 承载升级后的 `run_cli_large_files` 与 `run_cli_snapshots` 实现及单元测试，在 `src/cli_evolution.rs` 中以 `#[path = "cli_evolution_ops.rs"] mod cli_evolution_ops;` 委托调用（让 `cli_evolution.rs` 保持精简 ≤ 360 行，不触碰 `src/cli.rs`）。
   - **`appcycle large-files` 升级**：
     - 完整参数：`[--dir <PATH>] [--min-mb N] [--limit N] [--kind <KIND>] [--stale-days N] [--duplicates] [--markdown] [--json]`；
     - 严格校验：未知选项报错、`--json` 与 `--markdown` 互斥报错、`--limit 0` 报错、非法 `--kind` 报错、禁止多余位置参数；
     - `--dir` 复用 `scan_large_files_in_custom_dir(&expand_home(dir), min_mb, limit)` 继承受保护目录安全护栏；
     - 过滤后支持 `--json`（序列化过滤后的 `LargeFilesReport`）、`--markdown`（复用 `large_files::report::format_large_files_markdown`）及人类可读双语终端汇总（若存在重复副本同步展示可释放冗余空间）。
   - **`appcycle snapshots` 升级**：
     - 完整参数：`[--create] [--prune-keep N | --prune-older-days N] [--apply] [--yes] [--markdown] [--json]`；
     - 严格校验：
       - `--prune-keep` 与 `--prune-older-days` 互斥报错；
       - `--prune-keep 0` 与 `--prune-older-days 0` 报错拒绝；
       - `--apply` 必须搭配 `--prune-keep` 或 `--prune-older-days`，且**必须显式传入 `--yes`**，缺失 `--yes` 时安全拒绝并返回 `ExitCode::FAILURE`；
       - `--json` 与 `--markdown` 互斥报错；
     - 仅传 `--prune-keep N`（映射为 `ApfsRetentionPolicy::KeepLatest(N)`）或 `--prune-older-days N`（映射为 `ApfsRetentionPolicy::KeepWithinHours(N * 24)`）时，默认**只读 dry-run 预演**，调用 `plan_apfs_retention` 与 `current_local_epoch_secs`，输出将保留与将清理快照清单（强制至少保留最新 1 份）；
     - 显式传入 `--apply --yes` 时，调用 `prune_apfs_snapshots_by_tokens(&plan.delete_tokens)` 执行安全裁剪，输出双语结果或结构化 JSON（失败项非空时返回 `ExitCode::FAILURE`）；
     - `--markdown` 复用 `apfs_snapshots::format_apfs_snapshots_markdown`（或在规划模式下附加策略预演摘要）。
   - 在 `src/i18n/cli.rs` 的 `help_text` 中同步更新 `appcycle large-files` 与 `appcycle snapshots` 的中英文用法说明（确认文件 ≤ 730 行）。

## 3. 安全与非目标
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`；
- 单元测试严禁触发真实 `tmutil deletelocalsnapshots` 或磁盘删除，仅测试参数解析、安全门禁拦截、纯过滤与格式化逻辑；
- 零新增外部 crate 依赖；不修改 `src/cli.rs` 与 `crates/appcycle-core/src/lib.rs`。

## 4. 验收标准
- `crates/appcycle-core/src/large_files/filter.rs` 覆盖单测：全部 `--kind` 解析及非法值拒绝、类别/陈旧天数/重复副本单条件与组合过滤、总字节数与重复组重算；
- `src/cli_evolution_ops.rs` 覆盖单测：`large-files` 与 `snapshots` 的参数解析、互斥标志拦截、`--apply` 缺少 `--yes` 拦截、`--prune-keep 0` 拒绝、JSON/Markdown 输出格式；
- `./scripts/verify_guards.sh`、`cargo clippy`、`cargo test` 全绿。
