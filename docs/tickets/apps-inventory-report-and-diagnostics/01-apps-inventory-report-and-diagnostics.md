# Ticket: apps-inventory-report-and-diagnostics-01

## 目标
基于 `docs/specs/apps-inventory-report-and-diagnostics.md` 端到端交付应用筛选清单 Markdown/CSV 资产导出与单应用排障诊断信息一键复制能力。

## Owned Paths（严禁越界修改其他文件）
- `crates/appcycle-core/src/scanner.rs`
- `crates/appcycle-core/src/scanner/report.rs`
- `src/views/apps_page.rs`
- `src/views/app_detail_extra.rs`
- `src/i18n/apps.rs`
- `docs/specs/apps-inventory-report-and-diagnostics.md`
- `docs/tickets/apps-inventory-report-and-diagnostics/01-apps-inventory-report-and-diagnostics.md`

## 实施步骤
1. **核心层报告与诊断子模块**：
   - 在 `crates/appcycle-core/src/scanner.rs` 增加 `pub mod report;`。
   - 新建 `crates/appcycle-core/src/scanner/report.rs`，实现：
     - `format_apps_inventory_markdown`、`format_apps_inventory_csv`（包含 CSV 引号转义及 `= + - @` 公式注入防护）；
     - `export_apps_inventory_csv_to_dir`、`export_apps_inventory_csv_to_downloads`（使用 `write_file_atomic_nofollow` 原子写入 `~/Downloads/AppCycle-Apps-<YYYYMMDD-HHMMSS>.csv`，`0o600` 权限，拒绝符号链接）；
     - `format_app_diagnostics_markdown(app, profile, extension_count, loc)`；
     - 完整单元测试。
2. **UI 与 i18n 接线**：
   - 在 `src/i18n/apps.rs` 补充清单导出与诊断复制的中英双语文案（保持总行数 ≤ 700）。
   - 在 `src/views/apps_page.rs` 工具栏右侧新增「复制清单 / Copy MD」与「导出 CSV / Export CSV」紧凑按钮，严格基于当前 `filtered_apps()` 执行复制或异步落盘导出并弹出 Toast。
   - 在 `src/views/app_detail_extra.rs` 的安全画像卡片头部右侧新增「复制诊断 / Copy Diagnostics」按钮，一键将单应用完整诊断卡片复制到剪贴板并提示 Toast。
3. **验证**：
   - 运行定向单测：`APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core scanner::report`
   - 运行格式、clippy 与护栏检查：`cargo fmt --all -- --check`、`APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`、`./scripts/verify_guards.sh`。

## 验收检查清单
- [ ] Markdown 清单汇总与 `deduped_total_bytes` 一致，表格对 `|` 与换行安全转义
- [ ] CSV 导出符合 RFC 4180 转义并对公式前缀（`= + - @`）做安全防护，落盘权限 `0o600` 且拒绝符号链接
- [ ] 单应用诊断卡片在未加载/已加载 `AppSecurityProfile` 时均能输出干净的中英文 Markdown 摘要
- [ ] 所有涉及文件严格 ≤ 800 行，无新增外部依赖，无生产 `.unwrap()`/`.expect()`/`panic!()`
