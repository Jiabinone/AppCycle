# Ticket 01: 软件更新中心本机开发工具链全景盘点抽屉与环境诊断导出

## 目标
基于 [Spec](../../specs/updates-toolchain-inventory-drawer.md)，在「软件更新 -> 工具链」横幅下提供可展开的交互式本机工具链盘点抽屉，支持按生态筛选、待更新高亮联动、一键复制 Markdown 诊断单与 0o600 原子 JSON 导出。

## 仅允许修改/新建的文件（owned_paths）
- 新建 `crates/appcycle-core/src/toolchain/inventory_view.rs`
- 修改 `crates/appcycle-core/src/toolchain.rs`（仅加 `pub mod inventory_view;` 与 `pub use` 重导出）
- 新建 `src/views/updates_page/toolchain_drawer.rs`
- 修改 `src/views/updates_banners.rs`（挂载 `toolchain_drawer` 并在 `render_toolchain_overview_banner` 接入展开开关、可点击生态胶囊与抽屉渲染）
- 规格与工单文档：`docs/specs/updates-toolchain-inventory-drawer.md`、`docs/tickets/updates-toolchain-inventory-drawer/01-updates-toolchain-inventory-drawer.md`

## 实施步骤
1. **核心层 (`crates/appcycle-core/src/toolchain/inventory_view.rs`)**：
   - 定义 `ToolchainPackageEntry`；
   - 实现 `build_toolchain_package_entries`、`inspect_toolchain_packages`（复用 `crate::toolchain_probe::collect_all_installed_tools()`）、`filter_toolchain_package_entries`、`format_toolchain_packages_markdown`、`export_toolchain_inventory_json_to_downloads`（0o600 原子写入 + `unique_export_path`）；
   - 在 `toolchain.rs` 导出上述接口并补充全面单元测试。
2. **UI 层 (`src/views/updates_page/toolchain_drawer.rs` + `src/views/updates_banners.rs`)**：
   - 在 `toolchain_drawer.rs` 用 `thread_local!` 维护展开态、异步探测态与筛选态，实现后台异步加载 `trigger_load_toolchain_packages`、Markdown 复制与 JSON 导出动作及紧凑滚动列表渲染；
   - 在 `updates_banners.rs` 将生态徽章升级为可点击筛选胶囊，并在卡片底部按展开态挂载 `self.render_toolchain_inventory_drawer(cx)`。
3. **验证与门禁**：
   - 运行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace` 与 `./scripts/verify_guards.sh`；
   - 确认所有文件严格 ≤ 800 行且生产代码零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。