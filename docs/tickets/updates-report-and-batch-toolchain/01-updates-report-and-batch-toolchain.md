# Ticket 01: 软件更新中心待更新报告导出与开发工具链批量升级

- **ID**: `updates-report-and-batch-toolchain-01`
- **Spec**: `docs/specs/updates-report-and-batch-toolchain.md`
- **Complexity**: `standard`
- **Touches UI**: `true`

## 任务清单
1. **核心更新报告与工具链命令模块 (`crates/appcycle-core/src/updates_report.rs`, `crates/appcycle-core/src/lib.rs`)**
   - 新建 `updates_report.rs` 并在 `lib.rs` 声明 `pub mod updates_report;`。
   - 实现 `format_updates_markdown`（按来源分组的双语 Markdown 报告）、`export_updates_json`（原子写入 `~/Downloads/AppCycle-Updates-<YYYYMMDD-HHMMSS>.json`，Unix `0o600`）与 `build_toolchain_upgrade_commands` / `format_toolchain_upgrade_script`（安全校验 + 去重）。
   - 编写完整单元测试覆盖正常与边界输入。
2. **操作层与批量工具链升级 (`src/views/updates_actions.rs`)**
   - 实现 `copy_updates_markdown_action`、`export_updates_json_action`、`copy_toolchain_commands_action`。
   - 实现 `start_batch_toolchain_upgrade`（复用 `upgrading_all` 与 `batch_upgrade_progress`，串行升级可见工具链项、更新缓存与历史记录、同步托盘）。
3. **UI 与双语接入 (`src/views/updates_page.rs`, `src/i18n/updates.rs`)**
   - 顶部操作栏新增「复制清单」「导出 JSON」按钮（空列表时禁用）。
   - 存在待更新工具链时展示「复制工具链命令」与「升级工具链 (N)」按钮。
   - 补齐 `src/i18n/updates.rs` 中英双语文案，确保所有文件严格 ≤ 800 行。

## 验收与自检
- 运行 `./scripts/check.sh` 与 `./scripts/verify_guards.sh`（严格 ≤ 800 行、无 `.unwrap()`/`.expect()`/`panic!()`）。
- 确认 `git diff` 严格限定在 `owned_paths` 范围内。
