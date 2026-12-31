# APFS 本地快照保留策略批量裁剪工作台

## 1. 背景与痛点
macOS 在系统更新、Time Machine 本地备份或 Xcode / Docker 大量写入后，根卷常累积数十份 APFS 本地快照并占据可观的可清除空间。当前 `Cleanup -> APFS 本地快照` 仅提供「单条手动删除」与黑盒式 `tmutil thinlocalsnapshots`（由系统自行决定删除数量与顺序，用户无法确认是否保留最新恢复点）。重度用户需要一种**确定性、可预览、带保底安全护栏**的批量保留策略裁剪能力。

## 2. 目标与范围
- **核心领域层 (`crates/appcycle-core/src/apfs_snapshots/retention.rs`)**：
  1. 在 `crates/appcycle-core/src/apfs_snapshots.rs` 中仅新增 `pub mod retention;` 暴露子模块（不修改 `lib.rs`，严守 `apfs_snapshots.rs <= 800` 行红线）。
  2. 定义保留策略枚举 `ApfsRetentionPolicy`：
     - `KeepLatest(usize)`（预设：最近 3 份 / 最近 7 份）；
     - `KeepWithinHours(u64)`（预设：最近 24 小时内）。
  3. 定义预览计划结构体 `ApfsRetentionPlan`：
     - `policy: ApfsRetentionPolicy`
     - `total_count: usize`
     - `keep_tokens: Vec<String>`
     - `delete_tokens: Vec<String>`
     - `oldest_delete_display: Option<String>`
     - `newest_delete_display: Option<String>`
  4. 纯函数 `plan_apfs_retention(snapshots: &[ApfsSnapshot], policy: ApfsRetentionPolicy, now_epoch_secs: u64) -> ApfsRetentionPlan`：
     - 仅纳入通过 `super::is_valid_snapshot_date(&s.date_token)` 的合法快照，并按 `date_token` 降序（最新在前）确定性排序去重；
     - **强制安全保底**：只要合法快照总数 `>= 1`，`keep_tokens` 至少保留最新 1 份（即使 `KeepLatest(0)` 或所有快照都早于 `KeepWithinHours` 阈值），绝不允许误删最新安全恢复点；
     - `KeepWithinHours(hours)` 使用 `super::snapshot_token_epoch_secs` 计算年龄，`now_epoch_secs.saturating_sub(ts) <= hours.saturating_mul(3600)` 的快照保留，且额外保证最新 1 份始终保留；
     - `oldest_delete_display` 与 `newest_delete_display` 记录待删集合中最旧与最新的可读时间（来自 `display_time` 或 `format_snapshot_date`）。
  5. 批量执行结构体 `ApfsBatchPruneResult { pub deleted: usize, pub failed: Vec<(String, String)> }` 与函数 `prune_apfs_snapshots_by_tokens(tokens: &[String]) -> ApfsBatchPruneResult`：
     - 串行遍历 `tokens`，先校验 `is_valid_snapshot_date`，再调用 `super::delete_local_apfs_snapshot`；单条失败记录到 `failed` 并继续处理其余快照，避免中途中断。
  6. 双语摘要函数 `format_retention_plan_summary(plan: &ApfsRetentionPlan, loc: Locale) -> String`：准确描述「保留 X 份、待清理 Y 份（含时间范围）」或「已符合保留策略，无需清理」。
- **桌面 UI 层 (`src/views/apfs_snapshots_view/retention_ui.rs` + `src/views/apfs_snapshots_view.rs`)**：
  1. 在 `src/views/apfs_snapshots_view.rs` 挂载 `#[path = "apfs_snapshots_view/retention_ui.rs"] mod retention_ui;`，在 Hero 卡与列表卡之间渲染紧凑的「智能保留裁剪 / Smart Retention Prune」卡片（仅当已有快照报告且 `snapshots.len() >= 1` 时展示，避免空态干扰）。
  2. 使用模块内 `OnceLock<Mutex<RetentionUiState>>` 维护当前选中策略（默认 `KeepLatest(3)`）与内联确认开关 `confirming: bool`，**不修改 `roadmap_state.rs` 或 `roadmap_confirm.rs`**。
  3. 卡片提供：
     - 3 枚策略胶囊：`保留最近 3 份 / Keep Latest 3`、`保留最近 7 份 / Keep Latest 7`、`仅保留 24 小时内 / Keep Last 24h`（`whitespace_nowrap` 防折行）；
     - 实时预览文本（调用 `plan_apfs_retention` + `format_retention_plan_summary`）；
     - 当 `delete_tokens.is_empty()` 时按钮置灰显示「已符合策略 / Compliant」；有待删项时点击「批量裁剪 (Y) / Prune Old (Y)」展开内联二次确认条（「确认删除 Y 份旧快照，保留最新 X 份？」+ `确认裁剪 / Confirm Prune` + `取消 / Cancel`）。
  4. 确认后复用 `self.roadmap.apfs_snapshots.busy` 互斥锁，在后台线程调用 `prune_apfs_snapshots_by_tokens`，完成后刷新快照列表与 `volume_space`，写入单条 `HistoryKind::Clean` 审计记录并通过 Toast 反馈成功数与失败详情（若有）。

## 3. 非目标与红线
- 零新增外部 crate；不触碰 `crates/appcycle-core/src/lib.rs`、`src/views/roadmap_state.rs`、`src/views/roadmap_confirm.rs`。
- 生产代码（`#[cfg(test)]` 之前）严禁 `.unwrap()` / `.expect()` / `panic!()`。
- `apfs_snapshots.rs`、`retention.rs`、`apfs_snapshots_view.rs`、`retention_ui.rs` 均严格 <= 800 行。
- 单元测试严禁调用真实 `/usr/bin/tmutil` 对宿主机产生快照副作用。

## 4. 验收标准
1. 单元测试完整覆盖 `KeepLatest(3)`、`KeepLatest(7)`、`KeepLatest(0)` 强制保底、`KeepWithinHours(24)` 全过期保底、非法/重复 token 过滤、时间跨度提取及中英文摘要格式化。
2. `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、定向 `apfs_snapshots` 单元测试与 `./scripts/verify_guards.sh` 全部通过。
3. 深浅色主题与中英文界面下，策略胶囊、预览文案与内联确认条无溢出、无截断、无假按钮。
