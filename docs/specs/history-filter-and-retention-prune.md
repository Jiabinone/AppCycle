# Spec: 操作历史中心升级：时间/释放组合筛选与安全保留清理

## 1. 背景与痛点
当前「操作记录 → 操作记录」页面仅提供 4 枚固定操作类型筛选（全部/升级/卸载/清理/其他）以及一个单击即永久清空全部历史的「清空记录」按钮，存在明显体验与安全短板：
1. **缺少高价值维度筛选**：用户无法快速只看「有释放空间记录（如清理/卸载/瘦身）」或按时间范围（「今天 / 本月 / 全部」）聚焦排查近期变更，导出 Markdown/JSON 也无法按组合条件精准切片。
2. **清空操作缺乏防误触与分层保留**：单击「清空记录」立即清空 `history.json`，极易误删全部审计记录；而用户往往只想保留最近 30 条或 50 条记录以瘦身日志，而非一刀切全清。
3. **浅色模式层次可进一步打磨**：在既有 UI 巡检中，历史页在浅色主题下控件与列表层次偏平，需确保新增筛选工具栏与按钮在深浅色下均具备清晰边框对比度。

## 2. 目标与范围
### 核心领域层 (`crates/appcycle-core/src/history/query.rs`)
在 `crates/appcycle-core/src/history.rs` 中仅增加 2 行模块声明（`#[path = "history/query.rs"] pub mod query;`），全部组合筛选与保留裁剪逻辑收口于独立子模块：
1. **组合筛选模型**：
   - `HistoryTimeScope`: `All`, `Today`, `YesterdayOrToday`（近 2 天 / `Recent`）, `Older`（更早，基于 `HistoryEntry::timestamp` 兼容中英文相对标签如 `今天`/`Today`、`昨天`/`Yesterday` 与 `MM-DD` / `YYYY-MM-DD` 前缀，纯字符串确定性解析，无外部依赖）。
   - `HistoryFilterOptions { kind: Option<HistoryKind>, reclaimed_only: bool, time_scope: HistoryTimeScope }`。
   - `matches_history_options(entry: &HistoryEntry, opts: &HistoryFilterOptions) -> bool`：
     - `kind`: `Some(HistoryKind::Config)` 保持与既有行为一致，同时匹配 `Config | Install`；
     - `reclaimed_only`: 仅保留 `entry.delta_label` 能通过 `crate::history::parse_reclaimed_bytes_from_delta` 解析出 `> 0` 字节的条目；
     - `time_scope`: 精准匹配 `Today`（含 `今天`/`Today`）、`YesterdayOrToday`（含 `今天`/`Today`/`昨天`/`Yesterday`）、`Older`（非今昨条目）。
   - `filter_history_entries<'a>(entries: &'a [HistoryEntry], opts: &HistoryFilterOptions) -> Vec<&'a HistoryEntry>`。
2. **分层保留裁剪引擎**：
   - `HistoryRetentionPlan { keep_latest: usize, kept_count: usize, pruned_count: usize, kept_entries: Vec<HistoryEntry> }`。
   - `plan_history_retention(entries: &[HistoryEntry], keep_latest: usize) -> HistoryRetentionPlan`（保留列表前 `keep_latest` 条最新记录，计算将裁剪条数）。
   - `prune_history_keep_latest_at(path: &Path, entries: &[HistoryEntry], keep_latest: usize) -> Result<HistoryRetentionPlan, String>`（调用 `crate::history::save_history_to_path` 原子落盘 `0o600`）与 `prune_history_keep_latest(entries: &[HistoryEntry], keep_latest: usize) -> Result<HistoryRetentionPlan, String>`。

### 桌面端 UI (`src/views/history_page/query_bar.rs` + `src/views/history_page.rs`)
1. **独立视图子模块 `src/views/history_page/query_bar.rs`**：
   - 使用模块局部原子状态保存 `reclaimed_only: AtomicBool`、`time_scope: AtomicU8`，以及两段确认武装态（`LazyLock<Mutex<Option<(HistoryPruneAction, Instant)>>>`，5 秒自动过期），零改动 `AppCycleView`。
   - 提供 `current_history_filter_options(kind: Option<HistoryKind>) -> HistoryFilterOptions`。
   - **增强筛选工具栏 (`render_history_secondary_bar`)**：
     - 左侧：时间维度胶囊（`全部时间 / All Time`、`今天 / Today`、`近两天 / Recent`、`更早 / Earlier`）+ 「仅看释放空间 (N) / Reclaimed Only (N)」开关胶囊（高亮 `success_soft`/`success`）；当存在激活筛选时显示「重置筛选 / Reset」快捷按钮。
     - 右侧：安全保留裁剪快捷操作（当 `entries.len() > 30` 时显示「仅留近 30 条 / Keep 30」，当 `entries.len() > 50` 时显示「仅留近 50 条 / Keep 50」），采用两段确认（首次点击武装提示将清理旧条数，5 秒内二次点击执行 `prune_history_keep_latest` 更新内存与磁盘并弹双语 Toast）。
   - **防误触「清空记录」两段确认**：将原页头单击即清空的「清空记录」按钮升级为 5 秒两段确认（「清空记录」→「确认清空？/ Confirm Clear?」高亮 `danger`），彻底消除误触清空审计记录的风险。
2. **`src/views/history_page.rs` 最小接线**：
   - 声明 `#[path = "history_page/query_bar.rs"] mod query_bar;`；
   - 列表渲染、顶部「复制 Markdown」与「导出 JSON」统一改用 `current_history_filter_options(self.history_filter)` + `filter_history_entries`；
   - 当有组合筛选生效且结果为空时，给出清晰的筛选空态提示与一键重置筛选入口；保持 `history_page.rs` 严格 ≤ 700 行。

## 3. 非目标与安全红线
- 不修改 `history.json` 持久化结构（保持 100% 向后兼容）。
- 不新增外部 crate；生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`；所有文件严格 ≤ 800 行。

## 4. 验收标准
- `crates/appcycle-core/src/history/query.rs` 单元测试覆盖：类型 + 释放空间 + 时间范围多条件组合筛选、中英文相对时间戳识别（`今天` / `Today` / `昨天` / `Yesterday` / 绝对日期）、保留裁剪计划计算（含 `entries.len() <= keep_latest` 边界）、临时目录原子写入裁剪验证。
- 深浅色模式与中英文双语 UI 排版整齐、按钮 `whitespace_nowrap()` 无折行截断。
- `./scripts/verify_guards.sh` 与 `cargo clippy` / `cargo test` 全绿。
