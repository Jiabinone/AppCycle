# Ticket 01: 空间透视类型占比条、智能筛选与当前目录 Top 大文件透视

- **Spec**: `docs/specs/space-lens-breakdown-and-top-files.md`
- **Owned Paths**:
  - `crates/appcycle-core/src/space_lens.rs`
  - `crates/appcycle-core/src/space_lens/breakdown.rs`
  - `src/views/space_lens_view.rs`
  - `src/views/space_lens_view/breakdown_ui.rs`
  - `docs/specs/space-lens-breakdown-and-top-files.md`
  - `docs/tickets/space-lens-breakdown-and-top-files/01-space-lens-breakdown-and-top-files.md`

## 实施清单
1. **Core 类型分布与深层 Top 文件扫描**：
   - 新建 `crates/appcycle-core/src/space_lens/breakdown.rs`：
     - 实现 `SpaceEntryFilter`、`filter_space_entries`、`SpaceCategory`、`SpaceCategoryBucket`、`SpaceBreakdown`、`analyze_space_breakdown`。
     - 实现 `SpaceTopFile` 与 `scan_dir_top_files(root_spec: &str, limit: usize) -> Result<Vec<SpaceTopFile>, String>`（有界遍历 `MAX_NODES = 80_000`、`MAX_DEPTH = 16`，严格跳过软链，复用 `allocated_file_bytes`、`shorten_home`、`is_space_protected_path`）。
     - 编写完整单元测试（至少 5 项，涵盖分类识别、筛选、占比总和、递归 Top N 排序与软链跳过）。
   - 在 `crates/appcycle-core/src/space_lens.rs` 声明 `pub mod breakdown;` 并做最小 `pub use` 重导出（保持 `space_lens.rs <= 625` 行）。
2. **GPUI 空间透视增强视图**：
   - 新建 `src/views/space_lens_view/breakdown_ui.rs`：
     - 使用 `OnceLock<Mutex<SpaceLensExtraUiState>>` 托管筛选模式与按 `root_path` 绑定的 Top 文件抽屉状态。
     - 实现 `render_space_breakdown_and_toolbar(snap, cx)` 与 `trigger_scan_space_top_files(root_path, cx)`，以及 `current_space_filter()` 供主列表过滤。
     - 支持深浅色与中英文双语，按钮均加 `whitespace_nowrap` 与 `flex_shrink_0`。
   - 在 `src/views/space_lens_view.rs` 声明 `mod breakdown_ui;`，将类型构成条、筛选栏与 Top 文件抽屉挂载到子项列表上方，并将子项列表切换为 `filter_space_entries(&snap.entries, current_space_filter())`（保持 `space_lens_view.rs <= 720` 行）。
3. **验证与护栏**：
   - 运行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core space_lens` 与 `./scripts/verify_guards.sh`。
   - 核验全部修改与新建文件 `<= 800` 行，生产代码零 `.unwrap()`/`.expect()`/`panic!()`。
