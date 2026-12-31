# Cleanup Item Quick-Peek Inspector & Reclaimable Audit Report

## 1. 背景与用户痛点
在 `Cleanup -> 系统清理` 中，用户经常面对数十条 GB 级缓存、孤儿残留、Xcode/容器或 AI 模型目录（例如 `~/Library/Caches/com.xxx` 或 `~/Library/Application Support/OldApp`）。当前存在两个高频痛点：
1. **清理前无法就地透视目录内部构成**：用户只能看到顶层路径与总大小，若想确认里面到底是日志、模型权重还是可丢弃缓存，必须频繁切出到 Finder 逐层翻看；
2. **缺少清理清单审计导出**：运维或清理前留档时，无法一键复制当前可见/已勾选清理项的分类汇总与 Markdown 明细报告。

## 2. 目标与范围
### 2.1 Core 层（`crates/appcycle-core/src/cleanup/inspect.rs`）
- 数据结构：
  - `CleanupChildEntry`：`name: String`、`path: String`（缩短后的 `~/...` 路径）、`is_dir: bool`、`is_symlink: bool`、`size_bytes: u64`、`share_pct: f32`（占目标总大小百分比，0.0–100.0）。
  - `CleanupPeekSnapshot`：`target_path: String`、`exists: bool`、`is_dir: bool`、`total_bytes: u64`、`direct_entries: usize`、`file_count: usize`、`dir_count: usize`、`truncated: bool`、`top_children: Vec<CleanupChildEntry>`。
- 核心函数：
  - `peek_cleanup_target(raw_path: &str, max_children: usize) -> Result<CleanupPeekSnapshot, String>` 与可测版 `peek_cleanup_path(path: &Path, max_children: usize) -> Result<CleanupPeekSnapshot, String>`：
    - 展开 `~` 并用 `symlink_metadata` 检查（若本身为符号链接，仅返回单条元信息绝不跟随）；
    - 若为普通文件，返回文件大小与 `is_dir: false`；
    - 若为目录，读取直接子项（上限 512 项防止超大目录卡顿，超出时标 `truncated: true`），对非符号链接子目录调用 `dir_size_bounded(&child, 8_000)` 估算体积，按 `size_bytes` 降序取前 `max_children`（默认 8）项并计算 `share_pct`。
  - `format_cleanup_report_markdown(items: &[CleanupItem], scope_label: &str, loc: Locale) -> String`：
    - 输出结构化双语 Markdown 审计报告：顶部汇总（范围、总项数、总可释放体积、已勾选数与体积），按 `CleanupKind` 分组统计表，以及按体积降序排列的清理明细表（转义 `|` 与换行、净化控制字符）。
- 在 `crates/appcycle-core/src/cleanup.rs`（当前 512 行）：
  - 声明 `#[path = "cleanup/inspect.rs"] pub mod inspect;` 并重导出 `CleanupChildEntry`、`CleanupPeekSnapshot`、`peek_cleanup_target`、`format_cleanup_report_markdown`。

### 2.2 UI 层（`src/views/cleanup_page/peek_drawer.rs` + `src/views/cleanup_page.rs`）
- 在 `src/views/cleanup_page/peek_drawer.rs` 使用 `thread_local! RefCell` 维护展开状态与内存缓存（`expanded_paths: HashSet<String>`、`loading_paths: HashSet<String>`、`cache: HashMap<String, Result<CleanupPeekSnapshot, String>>`），**不改动** `src/views/roadmap_state.rs` 或 `src/views/mod.rs`！
- 交互与视觉：
  - **摘要区「复制清单 / Copy Report」按钮**：在系统清理顶部操作按钮栏新增紧凑按钮，点击后调用 `format_cleanup_report_markdown` 将当前筛选可见的清理清单写入剪贴板并弹出双语 Toast（含项数与总可释放体积）。
  - **单行「检视 / Peek」（展开后「收起 / Hide」）按钮**：位于每条清理项行尾「定位 / Reveal」按钮左侧（点击时 `cx.stop_propagation()` 不误触复选框）。
  - **内联目录透视抽屉**：展开后直接在该清理项下方渲染紧凑子面板：
    - 加载态显示「正在分析目录构成… / Inspecting folder contents…」，支持「重新扫描 / Refresh」；
    - 展示直接子项总数、文件数/目录数（若截断附提示），以及 Top 8 最大子项列表（图标/类型标签 `[DIR]`/`[FILE]`、名称、紧凑体积占比条、精确大小，点击单项可 `reveal_in_finder` 直达该子项）。
- `src/views/cleanup_page.rs` 当前 783 行，**严禁突破 800 行**：将每条清理项行尾的「检视 + 定位」按钮组渲染直接委托给 `peek_drawer.rs`（替换原 `clean-finder` 30 行内联代码），使 `cleanup_page.rs` 改动后总行数反而缩减至 `<= 770` 行！

## 3. 安全与技术红线
- 零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`，所有 `.rs` 文件 `<= 800` 行；
- 零新增外部 crate；
- 目录透视纯只读操作，严格 `symlink_metadata` 拒绝跟随符号链接，受条目数与 `dir_size_bounded` 双重上限保护，后台线程异步执行不阻塞 GPUI 主线程；
- 中英文（`zh-Hans` / `en`）与深浅色主题完整对齐。

## 4. 验证标准
- `crates/appcycle-core/src/cleanup/inspect.rs` 单元测试覆盖：`peek_cleanup_path`（多子目录与文件降序排序与占比、单文件目标、符号链接不跟随、不存在路径报错）、`format_cleanup_report_markdown`（中英文输出、Markdown 表格转义与汇总统计）；
- `src/views/cleanup_page/peek_drawer.rs` 单元测试覆盖状态切换与双语提示辅助函数；
- `./scripts/verify_guards.sh`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core cleanup`、`cargo test --locked --bin appcycle` 全绿。
