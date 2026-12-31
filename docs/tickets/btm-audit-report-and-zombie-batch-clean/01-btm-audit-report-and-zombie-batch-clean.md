# Ticket 01: macOS 后台任务（BTM）审计报告导出与可直管僵尸项一键批量清理 (`btm-audit-report-and-zombie-batch-clean-01`)

## 目标
补齐 Startup -> BTM 后台任务视图的安全审计报告导出（Markdown 复制 / JSON 导出）与用户级可直管僵尸项一键批量清理能力。

## Owned Paths（严禁越界修改）
- `crates/appcycle-core/src/security_profile.rs`
- `crates/appcycle-core/src/security_profile/btm_report.rs`
- `src/views/btm_actions.rs`
- `src/views/btm_view.rs`
- `docs/specs/btm-audit-report-and-zombie-batch-clean.md`
- `docs/tickets/btm-audit-report-and-zombie-batch-clean/01-btm-audit-report-and-zombie-batch-clean.md`

## 实施步骤
1. **Core 审计与筛选模块（`crates/appcycle-core/src/security_profile/btm_report.rs` + `security_profile.rs`）**
   - 在 `security_profile.rs` 添加 1 行 `pub mod btm_report;`。
   - 在 `security_profile/btm_report.rs` 实现 `BtmAuditSummary`、`summarize_btm_entries`、`BtmCleanableZombie`、`collect_cleanable_user_zombies`、`format_btm_audit_markdown` 与 `export_btm_audit_json_to_downloads`（复用 `fs_utils::unique_export_path` 与 `0o600` 权限）。
   - 补齐覆盖统计、用户级僵尸安全过滤、去重、Markdown 转义与 JSON 写入的单元测试。
2. **UI 动作与工具栏接线（`src/views/btm_actions.rs` + `src/views/btm_view.rs`）**
   - 在 `btm_actions.rs` 实现 `copy_btm_audit_markdown`、`export_btm_audit_json`、`execute_clean_user_btm_zombies` 与 `render_btm_audit_toolbar_buttons`（双语文案对齐、`whitespace_nowrap()` 防截断）。
   - 在 `btm_view.rs` 顶部操作区最小接线调用 `render_btm_audit_toolbar_buttons`，确保 `btm_view.rs` 严格 ≤ 785 行。
   - 补充 `btm_actions.rs` 范围标签格式化单元测试。

## 验收标准
- [ ] `crates/appcycle-core/src/security_profile/btm_report.rs` 单元测试全部通过，严格拦截系统级 `/Library/` 与 `com.apple.` 路径。
- [ ] BTM 页面顶部工具栏可一键复制当前筛选视图 Markdown 审计报告、导出 0o600 权限 JSON 文件至 `~/Downloads/`，存在可直管用户级僵尸项时可一键批量清理并记录操作历史。
- [ ] 所有文件严格 ≤ 800 行，无新增 crate，无 `.unwrap()`/`.expect()`/`panic!()`，通过 `fmt`、`clippy` 与测试门禁。
