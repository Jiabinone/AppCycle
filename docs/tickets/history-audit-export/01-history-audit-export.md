# Ticket: `history-audit-export-01` — 操作历史累计释放统计与审计报告导出

## 目标
升级 `crates/appcycle-core/src/history.rs` 与 `src/views/history_page.rs`，实现历史累计释放空间持久化聚合、原子防符号链接写入加固，以及界面一键复制 Markdown 报告、导出 JSON 与单条摘要复制。

## 允许修改的文件 (`owned_paths`)
- `crates/appcycle-core/src/history.rs`
- `src/views/history_page.rs`
- `docs/specs/history-audit-export.md`
- `docs/tickets/history-audit-export/01-history-audit-export.md`

## 实现步骤
1. **核心领域层 (`crates/appcycle-core/src/history.rs`)**：
   - 将 `save_history` 改用 `crate::fs_utils::write_file_atomic_nofollow(&path, json.as_bytes(), 0o600)`；抽取可测辅助函数 `save_history_to_path` / `load_history_from_path`。
   - 实现 `parse_reclaimed_bytes_from_delta(delta: &str) -> Option<u64>`：仅解析以 `'-'` 开头的空间释放标签，支持 `B`、`KB`、`MB`、`GB`、`TB`（大小写不敏感，容忍空格），采用 saturating 算术防溢出。
   - 定义 `HistorySummary { total_entries, update_count, uninstall_count, clean_count, other_count, total_reclaimed_bytes }` 与 `summarize_history(entries: &[HistoryEntry]) -> HistorySummary`。
   - 实现 `format_history_markdown(entries: &[HistoryEntry], loc: Locale) -> String` 与 `format_history_json(entries: &[HistoryEntry]) -> Result<String, String>`。
   - 实现 `export_history_report_to_downloads(entries: &[HistoryEntry], as_json: bool, loc: Locale) -> Result<PathBuf, String>`（落盘 `~/Downloads/AppCycle-History-<YYYYMMDD-HHMMSS>.{md,json}`，采用 `write_file_atomic_nofollow(..., 0o600)`）。
   - 补齐 `#[cfg(test)] mod tests` 全覆盖上述所有函数与边界场景。
2. **界面接线 (`src/views/history_page.rs`)**：
   - 使用 `summarize_history(&self.history)` 驱动统计卡片，第 4 张卡展示「累计已释放」（取 `summary.total_reclaimed_bytes.max(self.reclaimed_total_bytes)`），当 `self.reclaimed_total_bytes > 0` 时展示小号副文案提示本次会话释放量。
   - 在头部操作区（`section_header` 右侧）当 `!filtered.is_empty()` 时增加「复制 Markdown」与「导出 JSON」按钮（与「清空记录」按钮并排且保持 `whitespace_nowrap` 防换行溢出）：
     - 「复制 Markdown」调用 `format_history_markdown` + `appcycle_core::console_log::copy_text_to_clipboard` 并弹双语 Toast；
     - 「导出 JSON」调用 `export_history_report_to_downloads` 并弹双语 Toast（显示缩短路径 `shorten_home`）。
   - 在每条历史记录右侧增加紧凑「复制」按钮，复制 `[timestamp] title — detail` 并弹 Toast。
   - 保持 `src/views/history_page.rs <= 650` 行（远低于 800 行红线）。
3. **质量门禁与视觉验收**：
   - 运行 `./scripts/verify_guards.sh` 与 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh ./scripts/check.sh`。
   - 走 Zero-Hijack 流程检查 `--nav history`（中英文深色/浅色），确认按钮对齐、无溢出、无截断。

## 验收标准
- [ ] `history.rs` 使用 `write_file_atomic_nofollow(..., 0o600)` 落盘，所有单测通过。
- [ ] 「操作记录」页准确展示历史累计释放空间、支持复制 Markdown / 导出 JSON / 单条复制，双语文案完整。
- [ ] `./scripts/verify_guards.sh`、`./scripts/check.sh` 与 Zero-Hijack `--nav history` 验收全部通过。
