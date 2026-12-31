# 全机 Universal 二进制批量瘦身工作台（Universal Batch Slimmer UI）

## 1. 背景与用户痛点
Apple Silicon（`arm64`）Mac 上大量主流应用打包了 `arm64 + x86_64` Universal Fat 二进制，常年白占 2–10 GB SSD 空间。AppCycle 已在 `crates/appcycle-core/src/slimmer/batch.rs` 中实现了纯 Rust Mach-O Fat 解析扫描引擎、安全跳过护栏（系统/受保护/运行中/不支持架构）、批量瘦身执行器与 Markdown 报告渲染，但目前仅在无头 CLI (`appcycle slim`) 中可用，桌面端 GUI 尚无全机批量瘦身入口，用户只能逐个点开应用详情页手动处理。

本需求在「系统清理 (`--nav cleanup`)」下新增「二进制瘦身 / Binary Slimmer」子标签页，将全机 Universal 二进制批量瘦身能力端到端交付给桌面端用户。

## 2. 目标与范围
1. **核心层导出补齐 (`crates/appcycle-core/src/slimmer/batch.rs`)**：
   - 新增 `export_universal_slim_report_to_downloads(report: &UniversalSlimReport, locale: Locale) -> Result<String, String>`：
     - 调用 `format_universal_slim_markdown(report, locale)` 渲染双语报告；
     - 使用 `crate::fs_utils::unique_export_path` 与 `write_file_atomic_nofollow`（权限 `0o600`）原子写入 `~/Downloads/AppCycle-Universal-Slim-<YYYYMMDD-HHMMSS>.md`，返回绝对路径字符串。
   - 补充单元测试覆盖导出文件内容、文件权限与空候选场景。
2. **UI 状态模型 (`src/views/roadmap_state.rs`)**：
   - `CleanupSubTab` 新增 `UniversalSlim` 枚举值；
   - 新增 `UniversalSlimUiState` 并挂入 `RoadmapState`：
     - `scanned_once: bool`
     - `scanning: bool`
     - `running: bool`
     - `only_eligible: bool`
     - `confirm_armed: bool`
     - `report: Option<UniversalSlimReport>`
     - `selected_paths: HashSet<String>`
     - `cancel_flag: Option<Arc<AtomicBool>>`
     - `progress: Option<(usize, usize, String)>`
     - `last_summary: Option<BatchSlimSummary>`
     - `error: Option<String>`
3. **独立子视图模块 (`src/views/universal_slim_view.rs`)**：
   - **触发扫描**：首次切入该子标签或点击「重新扫描 / Rescan」时，在后台线程基于当前 `self.apps` 调用 `scan_universal_apps(&apps, 1024 * 1024, None)`（至少可省 1 MB）；扫描完成后自动默认勾选所有 `blocked_reason.is_none()` 的可瘦身候选，并重置 `confirm_armed = false`。
   - **顶部摘要卡片与操作栏**：
     - 展示 4 项核心指标：已扫描应用数、可瘦身数量、已选预计释放空间 / 总可释放空间、受阻跳过数量；
     - 操作按钮：
       - 「仅看可瘦身 / Eligible Only」筛选胶囊；
       - 「全选可瘦身 / Select Eligible」与「清空选择 / Clear」；
       - 「复制报告 / Copy Markdown」与「导出报告 / Export .md」（调用新增导出函数并弹双语 Toast）；
       - 「重新扫描 / Rescan」；
       - 主操作按钮（两段式安全确认）：未武装时显示「批量瘦身 (N · X MB) / Slim Selected (N · X MB)」，点击进入确认武装态，显示「确认移除冗余架构 / Confirm Slim」与「取消 / Cancel」；执行中显示实时进度条（当前序号/总数、当前应用名）与「停止 / Stop」取消按钮。
   - **异步安全批量瘦身执行**：
     - 后台按选中路径顺序逐项执行（通过 `slim_universal_apps_batch` 或逐项封装调用并检查 `AtomicBool` 取消标志），避免主线程卡顿；
     - 完成后汇总 `BatchSlimSummary`：累加 `self.reclaimed_total_bytes`、刷新 `self.volume_space`、向操作历史写入 `HistoryKind::Clean` 记录、展示成功/跳过/失败双语汇总横幅与 Toast，并自动触发一次重扫刷新候选列表。
   - **候选列表区**：
     - 展示每款候选应用的名称、版本、Fat 二进制数量、Universal 总占用、预计释放体积（高亮绿色）、应用路径（`shorten_home`）；
     - 可瘦身项带勾选框（可点击切换）；受阻项（如运行中、系统保护、非 Apple Silicon）禁用勾选并以醒目徽标展示 `blocked_reason`；
     - 空态与非 Apple Silicon 环境友好提示，无假按钮、无开发者内部备注。
4. **最小接线 (`src/views/mod.rs`, `src/views/cleanup_page.rs`, `src/views/purge_view.rs`)**：
   - `src/views/mod.rs` 注册 `pub mod universal_slim_view;`；
   - `src/views/cleanup_page.rs` 在 `match self.roadmap.cleanup_tab` 分发 `CleanupSubTab::UniversalSlim`；
   - `src/views/purge_view.rs` 的 `render_cleanup_sub_tabs` 改为紧凑数组迭代渲染并增加「二进制瘦身 / Binary Slimmer」标签（确保 `purge_view.rs` 行数保持在 790 行以内）。

## 3. 安全与工程红线
- 生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`；
- 所有 Rust 源文件严格 ≤ 800 行；
- 零新增外部 crate，保持 `--locked` 构建与 Release `.app` ≤ 8.0 MB；
- 完整中英文双语文案对齐，按钮加 `whitespace_nowrap()` 防窄窗折行裁切。

## 4. 验收标准
- `cargo test --locked -p appcycle-core slimmer` 与 `cargo test --locked --bin appcycle` 全绿；
- `./scripts/verify_guards.sh` 通过（无超 800 行文件、无生产 unwrap/panic）；
- `cargo clippy --locked --workspace --all-targets -- -D warnings` 与 `cargo fmt --all -- --check` 零警告通过；
- 中英文深浅色模式在 `--nav cleanup` 下「二进制瘦身」子标签布局整洁、无溢出遮挡。
