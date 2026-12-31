# AppCycle 操作历史累计统计与审计导出规格说明

## 1. 背景与痛点
1. 当前「操作记录」页第 4 张统计卡片仅展示「本次已释放」（`self.reclaimed_total_bytes`），应用重启即归零，用户无法直观看到 AppCycle 历史累计释放的总磁盘空间。
2. `crates/appcycle-core/src/history.rs` 当前直接使用裸 `std::fs::write` 写入 `history.json`，未遵循 AppCycle 安全规范的 `write_file_atomic_nofollow(..., 0o600)` 原子防符号链接写入。
3. 用户完成大清理、软件批量升级或卸载排障后，缺少将操作记录一键复制为 Markdown 审计报告或导出 JSON 文件归档的能力，也不支持快捷复制单条操作摘要。

## 2. 目标与范围
- 升级 `crates/appcycle-core/src/history.rs`：
  - 将 `save_history` 加固为 `write_file_atomic_nofollow`（`0o600` 权限）；
  - 新增纯函数 `parse_reclaimed_bytes_from_delta(delta: &str) -> Option<u64>`，无损向后兼容解析已有 `HistoryEntry.delta_label`（如 `"-1.25 GB"`、`"-420.5 MB"`、`"-800 KB"`、`"-512 B"`、`"+..."` 不计入释放）；
  - 新增 `HistorySummary` 与 `summarize_history(entries: &[HistoryEntry]) -> HistorySummary`，聚合各类型计数及历史累计释放总字节数 `total_reclaimed_bytes`；
  - 新增 `format_history_markdown(entries: &[HistoryEntry], loc: Locale) -> String` 与 `format_history_json(entries: &[HistoryEntry]) -> Result<String, String>`；
  - 新增 `export_history_report_to_downloads(entries: &[HistoryEntry], as_json: bool, loc: Locale) -> Result<PathBuf, String>`，通过 `write_file_atomic_nofollow(..., 0o600)` 安全导出到 `~/Downloads/AppCycle-History-<YYYYMMDD-HHMMSS>.{md,json}`。
- 升级 `src/views/history_page.rs`：
  - 第 4 张统计卡升级为「累计已释放」，取 `history_summary.total_reclaimed_bytes.max(self.reclaimed_total_bytes)`；若本次会话有新增释放则显示副文案（如 `本次 +1.2 GB` / `Session +1.2 GB`）；
  - 头部操作区新增「复制报告 (MD)」与「导出 JSON」按钮（作用于当前筛选视图 `filtered` 记录；无记录时隐藏），分别调用 `copy_text_to_clipboard` 和 `export_history_report_to_downloads`，完成后弹双语 Toast 提示；
  - 每条历史记录右侧新增轻量「复制」按钮，一键复制 `[时间] 标题 — 详情` 到剪贴板。

## 3. 安全与技术约束
- 不新增任何外部依赖，不修改 `HistoryEntry` 已有序列化字段，100% 兼容历史 `history.json`。
- 严禁触碰 `src/app_view.rs`、`crates/appcycle-core/src/lib.rs` 等公共入口文件，所有改动收敛在 `history.rs` 与 `history_page.rs`。
- 生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`，两文件均严格 `<= 800` 行。
- 全量简体中文 / English 双语文案对齐。

## 4. 测试与验收标准
- `crates/appcycle-core/src/history.rs` 单元测试覆盖：
  - `parse_reclaimed_bytes_from_delta`（B / KB / MB / GB / 小数 / 正向增长忽略 / 非法字符串）；
  - `summarize_history` 各类型计数与累计释放字节求和；
  - `format_history_markdown` 中英文输出与空列表处理；
  - `format_history_json` 可反序列化回 `Vec<HistoryEntry>`；
  - 临时目录原子写入与读取往返测试。
- 通过 `./scripts/verify_guards.sh`、`./scripts/check.sh`，并通过 Zero-Hijack 后台视觉验收 `--nav history`（中英文深浅色无布局溢出与文字截断）。
