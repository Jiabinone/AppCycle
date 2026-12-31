# 大文件雷达升级：热点目录聚合透视、仅看重复快筛与 Space Lens 直达

## 1. 背景与痛点
当前大文件雷达（`Cleanup -> 超大文件`）仅以扁平文件列表呈现扫描结果：
1. 当用户扫出上百个大文件（如 AI 模型权重 `.gguf`、录屏 `.mov`、安装包 `.dmg`）时，难以一眼判断究竟是哪几个父目录囤积了最多大文件，也无法直接跳转到该目录的「空间透视（Space Lens）」做深层清理。
2. 虽然已具备精确重复副本侦测（`duplicate_groups`）与「保留最新一键勾选冗余」，但缺少「仅看重复副本」筛选胶囊，用户在大量非重复大文件中逐条核对重复项效率较低。

## 2. 目标与范围
1. **核心层热点目录聚合 (`crates/appcycle-core/src/large_files/folders.rs`)**：
   - 新建独立子模块 `large_files::folders`（在 `large_files.rs` 仅加 `pub mod folders;`，严格保持 `large_files.rs` ≤ 775 行）。
   - 定义数据结构与纯函数：
     - `LargeFileFolderHotspot { folder_path: String, display_path: String, file_count: usize, total_bytes: u64, share_ratio: f32, dominant_kind: LargeFileKind }`
     - `aggregate_large_file_folders(items: &[LargeFileItem], max_folders: usize) -> Vec<LargeFileFolderHotspot>`：按每个大文件的父目录（`Path::parent`）聚合总占用、文件数、占全量扫描总大小的比例与占比最高的文件类型，按 `total_bytes` 降序、再按 `folder_path` 字典序稳定排序，最多返回 `max_folders` 项。
     - `item_matches_folder(item: &LargeFileItem, folder_path: &str) -> bool`：判断单个大文件的父目录是否精确匹配所选热点目录。
   - 提供完整单元测试（空列表、多目录聚合排序、占比计算、dominant_kind 决策、max_folders 截断、精确目录匹配）。
2. **UI 热点目录聚合条 + 仅看重复快筛 + Space Lens 直达 (`src/views/large_files_view/hotspots.rs`)**：
   - 新建 `src/views/large_files_view/hotspots.rs`（≤ 400 行），使用模块内轻量化状态（`thread_local!`，不修改 `roadmap_state.rs` 以避免并发冲突）维护：
     - `selected_folder: Option<String>`（当前选中的热点目录过滤）
     - `duplicates_only: bool`（是否仅看重复大文件）
     - 在重新扫描或切换自定义目录时自动复位失效的 `selected_folder` 与 `duplicates_only`。
   - **热点目录聚合条**：当扫描结果包含 ≥ 2 个不同父目录时，在统计与筛选栏下方渲染紧凑「热点目录 Top 5 / Top Folders」卡片：
     - 每枚目录卡片显示缩短目录名、大文件数、总占用与占比条；
     - 点击某热点目录即切换目录筛选（再次点击或点「全部目录 / All Folders」复位）；
     - 卡片右侧提供紧凑「空间透视 / Space Lens」直达按钮：点击后切换 `self.roadmap.cleanup_tab = CleanupSubTab::SpaceLens` 并调用 `self.trigger_space_scan(folder_path, cx)` 直接透视该目录。
   - **仅看重复筛选胶囊**：当 `report.duplicate_groups` 非空时，在筛选胶囊栏展示「仅看重复 (N) / Duplicates (N)」胶囊，与类型筛选、陈旧度（>180天）、热点目录筛选叠加生效。
   - 在 `src/views/large_files_view/actions.rs` 中将 `visible_large_file_items` 与目录筛选、重复副本集合过滤打通，确保复制/导出 Markdown、批量勾选与移除按钮全部与当前可见列表保持严格一致。

## 3. 非目标与红线
- 不修改 `crates/appcycle-core/src/lib.rs`、`src/views/roadmap_state.rs`、`src/views/cleanup_page.rs` 或 `src/i18n/large_files.rs`（新增双语文案直接通过 `pick_for(loc, zh, en)` 收口在 `hotspots.rs`）。
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()`，所有文件严格 ≤ 800 行，零新增外部 crate。
- 按钮与胶囊统一设置 `whitespace_nowrap()` 与紧凑间距，适配中英文与深浅色主题。

## 4. 验收标准
- `large_files::folders` 单元测试全绿。
- `large_files_view::hotspots` / `actions` 纯逻辑单元测试覆盖「热点目录 + 类型 + 陈旧 + 仅看重复」组合筛选、重扫状态复位与可见路径一致性。
- `./scripts/verify_guards.sh` 与 workspace clippy/test 全绿。
