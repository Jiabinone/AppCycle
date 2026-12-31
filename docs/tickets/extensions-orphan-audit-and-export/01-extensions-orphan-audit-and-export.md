# Ticket 01: 系统扩展中心未匹配宿主（孤儿扩展）快筛与审计报告导出

## 目标
在不触碰 `roadmap_state.rs` 与 `src/i18n/startup.rs` 的前提下，为系统扩展中心补齐「未匹配宿主（孤儿扩展）」一键快筛与语义搜索，以及 Markdown 剪贴板复制与 0o600 原子 JSON 审计导出。

## 文件边界（`owned_paths`）
- 新建 `crates/appcycle-core/src/extensions_clean/report.rs`
- 修改 `crates/appcycle-core/src/extensions_clean.rs`（引入 `report` 子模块并 `pub use`）
- 新建 `src/views/extensions_view/report_actions.rs`
- 修改 `src/views/extensions_view.rs`（引入 `report_actions`、切换至 `matches_extension_query` 并接入孤儿快筛胶囊与复制/导出按钮，严禁超过 800 行）

## 实现步骤
1. **核心层 (`crates/appcycle-core/src/extensions_clean/report.rs`)**：
   - 实现 `ExtensionsAuditSummary`、`summarize_extensions`、`matches_extension_query`、`format_extensions_markdown`、`export_extensions_json_to_dir` 与 `export_extensions_json_to_downloads`。
   - Markdown 报告含分类汇总、孤儿扩展优先清单及完整表格，严格清洗 `|`、换行符与控制字符。
   - JSON 导出采用 `write_file_atomic_nofollow` + `0o600` 权限。
2. **UI 层 (`src/views/extensions_view/report_actions.rs` & `src/views/extensions_view.rs`)**：
   - 实现孤儿快筛胶囊按钮（点击将 `InlineSearchKind::Extensions` 的搜索文本在 `"orphan:"` 与 `""` 间切换，并同步通知窗口文本输入更新）。
   - 实现「复制清单 / Copy MD」与「导出 JSON / Export JSON」操作函数与按钮组件（放在 `report_actions.rs`，确保 `extensions_view.rs` 精简 ≤ 770 行）。
3. **测试与门禁**：
   - 在 `crates/appcycle-core/src/extensions_clean/report.rs` 编写完整单元测试。
   - 运行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、定向 `cargo test` 与 `./scripts/verify_guards.sh`。

## 验收标准
- `Startup -> 系统扩展` 在存在未匹配宿主扩展时展示高亮「仅看未匹配宿主 (N)」胶囊，点击可一键切换筛选且搜索框支持 `orphan:` / `system:` / `removable:` 语义查询。
- 工具栏「复制清单」与「导出 JSON」按钮在中英文深浅色模式下排版无溢出，导出文件落盘 `~/Downloads/AppCycle-Extensions-*.json`（`0o600`）并写入操作历史。
- 所有文件严格 ≤ 800 行，生产代码零 `.unwrap()` / `.expect()` / `panic!()`。
