# Spec: 空间透视多选批量安全清理与自定义目录快捷书签

## 1. 背景与痛点
`Cleanup → 空间透视`（`src/views/space_lens_view.rs`）已支持任意目录扫描、类型占比条与当前目录 Top 10 大文件透视，但在高频磁盘瘦身场景下仍有两处明显摩擦：
1. **逐条删除效率低**：清理 `~/Downloads`、缓存目录或项目目录时常需一次移除多个子项，目前每次只能删 1 条并触发整目录重新扫描，操作繁琐；
2. **常用目录无法收藏**：顶部预设入口固定为 5 个系统目录，开发者常用的 `~/Developer`、`~/Projects`、外置硬盘等每次都必须重新通过系统文件选择器挑选。

## 2. 产品目标与核心能力
### 2.1 Core 领域层（`crates/appcycle-core/src/space_lens/batch_ops.rs`）
在 `crates/appcycle-core/src/space_lens.rs` 顶部新增 `pub mod batch_ops;`（不触碰 `lib.rs` 与 `settings.rs`）：
- **批量安全清理引擎**：
  - `SpaceBatchPlan` 结构体（`targets: Vec<(String, u64)>`, `skipped_protected: usize`, `total_bytes: u64`）；
  - `plan_space_batch_delete(entries: &[SpaceEntry], selected_paths: &HashSet<String>) -> SpaceBatchPlan`：仅纳入当前快照中存在、已选中且 `!entry.protected && !is_space_protected_path(...)` 的路径，统计被保护跳过数与预计释放总字节；
  - `SpaceBatchDeleteReport` 结构体（`deleted_count: usize`, `reclaimed_bytes: u64`, `failed: Vec<(String, String)>`）；
  - `delete_space_entries_batch(targets: &[(String, u64)], use_trash: bool) -> SpaceBatchDeleteReport`：逐项调用 `crate::space_lens::delete_space_entry`，单条失败记录错误但不中断其余安全项。
- **自定义目录快捷书签存储**：
  - `SpaceBookmark` 结构体（`label: String`, `path: String`）；
  - 持久化路径：`~/.appcycle/space_bookmarks.json`（使用 `write_file_atomic_nofollow`，严格 `0o600` 权限，防软链覆盖）；
  - 提供纯路径参数化函数便于隔离单测：`load_space_bookmarks_from(path: &Path)`、`save_space_bookmarks_to(path: &Path, bookmarks: &[SpaceBookmark])`、`add_space_bookmark(bookmarks: &mut Vec<SpaceBookmark>, raw_dir: &str) -> Result<bool, String>`、`remove_space_bookmark(bookmarks: &mut Vec<SpaceBookmark>, dir: &str) -> bool`（上限 8 条、自动规范化与去重、`shorten_home` 展示友好标签）；以及默认入口 `load_space_bookmarks()` / `save_space_bookmarks()`。

### 2.2 Desktop UI 层（`src/views/space_lens_view.rs` + `src/views/space_lens_view/batch_bookmarks.rs`）
- **自定义目录书签条**：
  - 在预设快捷目录胶囊后紧跟用户收藏的书签胶囊（点击直接切换扫描，右侧带 `×` 轻量移除按钮）；
  - 当前扫描目录若不在预设 5 项且未收藏时，显示「收藏目录 / Pin Folder」胶囊按钮，点击一键持久化加入书签并弹 Toast。
- **多选批量安全清理**：
  - 模块内 `thread_local!` 管理选中路径集合（切换根目录或重扫时自动清空，避免跨目录误删）、内联二次确认态与执行中状态；
  - 主列表每行左侧增加复选框：受保护条目（`entry.protected`）显示禁用态/锁图标不可勾选；
  - 当列表存在可清理条目时，在工具区展示紧凑多选操作栏：
    - 「全选可删 / Select All」/「清空 / Clear」切换；
    - 选中 `> 0` 项时显示「批量移入废纸篓 (N · X MB) / Move N to Trash」，点击先展开**行内二次确认条**（确认删除 / 取消），防误触；
  - 确认后在后台线程执行 `delete_space_entries_batch`，完成后一次性刷新 `reclaimed_total_bytes`、`volume_space`、写入 `HistoryKind::Clean` 历史记录、同步失效 Top 文件缓存并仅触发一次目录重扫。

## 3. 技术与安全红线
- 零新增外部 crate；严禁修改 `crates/appcycle-core/src/lib.rs`、`crates/appcycle-core/src/settings.rs`；
- `src/views/space_lens_view.rs`（当前 711 行）仅做最小接线，所有多选状态、批量确认条与书签 UI 下沉至 `src/views/space_lens_view/batch_bookmarks.rs`，确保每个文件严格 `<= 800` 行；
- 生产代码零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`；
- 批量删除全程复用 `delete_space_entry` 的系统/隐私目录保护护栏；中英文双语完整对齐。

## 4. 验收标准
- Core 单测覆盖：`plan_space_batch_delete`（过滤受保护路径与统计字节）、`delete_space_entries_batch`（临时目录混合成功/失败项）、书签增删去重上限与原子读写；
- UI 逻辑单测覆盖：跨目录切换自动清空选区与全选/反选状态机；
- 通过 `./scripts/verify_guards.sh`、`cargo clippy` 与相关单元测试。
