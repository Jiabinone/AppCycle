# Universal 二进制瘦身工作台升级：行内 Mach-O 分片明细抽屉、多维排序与一键退出运行中应用

## 1. 背景与目标
「系统清理 → 二进制瘦身」（`src/views/universal_slim_view.rs`）已支持全机 Universal (arm64 + x86_64) 应用扫描与批量瘦身，但在真实使用中存在三个高频痛点：
1. **黑盒焦虑**：候选行仅显示「N 个 Fat 二进制 · 可释放 X MB」，用户无法在执行 `lipo` 瘦身前透视 `.app` 内部具体是哪些 Mach-O 文件（如主可执行文件、Electron Framework、动态库）贡献了冗余 x86_64 分片；
2. **运行态阻塞断链**：运行中的应用会被标记为「应用运行中（请先退出）」而无法勾选，用户必须切出 AppCycle 手动退出应用再返回重扫，体验割裂；
3. **筛选排序单一**：目前仅有「仅看可瘦身」单开关与固定排序，无法快速聚焦「仅运行中待退出」或按 Fat 文件数/总胖体积/名称排序。

## 2. 核心领域层设计（`crates/appcycle-core/src/slimmer/inspect.rs`）
在 `crates/appcycle-core/src/slimmer.rs` 中仅增加 1 行 `pub mod inspect;`（保持在 760 行左右，远低于 800 行红线），在 `crates/appcycle-core/src/slimmer/inspect.rs`（≤ 420 行）实现：

1. **逐文件 Fat Mach-O 透视**：
   - `FatBinaryEntry`（`Serialize, Deserialize, Clone, Debug, PartialEq, Eq`）：
     - `relative_path: String`（相对于 `.app` 的路径，如 `Contents/MacOS/Foo`）
     - `file_bytes: u64`（文件总大小）
     - `reclaim_bytes: u64`（可剥离的非本机架构字节数）
     - `kept_bytes: u64`（`file_bytes.saturating_sub(reclaim_bytes)`）
   - `UniversalBinaryBreakdown`（`Serialize, Deserialize, Clone, Debug, PartialEq, Eq`）：
     - `app_path: String`
     - `total_fat_files: usize`
     - `total_universal_bytes: u64`
     - `total_reclaim_bytes: u64`
     - `truncated: bool`（是否触发目录遍历或展示上限截断）
     - `entries: Vec<FatBinaryEntry>`（按 `reclaim_bytes` 降序排列，最多返回 Top 40 条）
   - `inspect_app_universal_binaries(app_path: &Path) -> Result<UniversalBinaryBreakdown, String>`：
     - 安全遍历 `.app/Contents`（严格跳过符号链接 `symlink_metadata`，限定最大遍历深度 10 与最大节点数 12_000）；
     - 复用 `crate::slimmer::inspect_universal_macho_slice_bytes(&entry_path)` 零子进程纯 Rust 解析每个常规文件的 Fat Mach-O 头；
     - 返回准确汇总与 Top 40 明细。
2. **多维排序与状态快筛纯函数**：
   - `SlimFilterMode`：`All` / `Eligible` / `Running` / `Blocked`；
   - `SlimSortMode`：`ReclaimDesc`（默认）/ `TotalDesc` / `BinariesDesc` / `NameAsc`；
   - `filter_and_sort_slim_candidates<'a>(candidates: &'a [UniversalSlimCandidate], filter: SlimFilterMode, sort: SlimSortMode, is_arm64: bool) -> Vec<&'a UniversalSlimCandidate>`；
   - `count_slim_filter_buckets(candidates: &[UniversalSlimCandidate], is_arm64: bool) -> SlimFilterCounts`（返回 `all`, `eligible`, `running`, `blocked` 计数）。
3. **Markdown 明细报告导出**：
   - `format_app_fat_breakdown_markdown(app_name: &str, breakdown: &UniversalBinaryBreakdown, loc: Locale) -> String`（复用 `escape_markdown_cell`，用于抽屉内一键复制审计明细）。

## 3. 桌面端 UI 设计（`src/views/universal_slim_view/`）
新建 `src/views/universal_slim_view/inspect_drawer.rs`（≤ 440 行），并在 `src/views/universal_slim_view.rs` 与 `src/views/universal_slim_view/list.rs` 中完成轻量接线：

1. **模块内轻量状态**（`OnceLock<Mutex<SlimInspectUiState>>`，不修改 `roadmap_state.rs`）：
   - `filter: SlimFilterMode`、`sort: SlimSortMode`；
   - `expanded_app_path: Option<String>`、`loading_path: Option<String>`、`cache: HashMap<String, Result<UniversalBinaryBreakdown, String>>`；
   - `quitting_app_path: Option<String>`。
2. **候选列表顶部筛选与排序条**：
   - 左侧 4 枚状态快筛胶囊（带实时计数）：`全部 (N)` / `可瘦身 (N)` / `运行中 (N)` / `受限 (N)`；
   - 右侧 4 枚排序胶囊：`可释放 ↓` / `胖体积 ↓` / `文件数 ↓` / `名称 A-Z`。
3. **行尾增强操作**：
   - 每条候选行增加紧凑 **「明细 / Inspect」** 按钮（展开时高亮），点击后异步调用 `inspect_app_universal_binaries` 并缓存结果；
   - 对运行中且无其他受阻原因的候选行（`cand.running && cand.blocked_reason.is_none()`），增加 **「优雅退出 / Quit」** 按钮：
     - 点击后在后台线程调用 `appcycle_core::process::quit_app(&cand.bundle_id, &cand.app_name)`；
     - 成功退出后弹双语 Toast 并自动调用 `trigger_universal_slim_scan(cx)` 刷新列表，使该应用立即可勾选瘦身；
     - 若用户取消或退出失败，展示清晰 Toast 错误，不阻塞界面。
4. **行内 Mach-O 分片明细抽屉**：
   - 展开在对应候选行正下方，展示：
     - 头部汇总（Fat 文件总数、总胖体积、预计释放 x86_64、是否截断提示）+「复制明细 / Copy」与「Finder 定位 / Reveal」按钮；
     - 逐条展示 Top Mach-O 相对路径、文件大小、可释放大小与占比微条（最多首屏展示 12 条，可一键切换展开全部 Top 40）。
- 严格遵循深浅色语义色板与中英文双语对齐，所有胶囊/按钮 `whitespace_nowrap()` 防挤压折行。

## 4. 质量与验证要求
- Core 单测覆盖：合成合法 Fat Mach-O 临时 `.app` 目录解析（含软链跳过、多文件按可释放降序、汇总计算）、`SlimFilterMode` / `SlimSortMode` 全组合、`format_app_fat_breakdown_markdown` 双语输出。
- UI 单测覆盖：筛选切换与排序状态辅助、占比宽度计算与空态提示文案。
- 通过 `./scripts/verify_guards.sh`、`cargo fmt --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings` 及定向单测；合入主仓后执行 `--nav cleanup` 中英文深浅色 Zero-Hijack 视觉快检。
