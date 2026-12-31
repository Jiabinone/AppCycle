# 回滚保险箱中心（History -> 回滚快照）：全机更新快照总览、一键回滚与过期快照批量清理

## 1. 背景与痛点
- AppCycle 在通过 Sparkle / Homebrew Cask 升级应用前会自动创建 APFS CoW 无损回滚快照（最多每应用保留 3 份），但在桌面端 UI 中仅能在单个应用详情页底部查看该应用的快照。
- 重度用户升级数十款应用或卸载旧应用后，面临三大痛点：
  1. 无法全局总览全机所有回滚快照数量与实际磁盘占用（动辄数 GB）；
  2. 已卸载应用遗留的「孤儿回滚快照」难以发现与清理；
  3. 缺少统一的批量回收入口，用户只能逐个应用翻找删除。

## 2. 目标与架构设计
### 2.1 核心领域层 (`crates/appcycle-core/src/rollback/vault.rs`)
- 在 `crates/appcycle-core/src/rollback.rs`（当前 762 行）仅新增 `#[path = "rollback/vault.rs"] mod vault;` 与 `pub use vault::{...};`（总行数严格 ≤ 770 行，绝不修改 `crates/appcycle-core/src/lib.rs`）。
- 定义纯领域数据结构（均派生 `Clone, Debug, PartialEq, Eq, Serialize`）：
  - `RollbackVaultSummary`：
    - `total_snapshots: usize`
    - `app_count: usize`（按 `bundle_id` 小写去重计数）
    - `total_bytes: u64`
    - `orphan_count: usize`（`bundle_id` 不在 `installed_bundle_ids` 中的快照数）
    - `prunable_count: usize`（每款在机应用保留最新 1 份之外的旧快照 + 全部孤儿快照总数）
    - `prunable_bytes: u64`
  - `RollbackPruneReport`：
    - `deleted_count: usize`
    - `reclaimed_bytes: u64`
    - `errors: Vec<String>`
- 提供纯函数与受控清理执行器：
  - `is_orphan_rollback(snap: &RollbackSnapshot, installed_bundle_ids: &HashSet<String>) -> bool`（大小写不敏感匹配 `bundle_id`）；
  - `select_prunable_rollbacks(snapshots: &[RollbackSnapshot], installed_bundle_ids: &HashSet<String>, keep_latest_per_app: usize) -> Vec<RollbackSnapshot>`：
    - 对每个 `bundle_id` 按 `created_ts` 降序排列；若属于已卸载应用（孤儿），全部入选；若仍在机，跳过最新 `keep_latest_per_app` 份，其余旧快照入选；
  - `summarize_rollback_vault(snapshots: &[RollbackSnapshot], installed_bundle_ids: &HashSet<String>) -> RollbackVaultSummary`（默认按 `keep_latest_per_app = 1` 统计可清理冗余空间）；
  - `prune_rollback_snapshots(targets: &[RollbackSnapshot]) -> RollbackPruneReport`：逐条调用 `super::delete_rollback_snapshot`，汇总成功数、释放字节与错误列表。

### 2.2 状态与确认弹窗接线
- `src/views/roadmap_state.rs`：
  - `HistorySubTab` 增加 `Rollbacks` 变体；
  - 新增 `RollbackVaultUiState`（`loading: bool`、`busy: bool`、`loaded_once: bool`、`snapshots: Vec<RollbackSnapshot>`），挂载为 `RoadmapUiState::rollback_vault`；
  - `PendingRoadmapConfirm` 增加：
    - `PruneRollbacks { count: usize, total_bytes: u64 }`
    - `RestoreRollbackVault(RollbackSnapshot)`
- `src/views/roadmap_confirm.rs`：
  - 接入 `PruneRollbacks` 与 `RestoreRollbackVault` 两个高危二次确认弹窗分支（中英双语标题、说明、确认按钮文案与执行回调）。

### 2.3 桌面端视图 (`src/views/rollback_vault_view.rs` & `src/views/history_page.rs`)
- `src/views/mod.rs` 注册 `pub mod rollback_vault_view;`。
- `src/views/history_page.rs`：
  - 在 `render_history_sub_tabs` 新增第 3 个子标签页 **「回滚快照 / Rollbacks」**，首次切入自动触发 `trigger_load_rollback_vault(cx)`；
  - 在 `render_history_page` 针对 `HistorySubTab::Rollbacks` 渲染 `section_header` + 子标签栏 + `self.render_rollback_vault_view(cx)`。
- 新建 `src/views/rollback_vault_view.rs`（严格 ≤ 520 行，全部中英双语使用 `pick_for(loc, ...)`，不修改 `src/i18n/`）：
  - 顶部 3 张统计卡：快照总数（附涉及应用数）、占用总空间、可清理冗余空间（附孤儿/旧版数量）；
  - 操作栏：「刷新 / Refresh」、「清理冗余快照 / Prune Older」（当 `prunable_count > 0` 时高亮可用，点击弹出 `PruneRollbacks` 确认框，执行后刷新列表、`reclaimed_total_bytes`、`volume_space` 并写入 `HistoryKind::Clean` 历史）；
  - 快照列表（按时间倒序）：展示应用名、版本号徽章、创建时间、大小、CDHash 签名校验状态；若对应 `bundle_id` 不在当前 `self.apps` 中，显示红色「原应用已卸载 / App Uninstalled」徽章；行尾提供「恢复此版本 / Restore」（触发 `RestoreRollbackVault` 确认框，在后台执行 `restore_rollback_snapshot` 并更新历史与扫描）和「删除 / Delete」按钮（`whitespace_nowrap`，单行紧凑不溢出）；
  - 空状态引导卡片：说明在升级应用时 AppCycle 会自动创建 APFS CoW 秒级快照。

## 3. 安全与质量红线
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- 零新增外部 crate，所有修改与新建 Rust 文件严格 ≤ 800 行。
- 删除与回滚严格复用 `rollback.rs` 既有的 `canonical_snapshot_paths_in_root` 与签名/CDHash 校验链路，绝不绕过路径安全门禁。
- 单元测试覆盖：`summarize_rollback_vault` 与 `select_prunable_rollbacks`（空列表、单应用多版本保留最新 1 份/2 份、已卸载孤儿快照全选、大小写不敏感 `bundle_id` 匹配与乱序时间戳排序）。
