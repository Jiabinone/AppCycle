# Ticket: apfs-snapshots-retention-prune-01

## 目标
实现 APFS 本地快照确定性保留策略规划与批量裁剪引擎，并在 `Cleanup -> APFS 本地快照` 视图接入策略选择、实时裁剪预览、内联二次确认与历史审计记录闭环。

## 允许修改/新建文件（`owned_paths`）
- `crates/appcycle-core/src/apfs_snapshots.rs`（仅新增 `pub mod retention;` 最小导出，严格 <= 800 行）
- `crates/appcycle-core/src/apfs_snapshots/retention.rs`（新建：策略规划、安全保底、串行批量裁剪、双语摘要与单元测试）
- `src/views/apfs_snapshots_view.rs`（仅挂载 `retention_ui` 子模块并在 `render_apfs_snapshots_view` 中嵌入策略卡，严格 <= 800 行）
- `src/views/apfs_snapshots_view/retention_ui.rs`（新建：模块级状态、策略胶囊、预览与内联确认 UI、后台批量执行接线）
- `docs/specs/apfs-snapshots-retention-prune.md`
- `docs/tickets/apfs-snapshots-retention-prune/01-apfs-snapshots-retention-prune.md`

## 实施步骤
1. 在 `crates/appcycle-core/src/apfs_snapshots/retention.rs` 实现 `ApfsRetentionPolicy`、`ApfsRetentionPlan`、`ApfsBatchPruneResult`、`plan_apfs_retention`、`prune_apfs_snapshots_by_tokens`、`format_retention_plan_summary`，并在 `apfs_snapshots.rs` 声明 `pub mod retention;`。
2. 为 `retention.rs` 编写全面单元测试（覆盖保底保留最新 1 份、时间窗计算、降序确定性、非法 token 过滤、空列表、中英文摘要），不触发真实 `tmutil`。
3. 在 `src/views/apfs_snapshots_view/retention_ui.rs` 实现紧凑策略条（`KeepLatest(3)` / `KeepLatest(7)` / `KeepWithinHours(24)`）、实时预览、内联确认条及后台执行 `execute_apfs_retention_prune`（刷新报告与可用空间、记录 `HistoryKind::Clean`、Toast 反馈），并接入 `apfs_snapshots_view.rs`。
4. 运行格式、clippy、定向单测与 `./scripts/verify_guards.sh` 确保全绿。

## 验收检查清单
- [ ] 所有改动严格限定在 `owned_paths` 内，不触碰 `lib.rs` / `roadmap_state.rs` / `roadmap_confirm.rs`
- [ ] 无 `.unwrap()` / `.expect()` / `panic!()` 位于生产代码，无文件超过 800 行
- [ ] 中英文文案完整对齐，窄窗按钮加 `whitespace_nowrap()` 防折行
- [ ] `verify_guards.sh`、`fmt`、`clippy` 与 `apfs_snapshots` 单元测试全绿
