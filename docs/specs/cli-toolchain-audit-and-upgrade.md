# 无头 CLI 开发工具链盘点与安全批量升级：`appcycle toolchain`（Spec）

## 1. 背景与用户痛点
AppCycle 已在核心层支持 10+ 种 macOS 开发者工具链生态（`npm`、`pnpm`、`bun`、`cargo`、`rustup`、`uv`、`pipx`、`go`、`gh` 等）的离线盘点（`inspect_installed_toolchains`）、过期版本检测（`check_toolchain_updates`）与安全升级（`upgrade_toolchain_item_to`）。
但 CLI 至今没有独立的 `appcycle toolchain` 子命令：开发者在终端、dotfiles 或定时巡检脚本中，既无法毫秒级离线查看本机已纳管的工具链清单，也无法仅检查或批量升级指定生态（例如只看/只升 `cargo` 或 `npm`）而跳过耗时的全机 App/MAS/Sparkle 更新扫描。

## 2. 目标与范围
1. **核心报告与批量升级引擎（`crates/appcycle-core/src/toolchain/report.rs`）**：
   - 定义可序列化结构：`ToolchainEcosystemStat { name: String, count: usize }`、`ToolchainInventorySummary { ecosystems: Vec<ToolchainEcosystemStat>, total_packages: usize }`、`ToolchainUpgradeOutcome { name: String, package_spec: String, from_version: String, to_version: String, ok: bool, message: String }`、`ToolchainBatchUpgradeReport { upgraded: usize, failed: usize, outcomes: Vec<ToolchainUpgradeOutcome> }`、`ToolchainAuditPayload`。
   - 提供生态规范化与过滤纯函数：
     - `normalize_toolchain_ecosystem_filter(raw: &str) -> Option<String>`（支持 `npm`、`pnpm`、`bun`、`cargo`、`rustup`、`uv`、`pipx`、`go`、`gh` 不区分大小写校验，未知名称返回 `None`）；
     - `filter_toolchain_updates_by_ecosystem(updates: &[UpdateItem], eco: &str) -> Vec<UpdateItem>`（基于 `UpdateItem::brew_name` 的 `<manager>:<pkg>` 前缀精确匹配，避免误伤名称相似包）；
     - `filter_inventory_by_ecosystem(inv: &ToolchainInventory, eco: &str) -> ToolchainInventorySummary`。
   - 提供双语 Markdown 报告生成器 `format_toolchain_report_markdown(inventory: &ToolchainInventorySummary, updates: Option<&[UpdateItem]>, eco_filter: Option<&str>, loc: Locale) -> String`（对 Markdown 表格单元格做安全转义）。
   - 提供批量升级执行器 `execute_toolchain_upgrades(items: &[UpdateItem]) -> ToolchainBatchUpgradeReport`：串行调用既有 `upgrade_toolchain_item_to(spec, Some(&item.to_version))`，单包失败不中断后续包，完整记录结果。
2. **CLI 子命令实现（`src/cli_toolchain.rs` + `src/cli.rs` + `src/i18n/cli.rs`）**：
   - 命令语法：
     `appcycle toolchain [--outdated] [--eco <name>] [--apply --yes] [--json | --markdown]`
   - 默认模式（不带 `--outdated` / `--apply`）：纯离线毫秒级盘点本机已纳管工具链生态与工具数量，零网络、零副作用。
   - `--outdated` 模式：执行多语言工具链过期更新探测（若 `settings.offline_mode == true` 则报错拒绝）；配合 `--eco <name>` 仅展示指定生态。
   - `--apply` 模式：
     - 必须显式传入 `--yes`，缺失时报错拦截并提示安全确认要求（返回 `ExitCode::FAILURE`）；
     - 离线模式下报错拒绝；
     - 自动触发过期检测（叠加 `--eco` 过滤）并调用 `execute_toolchain_upgrades`，若 `failed > 0` 返回 `ExitCode::FAILURE`，否则 `ExitCode::SUCCESS`。
   - 严格参数护栏：
     - 拦截未知选项与多余位置参数；
     - `--json` 与 `--markdown` 互斥校验；
     - 非法 `--eco` 值报错并列出支持生态列表；
     - 终端输出所有外部文本均经 `sanitize_terminal_text` 清洗。
   - 在 `src/cli.rs` 注册 `mod cli_toolchain;` 与 `"toolchain"` 分支，在 `src/i18n/cli.rs` 补齐中英文 `help_text` 条目并更新 `src/cli.rs` 帮助单测断言。

## 3. 非目标与技术红线
- 不改动 `crates/appcycle-core/src/lib.rs`、`crates/appcycle-core/src/toolchain_probe.rs` 或任何 GUI 视图文件。
- 不新增外部 crate。
- 所有改动/新建 Rust 文件严格 `<= 800` 行；生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。

## 4. 验证标准
- `crates/appcycle-core` 单元测试覆盖：生态名称规范化与非法值拒绝、`<manager>:<pkg>` 前缀精确过滤、双语 Markdown 报告生成与单元格转义、空列表升级短路。
- `appcycle` 二进制单测覆盖：`parse_toolchain_options` 全部合法/非法组合（缺 `--yes`、`--json` 与 `--markdown` 冲突、未知选项、多余位置参数、非法 `--eco`、`--eco=cargo` 与 `--eco cargo` 等价）、中英文 `help_text` 包含 `appcycle toolchain`。
- `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core toolchain`、`cargo test --locked --bin appcycle cli` 与 `./scripts/verify_guards.sh` 全绿。
