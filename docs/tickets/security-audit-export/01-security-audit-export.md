# Ticket: `security-audit-export-01` — 安全审计合规态势条与 Markdown/JSON 报告导出

## 目标
在 `security_audit.rs`、`security_audit_view.rs` 与 `src/i18n/security_audit.rs` 中实现安全审计双语 Markdown 报告生成、JSON 安全原子导出以及汇总卡片的公证合规率/风险分布可视化条。

## 允许修改的文件 (`owned_paths`)
- `crates/appcycle-core/src/security_audit.rs`
- `src/views/security_audit_view.rs`
- `src/i18n/security_audit.rs`
- `docs/specs/security-audit-export.md`
- `docs/tickets/security-audit-export/01-security-audit-export.md`

## 实现步骤
1. **核心领域层 (`crates/appcycle-core/src/security_audit.rs`)**：
   - 注意当前文件为 663 行，新增代码必须精炼，确保最终总行数严格 `<= 780` 行（绝不超 800 行红线）。
   - 实现 `pub fn notarized_ratio_pct(report: &SecurityAuditReport) -> u8`。
   - 实现 `pub fn format_security_audit_markdown(report: &SecurityAuditReport, loc: Locale) -> String`（输出总览指标、高危/需关注应用列表、敏感权限计数与重复应用副本）。
   - 实现 `pub fn export_security_audit_json(report: &SecurityAuditReport) -> Result<PathBuf, String>`（使用 `write_file_atomic_nofollow(..., 0o600)` 写入 `~/Downloads/AppCycle-Security-Audit-<YYYYMMDD-HHMMSS>.json`）。
   - 在已有 `#[cfg(test)]` 模块中增加紧凑单测覆盖上述逻辑与边界条件。
2. **双语文案 (`src/i18n/security_audit.rs`)**：
   - 新增「复制报告 (MD)」「导出 JSON」、复制成功 Toast、导出成功 Toast、公证合规率标签的中英双语函数。
3. **UI 接线 (`src/views/security_audit_view.rs`)**：
   - 注意当前文件为 672 行，新增 UI 代码须复用已有 `btn_box` / 辅助组件，确保最终总行数严格 `<= 780` 行。
   - 在 `render_sa_summary_card` 操作按钮区，当 `report.is_some()` 时追加「复制报告 (MD)」与「导出 JSON」按钮（点击分别调用 `format_security_audit_markdown` + `copy_text_to_clipboard` 和 `export_security_audit_json` 并弹 Toast）。
   - 在汇总卡片底部增加一行「公证合规率」水平进度条与百分比文案，直观呈现整机安全态势。
4. **质量门禁与视觉验收**：
   - 运行 `./scripts/verify_guards.sh`（严格确认所有文件 `<= 800` 行）。
   - 运行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh ./scripts/check.sh`。
   - 执行 Zero-Hijack 验收 `--nav settings` 检查布局与视觉品质。

## 验收标准
- [ ] `security_audit.rs`、`security_audit_view.rs` 均严格 `<= 800` 行，零 `.unwrap()`/`.expect()`/`panic!()`。
- [ ] 扫描后可一键复制中英双语 Markdown 安全报告、安全导出 JSON 至 `~/Downloads/`，汇总卡片清晰展示公证合规率进度条。
- [ ] `./scripts/verify_guards.sh`、`./scripts/check.sh` 全部通过。
