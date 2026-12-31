# 无头 CLI 更新自动化与项目清理增强（`appcycle updates` + `appcycle purge`）

## 1. 背景与目标
AppCycle 的 `appcycle updates` 与 `appcycle purge` 是开发者在终端、Raycast、dotfiles 与定时巡检脚本中最常调用的两大高频子命令，但当前仍内联在 `src/cli.rs` 中且能力偏基础：
- `appcycle updates` 目前仅支持只读列出（`--json`、`--toolchain`），缺少来源筛选（`--source`）、忽略规则控制（`--include-ignored`）、运行态保护（`--skip-running`）、Markdown 报告（`--markdown`），更无法通过 `--apply [--yes]` 在无头环境下安全执行 Homebrew 与开发工具链批量升级；
- `appcycle purge` 目前仅支持 `--days` / `--apply` / `--yes` / `--json`，缺少临时指定扫描目录（`--dir`）、按生态产物类型筛选（`--kind`）、按体积门槛过滤（`--min-mb`）与 `--markdown` 审计清单输出。

本规格将两项子命令分别抽离至 `src/cli_updates.rs` 与 `src/cli_purge.rs`，在保持零新增 crate、不触碰已近 800 行的 `src/i18n/cli.rs` 的前提下，补齐完整无头自动化闭环。

## 2. 功能设计

### 2.1 `appcycle updates`（`src/cli_updates.rs`）
支持选项（严格经 `validate_flags` 校验，未知 `-*` 报错退出）：
- 布尔选项：`--json`、`--markdown`、`--toolchain`、`--include-ignored`、`--skip-running`、`--apply`、`--yes`
- 键值选项：`--source <all|homebrew|appstore|sparkle|toolchain>`（支持 `--source=xxx`，大小写不敏感，非法值明确报错并列出允许枚举）
- 互斥校验：`--json` 与 `--markdown` 不可同时传入；离线模式下报错返回非零退出码。

核心行为：
1. **过滤与忽略规则**：
   - 默认过滤掉 `settings.is_update_ignored(&u.bundle_id, &u.to_version)` 的忽略项；传入 `--include-ignored` 时保留全部。
   - 按 `--source` 过滤对应 `UpdateSource`。
   - 若传入 `--skip-running`，复用 `appcycle_core::updates_report::plan::is_update_app_running(u, &snap.apps)` 过滤处于运行态的桌面应用更新（工具链始终不被误判为运行中）。
2. **只读输出**：
   - `--json`：输出 `Vec<UpdateItem>` 美化 JSON；
   - `--markdown`：复用 `appcycle_core::updates_report::format_updates_markdown(&filtered, loc)` 输出双语 Markdown 报告；
   - 默认文本：输出按来源统计的摘要与逐行升级信息（全部经 `sanitize_terminal_text` 清洗）。
3. **安全批量升级（`--apply`）**：
   - 仅允许对支持免交互升级的来源执行（`UpdateSource::Homebrew` 与 `UpdateSource::Toolchain`）；`AppStore` / `Sparkle` 自动归类为 `skipped_unsupported`（不报错中止）。
   - 安全门禁：无 `--yes` 时拒绝执行并提示需显式传入 `--apply --yes`（返回 `ExitCode::FAILURE`），防止脚本误触。
   - 运行态保护：当传入 `--skip-running` 时，运行中的 Homebrew 桌面应用归类为 `skipped_running`。
   - 升级调用：
     - Homebrew：使用 `item.package_name`（缺省回退 `item.name`）调用 `appcycle_core::homebrew::upgrade_homebrew_package(pkg, item.is_cask)`；
     - Toolchain：使用 `item.package_name` 调用 `appcycle_core::toolchain::upgrade_toolchain_item_to(pkg, Some(&item.to_version))`。
   - 返回结构化 `CliUpdatesApplyReport`（`attempted`, `succeeded`, `failed`, `skipped_running`, `skipped_unsupported`, `outcomes`），支持 `--json` 或人类可读双语摘要；若有任意项 `failed > 0` 返回 `ExitCode::FAILURE`。

### 2.2 `appcycle purge`（`src/cli_purge.rs`）
支持选项（严格经 `validate_flags` 校验）：
- 布尔选项：`--apply`、`--yes`、`--json`、`--markdown`
- 键值选项：`--days <N>`（默认 `14`）、`--dir <path>`（可覆盖默认根目录，支持传入单个目录，自动校验目录存在性）、`--kind <name>`（支持逗号分隔多选，如 `rust,node,swift,flutter,zig,python,next,gradle,pods,dist,build,web`）、`--min-mb <N>`（默认 `0`，仅保留 `size_bytes >= min_mb * 1024 * 1024` 的产物）
- 互斥校验：`--json` 与 `--markdown` 不可同时传入；`--apply` 与 `--markdown` 不可同时传入。

核心行为：
1. **目录解析**：若传入 `--dir <path>`，展开 `~` 并验证目录存在（不存在直接报错返回非零）；否则沿用 `settings.purge_roots` 或 `default_purge_roots()`。
2. **多维过滤**：在 `scan_project_artifacts(&roots, days)` 结果上应用 `--kind` 与 `--min-mb` 过滤，产出最终候选列表。
3. **只读输出**：
   - `--json`：输出过滤后的 `Vec<PurgeArtifact>` JSON；
   - `--markdown`：复用 `appcycle_core::project_purge::report::format_purge_markdown(&items, &roots, loc)` 输出双语 Markdown 审计报告；
   - 默认文本：展示扫描目录、筛选条件、总可释放体积与前 30 条明细。
4. **安全执行（`--apply`）**：
   - 保留原有安全护栏：当 `days == 0 || !settings.use_trash` 且未传 `--yes` 时阻止执行并报错；
   - 仅清理过滤后的 `items`，支持 `--json` 输出 `PurgeApplyReport` 或双语文本摘要，存在错误时返回 `ExitCode::FAILURE`。

## 3. 架构与红线约束
- `src/cli.rs` 仅保留子命令分发（`mod cli_updates; mod cli_purge;`），将原内联 `"updates"` 与 `"purge"` 分支替换为单行委托调用。
- 新增 `src/cli_updates.rs` 与 `src/cli_purge.rs` 严格 ≤ 500 行，双语提示使用 `crate::i18n::{Locale, current_locale, pick_for}`，不修改 `src/i18n/cli.rs`。
- 生产代码（`#[cfg(test)]` 之前）严禁 `.unwrap()` / `.expect()` / `panic!()`。
- 零新增外部 crate。

## 4. 验证与测试要求
- 单元测试覆盖：
  - `cli_updates`: `--source` 解析与非法值拒绝、`--json`/`--markdown` 互斥校验、忽略规则过滤、运行态应用过滤、`--apply` 缺 `--yes` 安全拦截、不支持来源分类统计；
  - `cli_purge`: `--kind` 单选/逗号多选/非法值解析、`--min-mb` 字节阈值过滤、`--dir` 不存在拦截、`--json`/`--markdown` 互斥校验、`days==0` 缺 `--yes` 安全拦截；
- 执行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle cli`、`cargo clippy --locked --bin appcycle --all-targets -- -D warnings` 与 `./scripts/verify_guards.sh` 全绿。
