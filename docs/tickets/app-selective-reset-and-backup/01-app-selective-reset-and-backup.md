# Ticket 01: 应用精准分类重置与重置前配置一键备份 (`app-selective-reset-and-backup-01`)

## 目标
将「重置应用」从一刀切同步全删升级为可视化分类勾选、支持一键预设与重置前配置备份、且在后台线程异步执行的完整闭环。

## Owned Paths（严禁越界修改）
- `crates/appcycle-core/src/residuals.rs`
- `crates/appcycle-core/src/residuals/reset.rs`
- `src/views/roadmap_state.rs`
- `src/views/reset_modal.rs`
- `src/views/reset_modal/selective.rs`
- `docs/specs/app-selective-reset-and-backup.md`
- `docs/tickets/app-selective-reset-and-backup/01-app-selective-reset-and-backup.md`

## 实施步骤
1. **Core 领域逻辑（`crates/appcycle-core/src/residuals/reset.rs` + `residuals.rs`）**
   - 在 `residuals.rs` 顶部声明 `pub mod reset;`。
   - 在 `residuals/reset.rs` 实现：
     - `ResetCategory`（`CachesAndLogs`、`Preferences`、`AppSupportAndData`、`ContainersAndState`）、`ResetCategorySummary`、`ResetBackupResult`；
     - `classify_residual_category`、`summarize_reset_categories`、`select_reset_targets`；
     - `backup_residuals_before_reset`（纯 Rust 递归复制、跳过 symlink、防同秒重名、`manifest.json` 写入、`0o700`/`0o600` 权限、体积上限保护）。
   - 编写充分的 `#[cfg(test)]` 单元测试覆盖上述全部逻辑与边界条件。
2. **状态与 UI 接线（`src/views/roadmap_state.rs`、`src/views/reset_modal.rs`、`src/views/reset_modal/selective.rs`）**
   - 在 `roadmap_state.rs` 添加 `ResetModalUiState` 并挂入 `RoadmapUiState`。
   - 在 `reset_modal/selective.rs` 实现双语文案辅助、预设选择逻辑、分类卡片渲染与确认禁用判定，并附带纯函数单元测试。
   - 在 `reset_modal.rs` 改造 `render_reset_modal` 展示分类勾选、预设胶囊与备份开关，将 `confirm_reset_app` 改为在 `cx.background_executor()` 后台线程执行退出、可选备份与安全移除，更新 `apps[idx].residuals`、历史记录与 Toast。
   - 保持 `reset_modal.rs` 及所有新增文件严格 ≤ 800 行，禁止在生产代码使用 `.unwrap()`/`.expect()`/`panic!()`。

## 验收标准
- [ ] `crates/appcycle-core/src/residuals/reset.rs` 单测全部通过，覆盖分类、共享过滤、安全备份、symlink 跳过与 `manifest.json` 校验。
- [ ] 重置弹窗支持 4 类勾选、3 键预设、重置前备份开关，无勾选项时确认按钮禁用，确认后后台异步执行不阻塞 UI。
- [ ] 中英文 UI 文案自然准确，无截断/溢出风险，无任何内部开发备注。
- [ ] `./scripts/check.sh`（或在隔离工作树中 `fmt` + `clippy` + 定向/全量测试）通过，文件行数均 ≤ 800 行。
