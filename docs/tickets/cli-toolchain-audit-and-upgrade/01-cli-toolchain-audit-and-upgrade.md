# Ticket 01: 无头 CLI 开发工具链盘点与安全批量升级（`appcycle toolchain`）

- **Spec**: `docs/specs/cli-toolchain-audit-and-upgrade.md`
- **Owned Paths**:
  - `crates/appcycle-core/src/toolchain.rs`
  - `crates/appcycle-core/src/toolchain/report.rs`
  - `src/cli.rs`
  - `src/cli_toolchain.rs`
  - `src/i18n/cli.rs`
  - `docs/specs/cli-toolchain-audit-and-upgrade.md`
  - `docs/tickets/cli-toolchain-audit-and-upgrade/01-cli-toolchain-audit-and-upgrade.md`

## 实施清单
1. **Core 工具链报告与批量升级模块**：
   - 新建 `crates/appcycle-core/src/toolchain/report.rs`：
     - 定义 `ToolchainEcosystemStat`、`ToolchainInventorySummary`、`ToolchainUpgradeOutcome`、`ToolchainBatchUpgradeReport`、`ToolchainAuditPayload`。
     - 实现 `normalize_toolchain_ecosystem_filter`、`filter_inventory_by_ecosystem`、`filter_toolchain_updates_by_ecosystem`、`format_toolchain_report_markdown`、`execute_toolchain_upgrades`。
     - 编写单元测试覆盖生态过滤、非法生态拒绝、双语 Markdown 表格转义与空升级列表处理。
   - 在 `crates/appcycle-core/src/toolchain.rs` 声明 `pub mod report;` 并做最小 `pub use` 重导出（保持 `toolchain.rs <= 725` 行）。
2. **CLI 子命令与帮助接线**：
   - 新建 `src/cli_toolchain.rs`：
     - 实现 `ToolchainCliOptions`、`parse_toolchain_options`、`run_cli_toolchain`。
     - 支持 `--outdated`、`--eco <name>` / `--eco=<name>`、`--apply`、`--yes`、`--json`、`--markdown`。
     - 严格拦截：缺 `--yes` 的 `--apply`、离线模式下的 `--outdated`/`--apply`、`--json` 与 `--markdown` 冲突、未知选项、多余位置参数与非法 `--eco`。
     - 编写至少 6 项单元测试覆盖参数解析与边界安全门禁。
   - 在 `src/cli.rs` 挂载 `#[path = "cli_toolchain.rs"] mod cli_toolchain;` 与 `"toolchain"` 路由，并在 `help_text_switches_between_locales_and_lists_core_commands` 单测中加入 `"appcycle toolchain"`（保持 `src/cli.rs <= 730` 行）。
   - 在 `src/i18n/cli.rs` 补齐中英文 `appcycle toolchain` 帮助说明（保持 `src/i18n/cli.rs <= 740` 行）。
3. **验证与护栏**：
   - 运行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core toolchain`、`cargo test --locked --bin appcycle cli` 与 `./scripts/verify_guards.sh`。
   - 核验全部修改与新建文件 `<= 800` 行，生产代码零 `.unwrap()`/`.expect()`/`panic!()`。
