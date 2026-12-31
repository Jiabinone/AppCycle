# 无头 CLI 安全清理子命令：`appcycle clean` 自动化预览、分类筛选与安全执行闭环

## 1. 背景与痛点
- AppCycle 的无头 CLI 已覆盖 `scan`、`updates`、`purge`、`brew`、`ps`、`ports`、`large-files`、`snapshots`、`trend`、`audit`、`doctor` 等 17 个子命令，但唯独缺少最核心的 **`appcycle clean`** 子命令。
- 开发者在编写 cron 定时维护、dotfiles 初始化、Raycast Script 或自动化脚本时，只能用 `appcycle scan` 看到“可清理 X GB”，却无法在终端按分类预览明细、导出 Markdown/JSON 清单，或在受保护的安全护栏下自动执行清理。

## 2. 目标与架构设计
### 2.1 核心领域层 (`crates/appcycle-core/src/cleanup/batch.rs`)
- 在 `crates/appcycle-core/src/cleanup.rs`（当前 505 行）新增 `#[path = "cleanup/batch.rs"] mod batch;` 与 `pub use batch::{...};`（总行数 ≤ 515 行，绝不修改 `crates/appcycle-core/src/lib.rs`）。
- 定义可序列化数据结构与纯规划逻辑：
  - `CleanupPlanOptions`：
    - `kinds: Vec<CleanupKind>`（为空表示全部分类）
    - `safe_only: bool`（默认 `true`：仅允许通过 `is_safe_for_auto_clean` 的低风险缓存，严格跳过运行中应用、即时通讯缓存、孤儿残留、安装包、AI 模型/容器等高风险项；设为 `false` 时允许选中用户指定分类，但仍强制拦截 `!is_safe_cleanup_target` 与 `matches_running_app`）
    - `limit: usize`（展示上限，默认 50）
  - `CleanupSkipReason`（`UnsafePath` / `RunningApp` / `NotAutoSafe` / `KindFiltered`）
  - `CleanupPlan`（`Serialize`）：
    - `safe_only: bool`
    - `matched_count: usize`、`matched_bytes: u64`
    - `skipped_running_count: usize`、`skipped_unsafe_count: usize`、`skipped_policy_count: usize`
    - `targets: Vec<CleanupItem>`
  - `CleanupApplyReport`（`Serialize`）：
    - `safe_only: bool`
    - `use_trash: bool`
    - `cleaned_count: usize`
    - `reclaimed_bytes: u64`
    - `errors: Vec<String>`
- 核心函数：
  - `parse_cleanup_kind_token(token: &str) -> Option<CleanupKind>`（支持 `cache` / `orphan` / `installer` / `xcode` / `container` / `ai` / `ai-model`，大小写不敏感）；
  - `build_cleanup_plan(items: &[CleanupItem], running_apps: &[(String, String)], opts: &CleanupPlanOptions) -> CleanupPlan`（按 `size_bytes` 降序排列 `targets`）；
  - `execute_cleanup_plan(plan: &CleanupPlan, use_trash: bool) -> CleanupApplyReport`（逐条二次校验 `is_safe_cleanup_target` 后调用 `crate::trash::remove_item`，绝不绕过路径安全护栏）；
  - `format_cleanup_plan_markdown(plan: &CleanupPlan, locale: Locale) -> String`（输出结构化中英双语 Markdown 表格，清洗控制字符与 Markdown 管道符，复用 `crate::fs_utils` 辅助工具）。

### 2.2 无头 CLI 子命令 (`src/cli_clean.rs` & `src/cli.rs`)
- **严格不修改 `src/i18n/cli.rs`**（规避与在途/排队票冲突）；`src/cli_clean.rs` 内全部中英双语文案使用 `crate::i18n::pick_for` 与 `Locale` 匹配实现。
- 在 `src/cli.rs`（当前 691 行）仅新增 `#[path = "cli_clean.rs"] mod cli_clean;` 与 `"clean" => Some(cli_clean::run_cli_clean(rest, as_json)),`（保持 `src/cli.rs` ≤ 700 行）。
- 命令用法：
  - `appcycle clean [--kind cache|orphan|installer|xcode|container|ai] [--all] [--limit N] [--apply] [--yes] [--json | --markdown]`
  - 默认模式为 **安全 Dry-Run 预览**（`safe_only = true`），绝不产生任何磁盘删除副作用；
  - `--all`：关闭 `safe_only` 限制（仍受 `is_safe_cleanup_target` 与运行中应用保护）；
  - `--kind <val>`：支持重复传入或逗号分隔（如 `--kind cache,installer`），非法值明确报错退出；
  - `--json` 与 `--markdown` 互斥，同时传入返回非零退出码；
  - `--apply`：执行真实清理。安全护栏与 `appcycle purge` 保持一致：**当传入 `--all` 或当前设置 `use_trash == false`（永久删除）时，必须同时显式传入 `--yes`，否则拒绝执行并返回 `ExitCode::FAILURE`**；
  - 所有终端输出文本均经 `sanitize_terminal_text` 清洗。

## 3. 安全与质量红线
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- 零新增外部 crate，所有修改与新建文件严格 ≤ 750 行。
- 单元测试覆盖：
  - `crates/appcycle-core/src/cleanup/batch.rs`：`parse_cleanup_kind_token`、`build_cleanup_plan`（`safe_only=true` 自动拦截运行中应用、即时通讯缓存与非缓存项；`safe_only=false` 按 `--kind` 筛选并仍拦截不安全路径与运行中应用）、`format_cleanup_plan_markdown` 中英文与特殊字符转义；
  - `src/cli_clean.rs`：CLI 参数解析与校验（未知 flag、非法 `--kind`、`--limit 0`、`--json` 与 `--markdown` 冲突、`--all --apply` 缺少 `--yes` 安全拦截）。
