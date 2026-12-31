# 全机健康体检历史趋势与前后对比工作台

## 1. 背景与目标
当前「设置 → 健康体检」（`src/views/doctor_view.rs`）每次运行只展示单次静态评分，关闭或重新体检后即丢失上次状态，用户执行「一键修复」再重新体检时，无法直观看到分数提升了多少、哪些诊断项已被解决、又新增了哪些隐患。

本规格为健康体检补齐**轻量级历史持久化、分数趋势迷你条与前后差分对比**，让健康体检成为可持续追踪的 macOS 运维仪表盘。

## 2. 核心领域层设计（`crates/appcycle-core/src/doctor/history.rs`）
在 `crates/appcycle-core/src/doctor.rs` 中仅增加 `pub mod history;` 暴露子模块，所有持久化与差分逻辑独立落在 `crates/appcycle-core/src/doctor/history.rs`（严格 ≤ 420 行）：

1. **数据结构**：
   - `DoctorHistoryEntry`（`Serialize, Deserialize, Clone, Debug, PartialEq, Eq`）：
     - `timestamp_unix: i64`
     - `timestamp_label: String`
     - `score: u8`
     - `grade: DoctorGrade`
     - `critical_count: usize`
     - `warning_count: usize`
     - `info_count: usize`
     - `disk_available_bytes: u64`
     - `finding_ids: Vec<String>`
     - `finding_titles: BTreeMap<String, String>`
   - `DoctorFindingSummary`（`id: String`, `title: String`）
   - `DoctorHistoryDiff`（`Clone, Debug, PartialEq, Eq`）：
     - `previous_score: u8`
     - `current_score: u8`
     - `score_delta: i16`
     - `disk_delta_bytes: i64`
     - `resolved: Vec<DoctorFindingSummary>`（上次存在、本次已消失的诊断项）
     - `added: Vec<DoctorFindingSummary>`（本次新出现的诊断项）
     - `persisting_count: usize`
2. **持久化接口**（遵循 0o600 + `write_file_atomic_nofollow` + 非软链路径安全规范）：
   - 默认路径：`~/Library/Application Support/AppCycle/doctor-history.json`；
   - `MAX_DOCTOR_HISTORY_ENTRIES = 30`（超出时裁剪最旧记录）；
   - `DoctorHistoryEntry::from_report(report: &DoctorReport) -> Self`；
   - `load_doctor_history() -> Vec<DoctorHistoryEntry>` 与可测试的 `load_doctor_history_at(path: &Path) -> Vec<DoctorHistoryEntry>`（损坏或缺失时安全返回空数组，不 panic）；
   - `record_doctor_history(report: &DoctorReport) -> Result<Vec<DoctorHistoryEntry>, String>` 与 `record_doctor_history_at(path: &Path, report: &DoctorReport) -> Result<Vec<DoctorHistoryEntry>, String>`；
   - `clear_doctor_history() -> Result<(), String>` 与 `clear_doctor_history_at(path: &Path) -> Result<(), String>`。
3. **纯函数差分引擎**：
   - `diff_doctor_with_previous(previous: &DoctorHistoryEntry, current: &DoctorReport) -> DoctorHistoryDiff`；
   - `latest_diff_from_history(entries: &[DoctorHistoryEntry]) -> Option<DoctorHistoryDiff>`（取倒数第二条与最后一条对比，便于历史回看与刚体检完即刻展示）。

## 3. 桌面端 UI 设计（`src/views/doctor_view.rs` + `src/views/doctor_view/history_strip.rs`）
- `src/views/doctor_view.rs` 当前 773 行，接近 800 行红线：严禁在其中堆砌新 UI 代码，仅增加：
  1. `#[path = "doctor_view/history_strip.rs"] mod history_strip;`
  2. 体检完成回调中调用 `history_strip::record_and_cache_doctor_run(&report)`；
  3. `render_doctor_view` 中在 `render_doctor_metrics_strip` 下方插入 `self.render_doctor_history_strip(loc, p, cx)`（总增量 ≤ 12 行，确保 `doctor_view.rs` ≤ 788 行）。
- 在 `src/views/doctor_view/history_strip.rs`（≤ 420 行）中使用模块内 `OnceLock<Mutex<Option<Vec<DoctorHistoryEntry>>>>` 懒加载并缓存历史记录（避免改动 `roadmap_state.rs`），渲染「健康趋势与变化对比卡」：
  - **空历史态**：未有历史记录时不占冗余高度（返回轻量占位或隐藏，避免破坏初始页面视觉紧凑度）。
  - **趋势迷你柱状条**：展示最近最多 14 次体检评分柱状图（按 `DoctorGrade` 着色：优秀绿、良好蓝、一般黄、需关注红），标注最近一次时间与最高/最低分摘要。
  - **前后变化对比条**（存在 ≥ 2 条记录时显示）：
    - 分数变化徽章：`+N ↑`（绿色）/ `-N ↓`（红色）/ `持平`（中性色）；
    - 可用空间变化徽章（如 `+4.2 GB` / `-1.8 GB`，绝对值 ≥ 10 MB 时展示）；
    - 已解决 / 新增诊断项摘要行（如 `已解决 2 项：APFS 快照过多、孤儿进程`、`新增 1 项：...`，最多列前 2 项 + `+N` 折叠，防长文本溢出）。
  - **操作按钮**：右上角提供紧凑「清空记录 / Clear」按钮（`whitespace_nowrap`），清空持久化文件并刷新视图与 Toast 提示。
- 严格支持深浅色主题（仅使用 `Palette` 语义色）与简体中文 / 英文双语切换。

## 4. 质量与验证要求
- Core 单测覆盖：`from_report` 转换、`record_doctor_history_at` 原子落盘与 30 条上限截断、损坏 JSON 容错加载、`clear_doctor_history_at` 清空、`diff_doctor_with_previous` 正负分差/已解决/新增/持续项精确计算。
- UI 逻辑单测覆盖：分差徽章文案格式化、已解决/新增折叠摘要格式化。
- 通过 `./scripts/verify_guards.sh`、`cargo fmt --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings` 及定向单测；合入主仓后执行 `--nav settings` 中英文深浅色 Zero-Hijack 视觉快检。
