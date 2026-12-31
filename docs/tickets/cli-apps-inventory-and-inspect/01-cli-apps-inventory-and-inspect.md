# Ticket 01: 无头 CLI 应用资产盘点与深度检视子命令 (`appcycle apps`)

## 目标
基于 [Spec](../../specs/cli-apps-inventory-and-inspect.md)，新增无头 CLI 子命令 `appcycle apps` 与 `appcycle apps inspect <target>`，补齐应用资产命令行筛选、包体解剖、协议能力与安全画像的自动化管道输出闭环。

## 仅允许修改/新建的文件（owned_paths）
- 新建 `crates/appcycle-core/src/scanner/cli_query.rs`
- 修改 `crates/appcycle-core/src/scanner.rs`（仅加 `pub mod cli_query;`）
- 新建 `src/cli_apps.rs`
- 修改 `src/cli.rs`（仅加 `#[path = "cli_apps.rs"] mod cli_apps;` 与 `"apps"` 路由分支）
- 规格与工单文档：`docs/specs/cli-apps-inventory-and-inspect.md`、`docs/tickets/cli-apps-inventory-and-inspect/01-cli-apps-inventory-and-inspect.md`

## 实施步骤
1. **核心层 (`crates/appcycle-core/src/scanner/cli_query.rs`)**：
   - 实现 `AppArchFilter`、`AppListSort`、`AppListQuery`、`query_apps`、`resolve_app_target`；
   - 实现 `AppDeepInspectPayload`、`build_app_deep_inspect`（聚合 `analyze_app_bundle`、`inspect_app_capabilities` 及按需 `inspect_app_security_profile`）、`format_app_deep_inspect_markdown` 与 `format_apps_inventory_csv`；
   - 在 `scanner.rs` 挂载 `pub mod cli_query;` 并编写全面核心单元测试。
2. **CLI 层 (`src/cli_apps.rs` + `src/cli.rs`)**：
   - 在 `src/cli_apps.rs` 实现参数解析、互斥格式校验（`--json` / `--markdown` / `--csv`）、列表模式与 `inspect <target>` 子模式，内置 `pick_for` 双语文案（不触碰 `src/i18n/cli.rs`）；
   - 在 `src/cli.rs` 接入 `"apps"` 分支；
   - 为参数解析、互斥校验与错误分支编写单元测试。
3. **验证与门禁**：
   - 运行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace` 与 `./scripts/verify_guards.sh`；
   - 确认所有文件严格 ≤ 800 行且生产代码零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。