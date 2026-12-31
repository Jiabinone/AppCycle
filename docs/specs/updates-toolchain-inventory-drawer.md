# Spec: 软件更新中心升级 — 本机开发工具链全景盘点抽屉与环境诊断导出

## 1. 背景与痛点
1. AppCycle 核心层已具备 9 大开发生态工具链（npm / pnpm / bun / cargo / rustup / uv / pipx / go / gh）的本地探测能力，但在桌面端 `软件更新 -> 工具链` 视图中，`src/views/updates_banners.rs` 目前仅展示了静态生态计数徽章（如 `npm · 12`、`cargo · 8`）；
2. 开发者无法在桌面端直接展开查看本机已安装的全局工具包清单、当前版本与待更新状态，也无法按生态筛选或一键复制/导出本机开发工具链环境快照（用于新机环境核对、团队对齐或提交 issue 附带环境信息）。

## 2. 目标能力
### 2.1 核心领域层 (`crates/appcycle-core/src/toolchain/inventory_view.rs`)
在 `crates/appcycle-core/src/toolchain.rs` 仅新增模块挂载与重导出：
`pub mod inventory_view;`
`pub use inventory_view::{ToolchainPackageEntry, build_toolchain_package_entries, export_toolchain_inventory_json_to_downloads, filter_toolchain_package_entries, format_toolchain_packages_markdown, inspect_toolchain_packages};`

1. **数据结构**：
   - `ToolchainPackageEntry`（`Serialize, Deserialize, Clone, Debug, PartialEq, Eq`）：
     - `pub ecosystem: String`（如 `"npm"`, `"cargo"`, `"uv"`, `"go"`, `"gh"`）
     - `pub name: String`（工具包展示名）
     - `pub current_version: String`（已安装版本）
     - `pub upgrade_spec: String`（升级标识，如 `npm:typescript`）
     - `pub target_version: Option<String>`（若在当前 `updates` 中有可用更新则回填目标版本）
2. **核心函数**：
   - `build_toolchain_package_entries(raw: Vec<(String, String, String, String)>, updates: &[UpdateItem]) -> Vec<ToolchainPackageEntry>`：纯函数，将 `(ecosystem, name, current_version, upgrade_spec)` 与 `UpdateSource::Toolchain` 的待更新列表精准关联（优先匹配 `package_name == Some(upgrade_spec)`，其次按小写 `(ecosystem, name)` 匹配），按「有可用更新优先 → 生态字典序 → 包名字典序」稳定排序；
   - `inspect_toolchain_packages(updates: &[UpdateItem]) -> Vec<ToolchainPackageEntry>`：调用 `crate::toolchain_probe::collect_all_installed_tools()` 组装真实本机已安装工具链包清单；
   - `filter_toolchain_package_entries<'a>(entries: &'a [ToolchainPackageEntry], eco_filter: Option<&str>, only_updatable: bool) -> Vec<&'a ToolchainPackageEntry>`：按生态名称（大小写不敏感）与「仅看待更新」进行纯筛选；
   - `format_toolchain_packages_markdown(entries: &[ToolchainPackageEntry], eco_filter: Option<&str>, loc: Locale) -> String`：生成带统计摘要与 Markdown 表格（已转义 `|` 与换行）的双语环境诊断报告；
   - `export_toolchain_inventory_json_to_downloads(entries: &[ToolchainPackageEntry]) -> Result<PathBuf, String>`：通过 `fs_utils::unique_export_path` 与 0o600 原子写入导出 `~/Downloads/AppCycle-Toolchain-Inventory-<ts>.json`。

### 2.2 桌面端 UI (`src/views/updates_page/toolchain_drawer.rs` + `src/views/updates_banners.rs`)
- 在 `src/views/updates_banners.rs`（当前 247 行）挂载 `#[path = "updates_page/toolchain_drawer.rs"] mod toolchain_drawer;`，**完全不触碰已达 777 行的 `src/views/updates_page.rs`**，也不修改 `roadmap_state.rs` 或 `app_view.rs`；
- 在 `toolchain_drawer.rs` 使用模块内 `thread_local!` 管理状态（`expanded: bool`、`loading: bool`、`loaded: bool`、`entries: Vec<ToolchainPackageEntry>`、`selected_eco: Option<String>`、`only_updatable: bool`、`seq: u64`）；
- **交互体验**：
  - `render_toolchain_overview_banner` 右上角新增「展开清单 / Inspect」与展开后的操作按钮组（「刷新 / Refresh」、「复制 Markdown / Copy MD」、「导出 JSON / Export JSON」）；
  - 点击顶部生态徽章（如 `npm · 12`、`cargo · 8`）可直接自动展开抽屉并切换至对应生态筛选（再次点击或点「全部 / All」还原）；
  - 展开态渲染紧凑工具链盘点抽屉：支持「仅看待更新 / Updatable Only」切换胶囊、最高 240px 内部滚动列表展示每个包的名称、生态徽章、当前版本（若存在待更新则以 `accent` 徽章高亮 `→ vX.Y.Z`）；
  - 首次展开时在后台线程异步执行 `inspect_toolchain_packages(&self.updates)`，不阻塞主线程渲染。
- **中英文 i18n**：全部新增文案通过 `pick_for(loc, zh, en)` 双语对齐。

## 3. 安全与技术护栏
- 零新增外部 crate；生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- JSON 导出使用 0o600 权限与临时文件原子重命名，防符号链接与同秒覆盖。
- `crates/appcycle-core/src/toolchain.rs`（718 行）与 `src/views/updates_banners.rs`（247 行）改动克制，所有文件严格 ≤ 800 行。
- 严禁修改 `src/views/updates_page.rs`、`src/views/mod.rs`、`src/views/roadmap_state.rs`。

## 4. 验收标准
- 核心单测覆盖：`build_toolchain_package_entries` 更新状态精准匹配与稳定排序（待更新优先）、`filter_toolchain_package_entries` 生态大小写无关过滤与 `only_updatable` 组合筛选、`format_toolchain_packages_markdown` 表格转义与双语输出、空清单处理。
- `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace` 与 `./scripts/verify_guards.sh` 全绿。
- Zero-Hijack `--nav updates`（切至工具链视图）中英文与深浅色模式下，工具链横幅与展开抽屉布局整洁无截断。