# 空间透视升级：目录类型占比条、智能筛选与当前目录 Top 大文件透视（Spec）

## 1. 背景与用户痛点
「空间透视（Space Lens）」目前支持快捷目录切换、原生自定义目录选择、面包屑/上级导航、按单层子项体积排序及 Markdown 导出。但在实际清理 `~/Downloads`、`~/Library` 或项目目录时，存在三个高频痛点：
1. 只能看到孤立的子项体积条，缺少整个目录的「类型占用全景构成」（目录 vs 镜像归档 vs AI 模型 vs 音视频 vs 图片 vs 文档代码）；
2. 子项较多时无法按「仅目录 / 仅文件 / 仅可清理（排除受保护项）」一键降噪；
3. 想直接揪出隐藏在当前目录多层子文件夹下的最大单文件时，必须跳出空间透视再去大文件雷达重新选目录扫描。

## 2. 目标与范围
1. **核心分布分析与有界 Top 文件引擎（`crates/appcycle-core/src/space_lens/breakdown.rs`）**：
   - 筛选枚举 `SpaceEntryFilter::{All, DirsOnly, FilesOnly, CleanableOnly}` 与纯函数 `filter_space_entries(entries: &[SpaceEntry], filter: SpaceEntryFilter) -> Vec<SpaceEntry>`。
   - 类型分类 `SpaceCategory::{Directory, ArchiveAndImage, AiModel, Media, ImageDesign, CodeAndDoc, Other}`（均提供 `label_for(loc: Locale)` 与 `color() -> u32`），以及纯函数 `analyze_space_breakdown(entries: &[SpaceEntry]) -> SpaceBreakdown`：
     - 统计每类总字节数、条目数与占比（按 `size_bytes` 降序，忽略 0 字节桶）。
     - 扩展名识别覆盖常见 macOS/开发者格式（如 `.dmg/.pkg/.iso/.zip/.tar/.gz/.xz/.7z`、`.gguf/.safetensors/.ckpt/.bin/.onnx/.mlmodel`、`.mp4/.mov/.mkv/.mp3/.wav/.flac`、`.png/.jpg/.webp/.psd/.fig/.svg`、`.pdf/.md/.json/.yaml/.rs/.ts/.py` 等）。
   - 当前目录深层 Top 单文件扫描 `scan_dir_top_files(root_spec: &str, limit: usize) -> Result<Vec<SpaceTopFile>, String>`：
     - 严格有界遍历（最多访问 80,000 个文件系统节点，深度上限 16），全程使用 `symlink_metadata` 跳过符号链接避免死循环与跨目录越界；
     - 基于 `allocated_file_bytes` 统计真实物理占用，复用 `is_space_protected_path` 标记受保护文件；
     - 返回按 `size_bytes` 降序截断的 Top N 文件（含 `name`、`rel_path`、`path`（缩短路径）、`size_bytes`、`protected`、`category`）。
2. **空间透视 UI 升级（`src/views/space_lens_view.rs` + `src/views/space_lens_view/breakdown_ui.rs`）**：
   - 使用模块级 `OnceLock<Mutex<SpaceLensExtraUiState>>` 缓存当前 `SpaceEntryFilter` 以及按 `root_path` 关联的 Top 10 单文件扫描状态（展开/加载/结果/错误），切换目录时自动清空旧目录 Top 文件缓存（**零修改 `roadmap_state.rs`**）。
   - 在目录子项列表上方展示：
     - **类型构成堆叠色条（Segmented Bar）+ 紧凑分类图例**（最多展示 Top 6 类别及占比）；
     - **智能筛选胶囊栏**（全部 / 仅目录 / 仅文件 / 仅可清理，带对应命中数）与右侧「深层 Top 文件 / Top Files」展开开关按钮；
     - 展开「深层 Top 文件」时按需异步调用 `scan_dir_top_files(&root, 10)`，列出最多 10 个最大单文件（显示相对路径、分类徽章、真实占用、一键 `Finder` 定位及非受保护项触发既有 `PendingRoadmapConfirm::SpaceDelete` 确认删除）。

## 3. 非目标与技术红线
- 不改动 `crates/appcycle-core/src/lib.rs`、`src/views/mod.rs`、`src/views/roadmap_state.rs`。
- 不新增外部 crate。
- 所有改动/新建 Rust 文件严格 `<= 800` 行；生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- 完整支持中英文（`zh-Hans` / `en`）与深浅色主题，无截断或溢出。

## 4. 验证标准
- `crates/appcycle-core` 新增单元测试覆盖：`analyze_space_breakdown` 分类与占比计算、`filter_space_entries` 4 种模式语义、`scan_dir_top_files` 多层目录排序/截断/软链跳过与不存在目录报错。
- `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core space_lens` 与 `./scripts/verify_guards.sh` 全绿。
