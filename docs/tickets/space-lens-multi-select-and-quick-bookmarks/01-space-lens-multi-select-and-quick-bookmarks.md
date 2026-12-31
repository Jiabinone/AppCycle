# Ticket: space-lens-multi-select-and-quick-bookmarks-01

## 目标
实现 `docs/specs/space-lens-multi-select-and-quick-bookmarks.md`：在 `Cleanup → 空间透视` 中新增自定义目录快捷书签与多选批量安全清理闭环。

## 允许修改的文件（owned_paths）
- `crates/appcycle-core/src/space_lens.rs`（仅新增 `pub mod batch_ops;`）
- `crates/appcycle-core/src/space_lens/batch_ops.rs`（新建）
- `src/views/space_lens_view.rs`
- `src/views/space_lens_view/batch_bookmarks.rs`（新建）

## 实施步骤
1. **Core 层实现 (`crates/appcycle-core/src/space_lens/batch_ops.rs`)**
   - 在 `crates/appcycle-core/src/space_lens.rs` 顶部暴露 `pub mod batch_ops;`。
   - 实现 `SpaceBatchPlan`、`plan_space_batch_delete`、`SpaceBatchDeleteReport`、`delete_space_entries_batch`（严格复用 `is_space_protected_path` 与 `delete_space_entry`）。
   - 实现 `SpaceBookmark` 及 `~/.appcycle/space_bookmarks.json` 原子读写（`write_file_atomic_nofollow`）、去重、上限 8 条与路径规范化辅助。
   - 编写全面单元测试覆盖批量删除计划、临时目录真实删除与书签持久化。
2. **UI 子模块 (`src/views/space_lens_view/batch_bookmarks.rs`)**
   - 使用 `thread_local!` 管理选中路径集（绑定 `root_path`，切目录自动清空）、批量确认态、执行中标记与内存缓存的书签列表。
   - 实现 `render_space_bookmarks_pills`（已收藏书签胶囊 + `×` 移除 + 当前目录「收藏目录 / Pin Folder」按钮）。
   - 实现 `render_space_batch_bar`（全选可删 / 清空 / 批量移入废纸篓 + 行内确认条）与 `trigger_space_batch_delete` 异步动作（完成后同步刷新释放统计、卷宗空间、写入 `HistoryKind::Clean` 并触发单次重扫）。
   - 提供行前复选框渲染辅助 `render_space_row_checkbox`（受保护条目禁用态）与纯逻辑单元测试。
3. **视图最小接线 (`src/views/space_lens_view.rs`)**
   - 挂载 `mod batch_bookmarks;`。
   - 在 `trigger_space_scan` 切换根目录时同步调用 `batch_bookmarks::sync_batch_root(&root_path)` 清空旧目录选区。
   - 在快捷目录栏接入 `render_space_bookmarks_pills`，在列表上方接入 `render_space_batch_bar`，在列表行左侧接入 `render_space_row_checkbox`，保持 `space_lens_view.rs` 严格 `<= 800` 行。

## 验收与自检命令
- `./scripts/verify_guards.sh`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core space_lens::batch_ops`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle space_lens_view`
