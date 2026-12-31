# macOS 后台任务（BTM）审计报告导出与可直管僵尸项一键批量清理

## 1. 背景与痛点
在 AppCycle 的「启动与后台项（Startup）」中心中，launchd 自启动与系统扩展均已具备完善的审计报告导出与孤儿治理能力，唯独 **macOS 后台任务（BTM / `sfltool dumpbtm`）** 视图目前仍缺少：
1. **安全审计报告导出**：排查不明驻留后台项或向团队/IT 提交自查清单时，无法将当前 BTM 条目（含已允许、已禁用、僵尸孤儿项、开发者、关联宿主与 launchd 路径）一键复制为 Markdown 或导出为 JSON 文件。
2. **僵尸后台项批量治理**：当卸载多个旧软件后，BTM 列表往往残留多条已失效且关联用户级 `~/Library/LaunchAgents/*.plist` 的僵尸项，目前只能逐条手工点击删除，效率极低。

## 2. 目标与范围
### 2.1 Core 层（`crates/appcycle-core/src/security_profile/btm_report.rs` + `security_profile.rs` 1 行导出）
- 在 `crates/appcycle-core/src/security_profile.rs` 仅新增 `pub mod btm_report;`（保持 ≤ 720 行）。
- 在 `crates/appcycle-core/src/security_profile/btm_report.rs` 实现：
  - `BtmAuditSummary { total, allowed_count, disabled_count, zombie_count, launchd_managed_count, cleanable_user_zombie_count, privileged_zombie_count }` 与 `summarize_btm_entries(entries: &[BtmEntry]) -> BtmAuditSummary`；
  - `BtmCleanableZombie { name, label, plist_path }` 与 `collect_cleanable_user_zombies(entries: &[BtmEntry]) -> Vec<BtmCleanableZombie>`：
    - 仅挑选 `e.is_zombie == true` 且同时具备 `linked_startup_path` 与 `linked_launchd`，并且 `linked_startup_path` 位于当前用户 `~/Library/LaunchAgents/`（非 `/Library/` 或 `/System/` 系统提权目录）、且不以 `com.apple.` 开头的安全可直管僵尸项（按 `plist_path` 去重）；
  - `format_btm_audit_markdown(entries: &[BtmEntry], scope_label: &str, loc: Locale) -> String`：
    - 输出含生成时间、筛选范围、总计/已允许/已禁用/僵尸/可直管统计，以及 Markdown 转义表格（名称、状态、开发者、类型、宿主应用、路径/launchd 标签）；
  - `export_btm_audit_json_to_downloads(entries: &[BtmEntry], scope_label: &str, loc: Locale) -> Result<PathBuf, String>`：
    - 使用 `crate::fs_utils::unique_export_path` 防同秒覆盖，原子写入 `~/Downloads/AppCycle-BTM-Audit-<YYYYMMDD-HHMMSS>.json` 并收紧权限 `0o600`。

### 2.2 UI 层（`src/views/btm_actions.rs` + `src/views/btm_view.rs` 最小接线）
- **无需修改 `roadmap_state.rs`**：完全复用 `self.roadmap.btm_entries`、`btm_busy`、`btm_filter`、`btm_search`。
- 在 `src/views/btm_actions.rs`（当前 340 行，空间充裕）实现：
  - `copy_btm_audit_markdown(&mut self, filtered: Vec<BtmEntry>, scope_label: String, cx: &mut Context<Self>)`：复制当前筛选视图的 BTM 审计 Markdown 到剪贴板并 Toast 反馈；
  - `export_btm_audit_json(&mut self, filtered: Vec<BtmEntry>, scope_label: String, cx: &mut Context<Self>)`：后台线程导出 JSON 审计文件到 `~/Downloads/` 并 Toast 反馈缩短路径；
  - `execute_clean_user_btm_zombies(&mut self, cx: &mut Context<Self>)`：在后台线程对 `collect_cleanable_user_zombies(&self.roadmap.btm_entries)` 逐项调用 `remove_startup_item(&path, &label, use_trash)`，随后刷新 `startup_items` 与（若管理员会话活跃则）重扫 `btm_entries`，同步更新内存列表、写入 `HistoryKind::Clean` 历史记录并弹出双语 Toast（若有需要管理员权限的系统级僵尸项未包含在内，提示用户逐项处理或使用重置 BTM）；
  - `render_btm_audit_toolbar_buttons(&self, filtered: &[BtmEntry], scope_label: String, cleanable_zombie_count: usize, cx: &mut Context<Self>) -> AnyElement`：渲染紧凑的「清理僵尸 (N) / Clean Zombies (N)」（仅当 `cleanable_zombie_count > 0` 时显示）、「复制审计 / Copy Audit」、「导出 JSON / Export JSON」按钮，均带 `whitespace_nowrap()` 防换行折断。
- 在 `src/views/btm_view.rs`（当前 761 行）仅增加 ≤ 10 行调用 `self.render_btm_audit_toolbar_buttons(...)`（保持严格 ≤ 780 行）。

## 3. 非目标与技术红线
- 不触碰 `src/views/roadmap_state.rs`、`src/app_view.rs`、`crates/appcycle-core/src/lib.rs`。
- 严禁自动删除 `/Library/` 系统级或 `com.apple.` 条目，批量清理严格限定在用户级 `~/Library/LaunchAgents/` 僵尸项。
- 零新增外部 crate；生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。

## 4. 验证策略
- 单元测试（`crates/appcycle-core/src/security_profile/btm_report.rs`）：
  1. `summarize_btm_entries` 统计各项数量准确；
  2. `collect_cleanable_user_zombies` 正确筛选用户级 `~/Library/LaunchAgents/` 僵尸项，严格排除非僵尸项、`/Library/LaunchDaemons` 系统项、`com.apple.` 项并按路径去重；
  3. `format_btm_audit_markdown` 中英文输出与 Markdown 单元格特殊字符转义正确；
  4. `export_btm_audit_json_to_downloads`（内部辅助函数对临时目录）验证 JSON 结构完整性与 `0o600` 权限。
- UI 逻辑单测（`src/views/btm_actions.rs`）：验证当前筛选范围标签生成（中英文 + 搜索词组合）。
- 构建检查：`cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core btm_report`、`cargo test --locked --bin appcycle`。
