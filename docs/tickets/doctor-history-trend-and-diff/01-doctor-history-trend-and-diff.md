# Ticket 01: 全机健康体检历史趋势与前后对比工作台

- **ID**: `doctor-history-trend-and-diff-01`
- **规格书**: `docs/specs/doctor-history-trend-and-diff.md`
- **Owned Paths**:
  - `crates/appcycle-core/src/doctor.rs`
  - `crates/appcycle-core/src/doctor/history.rs`
  - `src/views/doctor_view.rs`
  - `src/views/doctor_view/history_strip.rs`
  - `docs/specs/doctor-history-trend-and-diff.md`
  - `docs/tickets/doctor-history-trend-and-diff/01-doctor-history-trend-and-diff.md`

## 实施清单
1. 新建 `crates/appcycle-core/src/doctor/history.rs` 并在 `crates/appcycle-core/src/doctor.rs` 添加 `pub mod history;`：
   - 定义 `DoctorHistoryEntry`、`DoctorFindingSummary`、`DoctorHistoryDiff`；
   - 实现 `load_doctor_history[_at]`、`record_doctor_history[_at]`（0o600 原子写入 + 30 条上限裁剪）、`clear_doctor_history[_at]`；
   - 实现 `diff_doctor_with_previous` 与 `latest_diff_from_history`；
   - 编写 6+ 个单元测试覆盖落盘、截断、损坏容错、清空与差分计算。
2. 新建 `src/views/doctor_view/history_strip.rs`：
   - 实现模块内懒加载历史缓存（`OnceLock<Mutex<Option<Vec<DoctorHistoryEntry>>>>`）与更新/清空辅助函数；
   - 实现 `render_doctor_history_strip`：渲染最近 14 次评分趋势柱状条、分差徽章、可用空间变化、已解决/新增项折叠摘要及「清空记录 / Clear」按钮；
   - 确保所有按钮与徽章 `whitespace_nowrap()`、适配深浅色与中英文；
   - 补齐纯逻辑单测覆盖分差/空间变化与折叠摘要格式化。
3. 在 `src/views/doctor_view.rs` 最小接线（保持总行数 ≤ 790）：
   - 声明 `#[path = "doctor_view/history_strip.rs"] mod history_strip;`；
   - 在 `trigger_system_doctor` 完成回调中异步记录历史并更新缓存；
   - 在 `render_doctor_view` 中挂载 `self.render_doctor_history_strip(loc, p, cx)`。
4. 门禁验证：
   - `./scripts/verify_guards.sh`（确认所有文件 ≤ 800 行且生产代码零 unwrap/expect/panic）；
   - `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`；
   - `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`；
   - `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core doctor` 与 `cargo test --locked --bin appcycle doctor_view`。
