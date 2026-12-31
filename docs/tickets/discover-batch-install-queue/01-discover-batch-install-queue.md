# Ticket 01: discover-batch-install-queue

## 目标
实现应用发现页（Discover）的「装机勾选清单」核心领域逻辑与 UI 交互闭环：支持跨搜索词勾选未安装的 Cask/Formula、底部浮出装机清单栏、一键串行批量安装（含进度条与随时取消）及一键复制标准 `Brewfile`。

## 严格范围（Owned Paths）
仅允许新建或修改以下文件（严禁修改 `src/views/mod.rs`、`src/app_view.rs` 及其他未列出的文件）：
- `docs/specs/discover-batch-install-queue.md`
- `docs/tickets/discover-batch-install-queue/01-discover-batch-install-queue.md`
- `crates/appcycle-core/src/discover.rs`（仅添加 `pub mod queue;` 导出，保持 ≤ 800 行）
- `crates/appcycle-core/src/discover/queue.rs`（新建）
- `src/views/roadmap_state.rs`（添加 `DiscoverQueueState` 与字段）
- `src/views/discover_page.rs`（添加 `mod batch_queue;`、卡片左侧勾选框与底栏挂载，保持 ≤ 800 行）
- `src/views/discover_page/batch_queue.rs`（新建）

## 实施步骤
1. **Core 领域层（`crates/appcycle-core/src/discover/queue.rs`）**：
   - 在 `crates/appcycle-core/src/discover.rs` 顶部加入 `pub mod queue;`。
   - 在 `queue.rs` 实现 `DiscoverQueueEntry`、`DiscoverQueueSummary`、`is_valid_formula_token`、`is_batch_installable`、`queue_key_for_item`、`queue_entry_from_item`、`summarize_discover_queue`、`build_discover_brewfile` 与 `entry_to_discover_item`（便于后台调用 `install_discover_item`）。
   - 编写完整单元测试（至少覆盖合法/非法 token、已安装过滤、GitHub 过滤、Brewfile 去重排序、空队列行为）。
2. **UI 状态层（`src/views/roadmap_state.rs`）**：
   - 新增 `DiscoverQueueState` 结构体并在 `RoadmapState` 中新增 `pub(crate) discover_queue: DiscoverQueueState`。
3. **UI 视图与动作层（`src/views/discover_page/batch_queue.rs` + `src/views/discover_page.rs`）**：
   - 在 `src/views/discover_page.rs` 顶部声明 `mod batch_queue;`。
   - 对 `is_batch_installable(item)` 的未安装卡片左侧渲染轻量 `checkbox`，点击调用 `toggle_discover_queue_item`。
   - 在 `batch_queue.rs` 实现：
     - `toggle_discover_queue_item`、`clear_discover_queue`、`copy_discover_queue_brewfile`
     - `start_batch_discover_install`（使用 `Arc<AtomicBool>` 取消标志，逐项在 `background_executor` 调用 `install_discover_item`，每项结束后通过 `this.update` 刷新进度、`discover_results` 的 `installed` 态、移除已装项并记录 `HistoryKind::Install`）
     - `cancel_batch_discover_install`
     - `render_discover_queue_bar`（深浅色主题适配、中英文双语 `pick_for`、按钮均加 `whitespace_nowrap()`）
   - 在 `render_discover_page` 滚动列表后挂载 `.when_some(self.render_discover_queue_bar(cx), |d, bar| d.child(bar))`。

## 验收标准
- [ ] `crates/appcycle-core/src/discover/queue.rs` 单测全部通过，覆盖边界与安全校验；
- [ ] 所有改动文件 ≤ 800 行，生产代码零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`；
- [ ] `bash scripts/verify_guards.sh`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace` 通过；
- [ ] `--nav discover` 在中英文与深浅色模式下排版无截断、无重叠。
