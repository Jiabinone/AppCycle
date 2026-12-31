# Ticket 01: APFS 本地快照一键创建与 Markdown/JSON 审计导出

- **ID**: `apfs-snapshot-create-and-export-01`
- **Spec**: `docs/specs/apfs-snapshot-create-and-export.md`
- **Complexity**: `standard`
- **Touches UI**: `true`

## 任务清单
1. **核心创建引擎 (`crates/appcycle-core/src/apfs_snapshots.rs`)**
   - 实现 `parse_created_snapshot_date(output: &str) -> Option<String>` 并复用 `is_valid_snapshot_date` 严格校验。
   - 实现 `create_local_apfs_snapshot() -> Result<String, String>`（调用 `/usr/bin/tmutil localsnapshot`，记录 `console_log`，双语结果与错误文案）。
   - 通过 `#[path = "apfs_snapshots_report.rs"] mod report; pub use report::{export_apfs_snapshots_json, format_apfs_snapshots_markdown};` 暴露报告模块，确保文件 ≤ 800 行。
2. **报告导出子模块 (`crates/appcycle-core/src/apfs_snapshots_report.rs`)**
   - 实现 `format_apfs_snapshots_markdown(report: &ApfsSnapshotsReport, loc: Locale) -> String`（中英双语 Markdown 表格与空状态）。
   - 实现 `export_apfs_snapshots_json(report: &ApfsSnapshotsReport) -> Result<PathBuf, String>`（原子写入 `~/Downloads/AppCycle-APFS-Snapshots-<YYYYMMDD-HHMMSS>.json`，Unix 下权限 `0o600`）。
   - 在 `#[cfg(test)]` 中编写完整单元测试（日期解析、Markdown 中英与空态、JSON 导出序列化）。
3. **GUI 与双语接入 (`src/views/apfs_snapshots_view.rs`, `src/i18n/apfs_snapshots.rs`)**
   - 新增 `execute_apfs_create`（复用 `run_apfs_mutation`，不改动 `roadmap_state.rs`）。
   - Hero 卡片按钮组新增「创建快照」「复制 Markdown」「导出 JSON」，支持 `flex_wrap` 与禁用态保护。
   - 补齐 `src/i18n/apfs_snapshots.rs` 中英双语文案。
4. **CLI 接入 (`src/cli_evolution.rs`, `src/i18n/cli.rs`)**
   - 扩展 `run_cli_snapshots` 支持 `--create` 与 `--json` 组合。
   - 更新 `src/i18n/cli.rs` 帮助文案。

## 验收与自检
- 运行 `./scripts/check.sh` 与 `./scripts/verify_guards.sh`（严格 ≤ 800 行、无 `.unwrap()`/`.expect()`/`panic!()`）。
- 确认 `git diff` 严格限定在 `owned_paths` 范围内。
