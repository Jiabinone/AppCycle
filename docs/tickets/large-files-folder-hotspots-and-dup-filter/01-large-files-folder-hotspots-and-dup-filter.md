# Ticket 01: 大文件雷达升级（热点目录聚合透视 + 仅看重复快筛 + Space Lens 直达）

## 目标
基于 [large-files-folder-hotspots-and-dup-filter.md](../../specs/large-files-folder-hotspots-and-dup-filter.md)，在 `large_files` 核心层新增热点目录聚合引擎，并在 `large_files_view` 中实现热点目录卡片、Space Lens 一键直达与「仅看重复副本」组合快筛。

## 允许修改文件 (`owned_paths`)
- `crates/appcycle-core/src/large_files.rs`
- `crates/appcycle-core/src/large_files/folders.rs`（新建）
- `src/views/large_files_view.rs`
- `src/views/large_files_view/actions.rs`
- `src/views/large_files_view/hotspots.rs`（新建）
- `docs/specs/large-files-folder-hotspots-and-dup-filter.md`
- `docs/tickets/large-files-folder-hotspots-and-dup-filter/01-large-files-folder-hotspots-and-dup-filter.md`

## 实施步骤
1. **Core 层热点目录聚合**：
   - 新建 `crates/appcycle-core/src/large_files/folders.rs`，实现 `LargeFileFolderHotspot`、`aggregate_large_file_folders(items, max_folders)` 与 `item_matches_folder(item, folder_path)`。
   - 在 `crates/appcycle-core/src/large_files.rs` 顶部仅添加 `pub mod folders;`，核对行数严格 ≤ 800 行。
   - 编写单元测试覆盖空输入、多目录排序、占比总和、dominant_kind 与精确匹配。
2. **UI 热点目录与重复快筛模块**：
   - 新建 `src/views/large_files_view/hotspots.rs`，实现：
     - `thread_local!` 状态存取函数（`active_folder_filter`、`set_folder_filter`、`is_duplicates_only`、`toggle_duplicates_only`、`reconcile_filters_for_report`、`reset_hotspot_filters`）。
     - 热点目录聚合栏渲染（Top 5 目录卡片：目录名、文件数、占用、轻量占比条、选中高亮与「空间透视 / Space Lens」直达按钮）。
     - 「仅看重复 (N) / Duplicates (N)」筛选胶囊渲染。
     - 组合过滤辅助函数单元测试。
3. **视图与动作接线**：
   - 更新 `src/views/large_files_view/actions.rs` 中的 `visible_large_file_items`（联动 `active_folder_filter` 与 `is_duplicates_only` 过滤重复路径集合），并在切目录/重扫时调用 `reset_hotspot_filters()`。
   - 在 `src/views/large_files_view.rs` 中引入 `mod hotspots;`，在筛选胶囊区挂载「仅看重复」胶囊、在列表上方挂载热点目录聚合栏，并在扫描完成回调中调用 `reconcile_filters_for_report`。
   - 严格核对 `large_files_view.rs`、`actions.rs`、`hotspots.rs` 均 ≤ 800 行。

## 验证清单
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core large_files`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle large_files`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
- `./scripts/verify_guards.sh`
