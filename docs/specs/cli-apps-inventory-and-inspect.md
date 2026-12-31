# Spec: 无头 CLI 应用资产多维盘点与深度检视子命令 (`appcycle apps`)

## 1. 背景与痛点
1. AppCycle 现已具备 `scan`、`updates`、`ps`、`purge`、`brew`、`clean`、`doctor`、`slim`、`startup`、`toolchain`、`large-files`、`snapshots` 等无头 CLI 子命令，但最核心的「已安装应用资产」缺乏独立查询与深度检视子命令；
2. 开发者与运维脚本在终端中难以快速完成以下高频任务：
   - 按体积降序盘点大块头应用（`appcycle apps --sort size --limit 20`）；
   - 筛选仍在 Rosetta 2 下运行的 Intel-only 应用或 Universal 胖二进制（`--arch intel|universal|arm64`）；
   - 筛出长期未使用的闲置应用（`--unused-days 90`）并导出 Markdown/CSV/JSON；
   - 对单个应用一键聚合输出基础资产、包体内部解剖（运行框架/Electron 版本/体积构成）、Info.plist 协议与文档能力（URL Schemes / 支持后缀）以及可选的代码签名/公证安全画像（`appcycle apps inspect <name-or-bundle-id> [--security]`）。

## 2. 目标能力
### 2.1 核心领域层 (`crates/appcycle-core/src/scanner/cli_query.rs`)
在 `crates/appcycle-core/src/scanner.rs` 仅新增 1 行模块挂载：`pub mod cli_query;`。

1. **查询与筛选模型**：
   - `AppArchFilter`: `Any | AppleSilicon | Intel | Universal`（提供 `parse(s: &str) -> Option<Self>`，支持 `arm64`/`apple-silicon`/`intel`/`x86_64`/`universal`）；
   - `AppListSort`: `SizeDesc | NameAsc | LastUsedAsc`（提供 `parse(s: &str) -> Option<Self>`，支持 `size`/`name`/`last-used`）；
   - `AppListQuery`: `{ pub search: Option<String>, pub arch: AppArchFilter, pub source: Option<String>, pub running_only: bool, pub min_size_mb: Option<u64>, pub unused_days: Option<u32>, pub sort: AppListSort, pub limit: Option<usize> }`；
   - `query_apps<'a>(apps: &'a [AppEntry], q: &AppListQuery) -> Vec<&'a AppEntry>`：纯函数多维筛选（大小写不敏感匹配 `name`/`bundle_id`、来源 `brew`/`mas`/`direct`/`system` 匹配、体积下限、闲置天数 `last_opened_days >= Some(days)`、运行态过滤）、稳定排序与 `limit` 截断。
2. **目标解析与深度检视聚合**：
   - `resolve_app_target<'a>(apps: &'a [AppEntry], needle: &str, loc: Locale) -> Result<&'a AppEntry, String>`：优先级「精确 bundle_id > 精确 name > 唯一包含匹配」；若零命中或存在多个歧义候选，返回带候选名列表的双语清晰报错；
   - `AppDeepInspectPayload`（`Serialize`）：聚合基础元信息（`name`, `bundle_id`, `version`, `path`, `arch`, `source`, `app_size_bytes`, `residual_size_bytes`, `total_size_bytes`, `running`）、`anatomy: Option<BundleAnatomyReport>`（复用 `scanner::bundle_anatomy::analyze_app_bundle`）、`capabilities: Option<AppCapabilitiesReport>`（复用 `scanner::capabilities::inspect_app_capabilities`）、`security: Option<AppSecurityProfile>`（仅当显式传 `--security` 时调用 `security_profile::inspect_app_security_profile`）；
   - `format_app_deep_inspect_markdown(payload: &AppDeepInspectPayload, loc: Locale) -> String`：生成结构化双语 Markdown 深度诊断报告（含包体构成、URL Schemes、支持扩展名与可选签名/公证/敏感权限）；
   - 列表导出复用 `scanner::report::format_apps_inventory_markdown` 与 CSV 格式化逻辑（提供纯内存 `format_apps_inventory_csv(&[&AppEntry], Locale) -> String` 以便直接输出到 stdout 管道）。

### 2.2 CLI 子命令 (`src/cli_apps.rs` + `src/cli.rs` 极简接线)
- 在 `src/cli.rs`（当前 707 行）仅新增 2 处极简接线：`#[path = "cli_apps.rs"] mod cli_apps;` 与 `"apps" => Some(cli_apps::run_apps_cli(rest)),`；
- **严禁触碰被在途票占用的 `src/i18n/cli.rs`**，全部帮助与错误文案在 `src/cli_apps.rs` 内使用 `pick_for(loc, zh, en)` 实现双语对齐；
- 支持子命令与参数：
  - `appcycle apps [--search <q>] [--arch <arm64|intel|universal>] [--source <brew|mas|direct|system>] [--running] [--min-mb <N>] [--unused-days <N>] [--sort <size|name|last-used>] [--limit <N>] [--json|--markdown|--csv]`
  - `appcycle apps inspect <name-or-bundle-id> [--security] [--json|--markdown]`
  - 严格参数校验：复用 `validate_flags`、`parse_u32_flag`、`sanitize_terminal_text`、`print_json`、`cli_println!`；禁止 `--json`/`--markdown`/`--csv` 互斥冲突同时传入；对未知选项或非法枚举值显式报错并返回 `ExitCode::FAILURE`。

## 3. 安全与技术护栏
- 纯只读命令，绝不执行删除、卸载或修改系统状态的操作。
- 终端输出一律通过 `sanitize_terminal_text` 消毒防 ANSI 控制符注入，输出使用 `cli_println!` 安全处理 `BrokenPipe`（如 `| head`）。
- 零新增外部 crate；生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`；所有文件严格 ≤ 800 行。
- 严禁修改 `src/i18n/cli.rs`、`src/cli_runtime.rs`、`src/cli_runtime_ext.rs`。

## 4. 验收标准
- 核心单测覆盖：`query_apps` 架构/来源/运行态/体积下限/闲置天数/排序/截断组合、`resolve_app_target` 精确匹配/唯一模糊匹配/多候选歧义报错/未命中报错、`format_app_deep_inspect_markdown` 与 `format_apps_inventory_csv` 转义与双语输出。
- CLI 单测覆盖：`appcycle apps` 参数解析、互斥格式冲突拦截、非法 `--arch`/`--sort` 报错、`inspect` 缺少目标参数报错。
- `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace` 与 `./scripts/verify_guards.sh` 全绿。