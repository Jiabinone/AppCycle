# Ticket: adopt-center-filter-and-brewfile-01

## 目标
实现 `docs/specs/adopt-center-filter-and-brewfile.md` 规定的 Homebrew 批量接管策略筛选、风险汇总与 Brewfile / CLI / Markdown 导出闭环。

## 允许修改/新建文件 (`owned_paths`)
- `crates/appcycle-core/src/adopt.rs`（仅增加 `#[path = "adopt/plan.rs"] pub mod plan;` 2 行声明）
- `crates/appcycle-core/src/adopt/plan.rs`（新建，核心策略筛选、汇总、Brewfile/CLI/Markdown 格式化与单元测试）
- `src/views/adopt_modal.rs`（最小接线：引入 `plan_ui` 子模块并在批量接管弹窗接入策略快筛、空态与导出按钮栏，保持 ≤ 760 行）
- `src/views/adopt_modal/plan_ui.rs`（新建，模块局部筛选状态、策略快筛胶囊条、导出操作按钮与剪贴板反馈）
- `docs/specs/adopt-center-filter-and-brewfile.md`
- `docs/tickets/adopt-center-filter-and-brewfile/01-adopt-center-filter-and-brewfile.md`

## 实施步骤
1. **Core 领域子模块**：新建 `crates/appcycle-core/src/adopt/plan.rs` 并在 `crates/appcycle-core/src/adopt.rs` 声明 `pub mod plan;`。实现 `AdoptStrategyFilter`、`AdoptPlanSummary`、`summarize_adopt_candidates`、`matches_adopt_filter`、`format_adopt_brewfile`、`format_adopt_cli_command`、`format_adopt_plan_markdown`，并补充完整单元测试（含非法 token 拒绝、空列表、Markdown 转义与中英文输出）。
2. **UI 子模块**：新建 `src/views/adopt_modal/plan_ui.rs`，实现模块局部 `AtomicU8` 策略筛选状态、4 枚带计数语义胶囊（全部 / 无损 / 有更新 / 降级预警）与 3 枚导出按钮（复制 Brewfile / 复制命令 / 复制清单），全部支持中英文并带 `whitespace_nowrap()`。
3. **弹窗接线**：在 `src/views/adopt_modal.rs` 的 `render_batch_adopt_modal` 中接入策略过滤与 `plan_ui` 组件，适当放宽弹窗宽度至 `580.0px` 确保紧凑排版不换行溢出。
4. **验证**：
   - 运行 `scripts/verify_guards.sh` 确认全仓 ≤ 800 行且无禁用调用；
   - 运行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core adopt::plan` 与 `cargo clippy --locked --workspace --all-targets -- -D warnings`。
