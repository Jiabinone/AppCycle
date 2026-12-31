# 运行监控孤儿/暗桩进程智能分流、一键批量清理与审计导出

## 1. 背景与用户痛点
AppCycle 的「运行监控 -> 孤儿进程 (`--nav runtime`)」可精准识别脱离宿主应用的「疑似卸载残留 (`UninstalledResidual`)」与「后台常驻暗桩 (`BackgroundAgent`)」。但当前页面仅支持逐条点击结束，存在三大高频运维痛点：
1. 无法按风险类别快速聚焦（例如只看「疑似卸载残留」或只看「后台常驻暗桩」）；
2. 当某款大厂软件卸载后留下 5–10 个僵尸助手进程时，用户只能逐条二次确认终结，效率低下；
3. 缺乏孤儿进程的汇总指标与 Markdown/JSON 审计报告导出能力，不便排障留档或与团队共享。

## 2. 目标与范围
1. **核心领域子模块 (`crates/appcycle-core/src/runtime/orphans_audit.rs`，在 `crates/appcycle-core/src/runtime.rs` 以 `pub mod orphans_audit;` 挂载)**：
   - 定义 `OrphanKindFilter`：`All`、`UninstalledResidual`、`BackgroundAgent`；
   - 定义 `OrphanAuditSummary`（`Serialize`/`Deserialize`）：
     - `total_count: usize`
     - `uninstalled_count: usize`
     - `background_agent_count: usize`
     - `protected_count: usize`
     - `safe_batch_cleanable_count: usize`
     - `total_footprint_bytes: u64`
     - `cleanable_footprint_bytes: u64`
   - 核心纯函数：
     - `summarize_orphan_processes(items: &[OrphanProcessItem]) -> OrphanAuditSummary`
     - `filter_orphan_processes<'a>(items: &'a [OrphanProcessItem], filter: OrphanKindFilter, query: &str) -> Vec<&'a OrphanProcessItem>`（支持按名称、可执行路径、PID 与关联启动项标签匹配）
     - `collect_safe_batch_orphan_targets<'a>(items: &'a [OrphanProcessItem]) -> Vec<&'a OrphanProcessItem>`：**严格安全白名单**，仅收集 `kind == OrphanProcessKind::UninstalledResidual && !is_protected && pid > 1` 的进程，绝不批量误杀后台常驻暗桩或受保护进程；
     - `format_orphans_audit_markdown(items: &[OrphanProcessItem], filter: OrphanKindFilter, locale: Locale) -> String`（使用 `escape_markdown_cell` 防表格注入与终端控制字符污染）；
     - `export_orphans_audit_json_to_downloads(items: &[OrphanProcessItem], filter: OrphanKindFilter, locale: Locale) -> Result<String, String>`（使用 `unique_export_path` + `write_file_atomic_nofollow` 以 `0o600` 权限写入 `~/Downloads/AppCycle-Orphans-<YYYYMMDD-HHMMSS>.json`）。
   - 完整单元测试覆盖：类别与关键词筛选、汇总统计、受保护/后台暗桩不被纳入批量目标、Markdown 特殊字符转义、JSON 原子导出与权限。
2. **独立视图子模块 (`src/views/runtime_orphans_extra.rs`，通过 `#[path = "runtime_orphans_extra.rs"] mod runtime_orphans_extra;` 挂载在 `src/views/runtime_ports_orphans.rs`)**：
   - 采用与 `cleanup_page/peek_drawer.rs` 一致的轻量 `thread_local! { RefCell<OrphansToolbarState> }` 管理 `kind_filter: OrphanKindFilter` 与 `batch_confirm_armed: bool`，避免修改已达 795 行的 `src/app_view.rs` 及 `roadmap_state.rs`；
   - 渲染紧凑顶部工具栏：
     - 左侧：分类筛选胶囊（全部 / 疑似卸载残留 / 后台暗桩 + 各自计数）及总内存占用摘要；
     - 右侧：「复制审计 / Copy Report」、「导出 JSON / Export JSON」、以及两段式「一键清理残留 (N) / Clean Leftovers (N)」安全按钮（当 `safe_batch_cleanable_count == 0` 时展示禁用态；点击进入武装态显示「确认终结 N 项 / Confirm Kill N」与「取消 / Cancel」）；
   - 后台批量安全终结逻辑：
     - 基于 `collect_safe_batch_orphan_targets` 快照生成 `(pid, start_tvsec, exe_path, name)` 目标列表；
     - 后台逐项调用 `appcycle_core::runtime_control::terminate_single_process(pid, start_tvsec, &exe_path, false)`（带 PID 复用防误杀校验与温和 SIGTERM），统计成功/跳过/失败数；
     - 记录 `HistoryKind::Clean` 历史日志，弹出双语汇总 Toast，并触发 `trigger_runtime_refresh`。
3. **最小接线 (`src/views/runtime_ports_orphans.rs`)**：
   - 引入 `runtime_orphans_extra`；
   - 在 `render_runtime_orphans_list` 中调用 `filter_orphan_processes` 应用类别+搜索过滤，并在顶部插入 `render_orphans_toolbar(cx)`；
   - 保持 `runtime_ports_orphans.rs` 严格 ≤ 760 行。

## 3. 安全与工程红线
- 生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`；
- 批量终结严格限定于非受保护的 `UninstalledResidual` 进程，且必须经过 `start_tvsec + exe_path` 身份复核；
- 零新增外部 crate，所有文件严格 ≤ 800 行；
- 完整中英文双语对齐与窄窗不折行排版。

## 4. 验收标准
- `cargo test --locked -p appcycle-core orphans_audit` 与 `cargo test --locked --bin appcycle` 全绿；
- `./scripts/verify_guards.sh` 通过；
- `cargo clippy --locked --workspace --all-targets -- -D warnings` 与 `cargo fmt --all -- --check` 零警告通过；
- `--nav runtime` 切换至孤儿进程视图，在中英文及深浅色主题下胶囊筛选、报告导出与两段式清理按钮排版整洁无溢出。
