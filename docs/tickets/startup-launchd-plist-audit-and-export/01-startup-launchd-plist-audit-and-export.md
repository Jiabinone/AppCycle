# Ticket: startup-launchd-plist-audit-and-export-01

## 目标
基于 `docs/specs/startup-launchd-plist-audit-and-export.md` 端到端交付 launchd 自启动 plist 结构化解析复制与 Markdown 审计报告导出功能。

## Owned Paths（严禁越界修改其他文件）
- `crates/appcycle-core/src/startup.rs`
- `crates/appcycle-core/src/startup/audit.rs`
- `src/views/startup_page.rs`
- `src/views/startup_page/audit_actions.rs`
- `src/i18n/startup.rs`
- `src/i18n/startup/audit.rs`
- `docs/specs/startup-launchd-plist-audit-and-export.md`
- `docs/tickets/startup-launchd-plist-audit-and-export/01-startup-launchd-plist-audit-and-export.md`

## 实施步骤
1. **核心层审计与解析子模块**：
   - 在 `crates/appcycle-core/src/startup.rs` 顶部增加 `pub mod audit;`（保持 `startup.rs` ≤ 795 行）。
   - 新建 `crates/appcycle-core/src/startup/audit.rs`，实现：
     - `StartupPlistInspection`、`inspect_startup_plist(path: &Path)`（基于 `plist::Value` 同时支持 XML 与 Binary plist，严格拒绝符号链接与超限大文件）、`format_startup_plist_summary`；
     - `format_startup_audit_markdown`、`export_startup_audit_markdown_to_dir`、`export_startup_audit_markdown_to_downloads`（使用 `write_file_atomic_nofollow` 写入 `~/Downloads/AppCycle-Startup-<YYYYMMDD-HHMMSS>.md`，`0o600` 权限）；
     - 完整单元测试（XML plist、Binary plist、KeepAlive 字典/布尔、符号链接拒绝、Markdown 转义与落盘权限）。
2. **UI 与 i18n 子模块**：
   - 在 `src/i18n/startup.rs` 顶部增加 `pub mod audit;`（保持 `src/i18n/startup.rs` ≤ 770 行），在 `src/i18n/startup/audit.rs` 实现全部中英双语文案。
   - 新建 `src/views/startup_page/audit_actions.rs`（由 `src/views/startup_page.rs` 通过 `mod audit_actions;` 引入），封装：
     - `render_startup_header_actions`（包含「复制报告」「导出 Markdown」「刷新状态」三枚紧凑按钮，把原 `refresh_btn` 一并迁入使 `startup_page.rs` 行数更充裕）；
     - `render_startup_copy_plist_btn`（单条行尾「复制配置 / Copy Plist」按钮，后台线程解析 plist 并复制到剪贴板）；
     - 对应的后台复制与导出动作方法。
   - 在 `src/views/startup_page.rs` 接入上述页头操作组与行尾按钮。
3. **验证**：
   - 运行定向单测：`APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core startup::audit`
   - 运行格式、clippy 与护栏检查：`cargo fmt --all -- --check`、`APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`、`./scripts/verify_guards.sh`。

## 验收检查清单
- [ ] 支持解析 XML 与 Binary `.plist`，正确提取 `ProgramArguments`/`Program`/`RunAtLoad`/`KeepAlive`/`StartInterval`/日志路径与可读 XML 片段
- [ ] 拒绝符号链接 `.plist` 与符号链接导出目录/目标文件
- [ ] 页头「复制报告 / 导出 Markdown」严格反映当前选中的 `StartupFilter` 视图
- [ ] 所有涉及文件严格 ≤ 800 行，无新增外部依赖，无生产 `.unwrap()`/`.expect()`/`panic!()`
