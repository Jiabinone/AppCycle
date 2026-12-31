# Ticket 01: `storage_trend_view.rs` 模块化拆分与行数红线加固

- **ID**: `storage-trend-view-modularize-and-cleanup-01`
- **Spec**: `docs/specs/storage-trend-view-modularize-and-cleanup.md`
- **类型**: 防滚雪球架构整理（`is_cleanup: true`）
- **改动范围（Owned Paths）**:
  - `src/views/storage_trend_view.rs`
  - `src/views/storage_trend_view/breakdown.rs`

## 任务清单
1. **新建 `src/views/storage_trend_view/breakdown.rs`**：
   - 将 `render_trend_breakdown`、`render_delta_row`、`render_changes_card` 以及 `MAX_GROWING_ROWS`、`MAX_SHRINKING_ROWS`、`HIGH_GROWTH_BYTES` 从 `storage_trend_view.rs` 迁移至 `breakdown.rs`。
   - 保持所有元素 ID、样式参数、i18n 文案和点击定位跳转行为 100% 等价。
2. **精简 `src/views/storage_trend_view.rs`**：
   - 声明 `mod breakdown;`，按需将共享的局部布局 helper 可见性设为 `super` 可见（无需复制粘贴）。
   - 不改动 `src/views/mod.rs` 或其他视图文件。
3. **门禁验证**：
   - 运行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --bin appcycle` 与 `./scripts/verify_guards.sh` 验证全绿。

## 验收标准
- [ ] `src/views/storage_trend_view.rs` 降至 ≤ 650 行，`src/views/storage_trend_view/breakdown.rs` ≤ 300 行。
- [ ] 未改动 `src/views/mod.rs` 及任何其他无关文件，无重复 helper 定义。
- [ ] 生产代码零 `.unwrap()` / `.expect()` / `panic!()`，rustfmt/clippy/test/`verify_guards.sh` 全项通过。
