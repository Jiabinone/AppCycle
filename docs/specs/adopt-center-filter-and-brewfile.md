# Spec: Homebrew 纳管中心升级：策略筛选、风险透视与一键导出 Cask Brewfile

## 1. 背景与痛点
AppCycle 的「接管到 Homebrew」能力能自动识别 `/Applications` 中手动安装但存在官方 Cask 的应用并支持无损 `--adopt`。但在高频装机与迁移场景中，当前批量接管弹窗存在三个明显断层：
1. **缺少策略分流视图**：当本机存在 30+ 可接管应用时，同版本无损、有更新、降级预警混排在一起，用户无法按策略聚焦审阅（例如只想看「有更新」或逐一排查「降级预警」项）。
2. **缺少风险与构成概览**：弹窗顶部未直观量化各类策略数量（无损 / 升级 / 降级 / 运行中）。
3. **无法沉淀为基础设施即代码（IaC）**：极客用户希望先预览或勾选目标应用，一键复制标准 `Brewfile` 片段（`cask "<token>"`）、复制可复现的 `brew install --cask --adopt ...` 终端命令，或复制 Markdown 纳管评估清单留档。

## 2. 目标与范围
### 核心领域层 (`crates/appcycle-core/src/adopt/plan.rs`)
在 `crates/appcycle-core/src/adopt.rs` 中仅新增 2 行模块声明（`#[path = "adopt/plan.rs"] pub mod plan;`），全部纯逻辑放在 `adopt/plan.rs`：
1. **策略筛选与汇总**：
   - `AdoptStrategyFilter`: `All`, `Lossless`（`is_same_version`）, `Upgrade`（`is_upgrade`）, `Downgrade`（`is_downgrade`）。
   - `AdoptPlanSummary { total, lossless, upgrade, downgrade, running }`。
   - `summarize_adopt_candidates(rows: &[(&AppEntry, &AdoptCandidate)]) -> AdoptPlanSummary`。
   - `matches_adopt_filter(cand: &AdoptCandidate, filter: AdoptStrategyFilter) -> bool`。
2. **安全导出生成器**：
   - `format_adopt_brewfile(rows: &[(&AppEntry, &AdoptCandidate)], loc: Locale) -> String`：
     - 严格通过 `crate::brew_api::is_valid_cask_token(&cand.token)` 校验 token，跳过非法 token 防注入；
     - 按 token 升序去重输出标准 `cask "<token>" # <AppName> (<local_ver> -> <cask_ver>)`（顶部含双语注释头与数量统计）。
   - `format_adopt_cli_command(rows: &[(&AppEntry, &AdoptCandidate)]) -> Option<String>`：
     - 过滤合法 token 并去重排序；若为空返回 `None`；否则返回 `brew install --cask --adopt <tok1> <tok2> ...`。
   - `format_adopt_plan_markdown(rows: &[(&AppEntry, &AdoptCandidate)], loc: Locale) -> String`：
     - 输出含概览摘要与 Markdown 表格（应用名、Cask Token、本地版本、Cask 版本、策略/运行状态），使用 `crate::fs_utils::escape_markdown_cell` 转义特殊字符。

### 桌面端 UI (`src/views/adopt_modal/plan_ui.rs` + `src/views/adopt_modal.rs`)
1. **独立视图子模块 `src/views/adopt_modal/plan_ui.rs`**：
   - 通过模块局部 `AtomicU8` 保存 `AdoptStrategyFilter`（不修改 `AppCycleView` 结构体或共享状态文件）。
   - 提供 `current_adopt_strategy_filter()` 与 `reset_adopt_strategy_filter()`（关闭弹窗时可重置或保留）。
   - `render_adopt_plan_filter_bar(&self, summary: AdoptPlanSummary, cx)`：渲染 4 枚策略快筛胶囊（全部 / 无损 / 有更新 / 降级预警），带计数与语义色彩（`success` / `accent` / `warning`），全部 `whitespace_nowrap()`。
   - `render_adopt_export_actions(&self, target_rows: &[(&AppEntry, &AdoptCandidate)], is_selected_scope: bool, cx)`：
     - 作用域规则：若用户已勾选至少 1 项，则导出针对「已勾选应用」；否则针对「当前筛选可见应用」；
     - 提供 3 枚紧凑按钮：「复制 Brewfile / Copy Brewfile」、「复制命令 / Copy CLI」、「复制清单 / Copy MD」，点击调用 `appcycle_core::process::copy_to_clipboard` 并弹清晰双语 Toast（注明导出条数与作用域）。
2. **`src/views/adopt_modal.rs` 最小接线**：
   - 声明 `#[path = "adopt_modal/plan_ui.rs"] mod plan_ui;`；
   - 在 `render_batch_adopt_modal` 中计算 `summary` 与按 `current_adopt_strategy_filter()` 过滤后的 `visible_rows`；
   - 将策略快筛栏与导出操作栏嵌入弹窗中部，并在无匹配筛选结果时显示友好空态提示；保持 `adopt_modal.rs` 严格 ≤ 750 行。

## 3. 非目标与安全红线
- 不修改现有 `start_adopt_single` / `start_batch_adopt` 的实际执行流与 `adopt_actions.rs`。
- 不新增外部 crate；严格校验 Cask Token 合法性，杜绝任何 shell/Brewfile 注入。
- 生产代码禁止 `.unwrap()` / `.expect()` / `panic!()` / `xattr`，所有文件严格 ≤ 800 行。

## 4. 验收标准
- `crates/appcycle-core/src/adopt/plan.rs` 单元测试覆盖：策略汇总计数、四类过滤、非法 token 过滤、Brewfile 排序去重格式、CLI 命令空集与正常输出、Markdown 单元格转义。
- 中英文文案完整对齐，弹窗宽度适度舒展（如 `w(px(580.0))`）确保按钮无折行或裁剪。
- `./scripts/verify_guards.sh` 与 `cargo clippy` / `cargo test` 全绿。
