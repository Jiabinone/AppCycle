# Spec: 运行监控「一键减负批量冻结」与子进程命令行/工作目录深度检视器

## 1. 背景与痛点
1. **高内存压力一键减负缺失**：macOS 统一内存环境下，开发者常同时运行多个重型应用，内存压力升高时虽然 AppCycle 已有带安全网的 `SIGSTOP` 冻结引擎与「恢复全部冻结」按钮，但用户仍需逐个查找并点击冻结，缺少正向的「一键减负（批量安全冻结大内存大户）」入口。
2. **子进程排障参数不可见**：在「运行监控 → 应用家族」展开子进程明细时，目前仅能看到 PID、进程名、CPU 与物理内存，开发者排查高负载的 `node` / `python` / `Helper` / `java` 进程时，无法直接查看其完整命令行参数（`argv`）、工作目录（`cwd`）与运行时长。

## 2. 目标与范围
1. **Core 减负候选引擎与进程深度检视 (`crates/appcycle-core/src/runtime/inspector.rs`)**：
   - **批量安全减负筛选（纯函数）**：
     - 新增 `HeavyFreezePlan { candidates: Vec<HeavyFreezeCandidate>, total_footprint_bytes: u64 }` 与 `HeavyFreezeCandidate { family_key, display_name, footprint_bytes, process_count }`；
     - 实现 `select_heavy_freeze_candidates(snapshot: &RuntimeSnapshot, min_bytes: u64, max_count: usize) -> HeavyFreezePlan`：自动排除受保护家族（`is_protected`）、已冻结家族（`is_frozen()`）、无活跃成员家族、含输入法/核心系统进程或 AppCycle 自身家族；仅保留物理内存 `>= min_bytes`（UI 默认 300 MiB）的家族，按 `total_footprint_bytes` 降序取前 `max_count`（UI 默认 5 个）。
   - **单进程只读深度检视器**：
     - 新增 `ProcessInspectDetail { pid: u32, ppid: u32, user: String, elapsed: String, exe_path: String, cwd: String, command_line: String }`；
     - 实现 `inspect_process_detail(pid: u32, fallback_exe: &str) -> Result<ProcessInspectDetail, String>`：通过纯只读方式（`/bin/ps -p <pid> -o ppid=,user=,etime=,command=` + 既有 `crate::proc_ffi::query_proc_cwd(pid)`）采集参数、用户、运行时长与工作目录，并提供纯函数 `parse_ps_inspect_line(pid: u32, line: &str, exe_path: String, cwd: String) -> Option<ProcessInspectDetail>` 便于无副作用单元测试；
     - 实现 `format_process_inspect_markdown(detail: &ProcessInspectDetail, loc: Locale) -> String` 用于一键复制排障信息。
   - 在 `crates/appcycle-core/src/runtime.rs` 中仅增加 `#[path = "runtime/inspector.rs"] pub mod inspector;` 与最小 re-export（保持 ≤ 800 行）。
2. **UI 一键减负与进程参数检视 (`src/views/runtime_page/focus_freeze.rs` + 最小接入 `src/views/runtime_page.rs` 与 `src/views/runtime_family_row.rs`)**：
   - **工具栏「一键减负」按钮**：在 `RuntimeSubTab::Families` 子工具栏右侧接入 `render_focus_freeze_button(cx)`：
     - 实时计算 `select_heavy_freeze_candidates(&self.runtime.snapshot, 300 * 1024 * 1024, 5)`；
     - 有候选时高亮展示（如 `❄ 一键减负 (3 · 2.1 GB)` / `❄ Freeze Heavy (3 · 2.1 GB)`），点击后在后台依次调用既有安全冻结函数 `freeze_app_family` 批量冻结候选家族，自动刷新采样，写入 `HistoryKind::Config` 记录并弹出双语 Toast（提示已冻结家族数与随时可通过三联卡「全部解冻」恢复）；无候选时置灰提示。
   - **子进程内联参数检视**：在 `src/views/runtime_family_row.rs` 展开的子进程行尾新增紧凑「参数 / Inspect」按钮；模块内以轻量 `RefCell<Option<ProcessInspectState>>` 保存当前展开检视的 PID 与结果（零改动 `src/app_view.rs` 与 `src/views/roadmap_state.rs`），点击后后台只读拉取 `inspect_process_detail` 并在该子进程下方渲染紧凑等宽信息卡片（展示 `CWD`、运行时间、`Command`，并提供「复制命令 / Copy Cmd」与「复制详情 / Copy MD」按钮）。

## 3. 安全与硬性红线
- 批量冻结严格复用既有 `freeze_app_family`（自带受保护进程过滤、启动时间戳校验与退出自动解冻安全网），绝不冻结系统进程、输入法或 AppCycle 自身。
- 零新增外部 crate；生产代码严禁 `.unwrap()` / `.expect()` / `panic!()`；所有文件 ≤ 800 行。
- 完整中英文双语对齐（`pick_for(loc, zh, en)`）。

## 4. 验证方案
- 单元测试覆盖：`select_heavy_freeze_candidates`（过滤保护进程/已冻结/低于阈值、按内存降序、截断 `max_count`、累计体积计算）、`parse_ps_inspect_line`（带空格路径与复杂参数解析、空行/非法行容错）、`format_process_inspect_markdown` 双语输出。
- 执行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core runtime::inspector` 与 `./scripts/verify_guards.sh`。
