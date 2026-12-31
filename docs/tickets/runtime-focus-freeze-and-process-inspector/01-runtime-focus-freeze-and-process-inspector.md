# Ticket: runtime-focus-freeze-and-process-inspector-01

## 目标
增强「运行监控」页的主动降压与开发者排障深度：提供「一键减负」批量安全冻结高内存非核心应用家族能力，并为展开的子进程行提供命令行参数与工作目录内联检视器。

## 所属文件路径 (`owned_paths`)
- `crates/appcycle-core/src/runtime.rs`
- `crates/appcycle-core/src/runtime/inspector.rs`
- `src/views/runtime_page.rs`
- `src/views/runtime_page/focus_freeze.rs`
- `src/views/runtime_family_row.rs`
- `docs/specs/runtime-focus-freeze-and-process-inspector.md`
- `docs/tickets/runtime-focus-freeze-and-process-inspector/01-runtime-focus-freeze-and-process-inspector.md`

## 实现步骤
1. 在 `crates/appcycle-core/src/runtime/inspector.rs` 实现：
   - `HeavyFreezeCandidate`、`HeavyFreezePlan` 与纯函数 `select_heavy_freeze_candidates(snapshot: &RuntimeSnapshot, min_bytes: u64, max_count: usize) -> HeavyFreezePlan`（严格剔除受保护、已冻结、无成员与 AppCycle 自身家族）；
   - `ProcessInspectDetail`、`parse_ps_inspect_line`、`inspect_process_detail(pid: u32, fallback_exe: &str)`（纯只读 `/bin/ps` + `proc_ffi::query_proc_cwd`）与 `format_process_inspect_markdown`；
   - `#[cfg(test)]` 完整单元测试覆盖筛选规则、ps 行解析与双语 Markdown 格式化。
2. 在 `crates/appcycle-core/src/runtime.rs` 挂载 `#[path = "runtime/inspector.rs"] pub mod inspector;` 与最小 re-export（保持 ≤ 800 行）。
3. 在 `src/views/runtime_page/focus_freeze.rs` 实现：
   - `AppCycleView::render_focus_freeze_button(&self, cx: &mut Context<Self>) -> AnyElement` 与 `action_freeze_heavy_families(&mut self, cx: &mut Context<Self>)`（后台批量调用既有 `freeze_app_family`，刷新运行态、记录历史并弹出双语 Toast）；
   - 模块内轻量 `thread_local! { static INSPECTED_PROC: RefCell<Option<...>> = ... }` 状态管理；
   - `AppCycleView::trigger_inspect_process_pid(&mut self, pid: u32, exe_path: String, cx: &mut Context<Self>)`（再次点击同 PID 折叠，否则后台采集 `inspect_process_detail` 并刷新 UI）；
   - `AppCycleView::render_inline_process_inspector(&self, pid: u32, cx: &mut Context<Self>) -> Option<AnyElement>`（渲染工作目录、运行时长、完整命令行与「复制命令 / 复制详情」按钮）。
4. 在 `src/views/runtime_page.rs` 声明 `#[path = "runtime_page/focus_freeze.rs"] pub(crate) mod focus_freeze;` 并在 `RuntimeSubTab::Families` 工具栏右侧接入 `self.render_focus_freeze_button(cx)`（保持 ≤ 800 行）。
5. 在 `src/views/runtime_family_row.rs` 展开的子进程行尾增加紧凑「参数 / Inspect」按钮，并在该行下方按需渲染 `self.render_inline_process_inspector(mem.pid, cx)`（保持 ≤ 800 行）。

## 验收标准
- [ ] `runtime::inspector` 全部单元测试通过。
- [ ] 生产代码零 `.unwrap()` / `.expect()` / `panic!()`；零新增外部依赖；所有修改文件 ≤ 800 行。
- [ ] 通过 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`./scripts/verify_guards.sh` 及定向测试。
- [ ] UI 视觉规范：中英文与深浅色模式下，「一键减负」按钮与子进程内联参数检视卡片排版整齐、不挤压溢出。
