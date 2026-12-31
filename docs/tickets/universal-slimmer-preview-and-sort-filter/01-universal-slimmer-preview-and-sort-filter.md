# Ticket 01: Universal 二进制瘦身工作台升级（分片明细抽屉 + 排序快筛 + 一键退出）

- **ID**: `universal-slimmer-preview-and-sort-filter-01`
- **规格书**: `docs/specs/universal-slimmer-preview-and-sort-filter.md`
- **Owned Paths**:
  - `crates/appcycle-core/src/slimmer.rs`
  - `crates/appcycle-core/src/slimmer/inspect.rs`
  - `src/views/universal_slim_view.rs`
  - `src/views/universal_slim_view/list.rs`
  - `src/views/universal_slim_view/inspect_drawer.rs`
  - `docs/specs/universal-slimmer-preview-and-sort-filter.md`
  - `docs/tickets/universal-slimmer-preview-and-sort-filter/01-universal-slimmer-preview-and-sort-filter.md`

## 实施清单
1. 新建 `crates/appcycle-core/src/slimmer/inspect.rs` 并在 `crates/appcycle-core/src/slimmer.rs` 增加 `pub mod inspect;`：
   - 定义 `FatBinaryEntry`、`UniversalBinaryBreakdown`、`SlimFilterMode`、`SlimSortMode`、`SlimFilterCounts`；
   - 实现 `inspect_app_universal_binaries`（安全跳过软链、复用 `inspect_universal_macho_slice_bytes`、Top 40 按可释放降序）；
   - 实现 `filter_and_sort_slim_candidates`、`count_slim_filter_buckets` 与 `format_app_fat_breakdown_markdown`；
   - 补齐 6+ 个单元测试（含临时目录合成 Fat Mach-O 二进制与软链跳过验证）。
2. 新建 `src/views/universal_slim_view/inspect_drawer.rs`：
   - 实现模块内状态管理（筛选、排序、展开路径、异步解析缓存与退出中状态）；
   - 实现 `render_slim_filter_sort_bar`（4 枚状态快筛胶囊 + 4 枚排序胶囊）；
   - 实现 `render_slim_inspect_drawer`（逐文件 Mach-O 占比微条、复制 Markdown 明细、Finder 定位、展开全部切换）；
   - 实现 `trigger_inspect_slim_app` 与 `trigger_quit_running_slim_app`（后台调用 `quit_app`，成功后自动 `trigger_universal_slim_scan`）。
3. 接线 `src/views/universal_slim_view.rs` 与 `src/views/universal_slim_view/list.rs`：
   - 注册 `mod inspect_drawer;`；
   - 将列表渲染接入 `filter_and_sort_slim_candidates` 与顶部筛选/排序条；
   - 在候选行尾挂载「优雅退出 / Quit」（仅运行中且无其他受阻项显示）与「明细 / Inspect」按钮，并在展开时渲染行内抽屉。
4. 门禁验证：
   - `./scripts/verify_guards.sh`；
   - `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`；
   - `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`；
   - `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core slimmer` 与 `cargo test --locked --bin appcycle universal_slim_view`。
