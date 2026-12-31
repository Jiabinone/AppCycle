# Ticket 01: 系统扩展中心 AppPlugin 一键启停与用户级孤儿批量清理

## 范围与文件归属 (`owned_paths`)
- `crates/appcycle-core/src/extensions_clean.rs`（仅挂载 `pub mod ops;` 并重导出）
- `crates/appcycle-core/src/extensions_clean/ops.rs`（新建核心逻辑与单元测试）
- `src/views/extensions_view.rs`（极简接线：挂载 `mod ops_ui;`、行尾启停按钮与顶部批量清理入口/确认条）
- `src/views/extensions_view/ops_ui.rs`（新建 UI 状态机与渲染逻辑）

## 实现步骤
1. 在 `crates/appcycle-core/src/extensions_clean/ops.rs` 实现：
   - `is_valid_pluginkit_identifier`、`is_toggleable_app_plugin`、`is_app_plugin_enabled`、`toggle_app_plugin`；
   - `UserOrphanCleanCandidate`、`BatchOrphanCleanSummary`、`collect_user_orphan_cleanup_candidates`、`batch_remove_user_orphan_extensions`；
   - 补齐覆盖安全边界与筛选去重的单元测试。
2. 在 `crates/appcycle-core/src/extensions_clean.rs` 挂载 `pub mod ops;` 并重导出。
3. 在 `src/views/extensions_view/ops_ui.rs` 实现行尾 `AppPlugin` 启停按钮、顶部批量清理按钮与内联确认条及异步执行回调。
4. 在 `src/views/extensions_view.rs` 接入上述 helper（保持总行数 ≤ 750）。

## 验证清单
- `cargo test --locked -p appcycle-core extensions_clean`
- `cargo clippy --locked --workspace --all-targets -- -D warnings`
- `./scripts/verify_guards.sh`
- Zero-Hijack 视觉验收：`--nav startup`（中英文、深浅色）核验系统扩展页排版与按钮对齐。
