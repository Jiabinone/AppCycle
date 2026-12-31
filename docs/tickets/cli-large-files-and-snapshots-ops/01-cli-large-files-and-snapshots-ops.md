# Ticket 01: 无头 CLI 空间与 APFS 快照运维升级

- **ID**: `cli-large-files-and-snapshots-ops-01`
- **Spec**: `docs/specs/cli-large-files-and-snapshots-ops.md`
- **Owned Paths**:
  - `crates/appcycle-core/src/large_files.rs`
  - `crates/appcycle-core/src/large_files/filter.rs`
  - `src/cli_evolution.rs`
  - `src/cli_evolution_ops.rs`
  - `src/i18n/cli.rs`
  - `docs/specs/cli-large-files-and-snapshots-ops.md`
  - `docs/tickets/cli-large-files-and-snapshots-ops/01-cli-large-files-and-snapshots-ops.md`

## 实施步骤
1. **核心层大文件查询过滤模块**
   - 新建 `crates/appcycle-core/src/large_files/filter.rs`：
     - 实现 `LargeFileQueryFilter`、`parse_large_file_kind_arg` 与 `filter_large_files_report`；
     - 编写完整单元测试（至少 6 个用例覆盖类型解析、组合筛选、重复组同步重算与空结果）。
   - 在 `crates/appcycle-core/src/large_files.rs` 顶部仅添加 `pub mod filter;`（确认 ≤ 800 行）。
2. **无头 CLI 运维子命令升级**
   - 新建 `src/cli_evolution_ops.rs`：
     - 实现带参数结构体的 `run_cli_large_files`（支持 `--dir`、`--min-mb`、`--limit`、`--kind`、`--stale-days`、`--duplicates`、`--markdown`、`--json` 及严格校验）；
     - 实现带参数结构体的 `run_cli_snapshots`（支持 `--create`、`--prune-keep`、`--prune-older-days`、`--apply`、`--yes`、`--markdown`、`--json`，严格执行互斥与 `--apply --yes` 双重安全门禁，复用 `plan_apfs_retention`、`prune_apfs_snapshots_by_tokens`、`format_retention_plan_summary`、`format_apfs_snapshots_markdown`）；
     - 编写完整单元测试覆盖所有参数解析、互斥拦截、安全拒绝与格式化逻辑（不调用真实 `tmutil` 删除）。
   - 在 `src/cli_evolution.rs` 中接入 `#[path = "cli_evolution_ops.rs"] mod cli_evolution_ops;`，将 `run_cli_large_files` 与 `run_cli_snapshots` 委托给子模块。
   - 在 `src/i18n/cli.rs` 同步更新 `help_text` 中英文帮助条目（保持 `help_text_switches_between_locales_and_lists_core_commands` 全绿，英文帮助不含中文字符）。
3. **验证门禁**
   - 运行 `./scripts/verify_guards.sh`；
   - 运行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core large_files` 与 `cargo test --locked --bin appcycle cli`。
