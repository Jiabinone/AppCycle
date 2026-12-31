# Brew Hub Formula Pin/Unpin & Package Info Inspector

## 1. 背景与用户痛点
macOS 开发者高频依赖 Homebrew 管理运行时与基础组件（如 `postgresql@16`、`node`、`python@3.12`、`cmake`）。当前 AppCycle 的 Homebrew 控制台（`Discover -> Homebrew 控制台`）已支持 Leaves / AutoDeps / Casks / Services / Taps、Brewfile 导出与反向依赖查询，但缺少两项高频运维能力：
1. **版本锁定治理盲区**：用户无法直观看到哪些 Formula 已被 `brew pin` 锁定、也无法一键执行 `brew pin` / `brew unpin`，容易在批量升级时意外破坏本地开发环境；
2. **包详情与 Caveats 盲区**：卸载或排查依赖前无法在不切终端的前提下查看某 Formula/Cask 的已装版本、许可证、官方主页、直接依赖以及关键 `caveats`（环境变量配置或服务启动提示）。

## 2. 目标与范围
### 2.1 Core 层（`crates/appcycle-core/src/brew_manage/`）
- 在 `crates/appcycle-core/src/brew_manage/pin_info.rs` 新增：
  - `BrewPackageInfo` 结构体：`name`、`full_name`、`is_cask`、`version`、`installed_versions: Vec<String>`、`pinned: bool`、`desc: Option<String>`、`homepage: Option<String>`、`license: Option<String>`、`tap: Option<String>`、`dependencies: Vec<String>`、`caveats: Option<String>`、`deprecated: bool`、`disabled: bool`。
  - `parse_pinned_formulas(output: &str) -> Vec<String>`：解析 `brew list --pinned` 输出，按 `is_valid_brew_package_name` 校验、去重并字典序排序。
  - `pin_brew_formula(name: &str) -> Result<String, String>` 与 `unpin_brew_formula(name: &str) -> Result<String, String>`：严格校验包名，在 `HOMEBREW_NO_AUTO_UPDATE=1`、`NO_COLOR=1` 下执行 `brew pin <name>` / `brew unpin <name>`，并将输出写入 `console_log`。
  - `parse_brew_info_v2_json(raw: &str, is_cask: bool) -> Result<BrewPackageInfo, String>`：使用已有 `serde_json::Value` 解析 `brew info --json=v2` 输出的 `formulae[0]` 或 `casks[0]`（零 `.unwrap()`/`.expect()`/`panic!()`，兼容缺失字段）。
  - `inspect_brew_package_info(name: &str, is_cask: bool) -> Result<BrewPackageInfo, String>`：校验包名后调用 `brew info --json=v2 --formula/--cask <name>` 并解析。
  - `format_brew_package_info_markdown(info: &BrewPackageInfo, loc: Locale) -> String`：输出结构化双语 Markdown 详情（含版本、锁定状态、许可证、Tap、主页、依赖列表与 Caveats 代码块），过滤控制字符防止剪贴板/终端注入。
- 在 `crates/appcycle-core/src/brew_manage.rs`：
  - 声明 `#[path = "brew_manage/pin_info.rs"] pub mod pin_info;` 并重导出核心类型与函数；
  - 为 `BrewInventory` 新增 `#[serde(default)] pub pinned_formulas: Vec<String>`，在 `inspect_brew_inventory()` 的 `std::thread::scope` 中并发执行 `brew list --pinned` 填充（命令失败时安全回退空 Vec，不阻塞整体扫描）。

### 2.2 UI 层（`src/views/brew_hub_view/`）
- 在 `src/views/brew_hub_view/pin_info.rs` 实现（使用 `thread_local! RefCell` 维护 `pinned_only: bool`、`inspected_info: Option<BrewPackageInfo>`、`inspecting_pkg: Option<String>`，**不改动** `src/views/roadmap_state.rs` 或 `src/views/mod.rs`）：
  - **已锁定标识与快筛**：
    - 当 `inv.pinned_formulas` 非空且处于 `Leaves` / `AutoDeps` 视图时，在筛选栏显示「仅看已锁定 (N) / Pinned Only (N)」切换胶囊；
    - 每一条被锁定的 Formula 行显示琥珀色「已锁定 / Pinned」徽章。
  - **行尾操作**：
    - Leaves 与 AutoDeps 行提供紧凑「锁定 / Pin」（或已锁定时显示「解锁 / Unpin」）按钮与「详情 / Info」按钮；
    - Casks 行提供紧凑「详情 / Info」按钮（Cask 不支持 `brew pin`，不展示锁定按钮）。
  - **内联包详情检视卡片**：
    - 点击「详情 / Info」异步拉取 `inspect_brew_package_info`，在列表顶部展示可关闭的详情卡片：展示名称、版本/已装版本徽章、已锁定/已弃用标签、描述、Tap、许可证、直接依赖胶囊（最多 12 枚并附 `+N` 折叠提示）、琥珀色 Caveats 提示区（如有），以及「打开主页 / Homepage」（仅允许 `https://` 或 `http://` 且无空白/控制字符的安全 URL）、「复制详情 / Copy Info」（Markdown 写入剪贴板）与「关闭 / Close」按钮。
  - **历史记录与反馈**：
    - Pin / Unpin 成功后写入 `HistoryKind::Config`，弹出双语 Toast，并自动 `refresh_brew_hub(cx)` 同步最新锁定状态。
- `src/views/brew_hub_view.rs` 当前 783 行，**严禁突破 800 行**：将行尾按钮与筛选判断委托给 `brew_hub_view/pin_info.rs`，确保 `brew_hub_view.rs` 改动后总行数 `<= 790` 行。

## 3. 安全与技术红线
- 生产代码零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`，所有 `.rs` 文件 `<= 800` 行；
- 零新增外部 crate；
- 所有传递给 `brew` 的包名必须通过 `is_valid_brew_package_name` 校验（拒绝 `-` 开头参数注入、路径穿越与非法字符）；
- 「打开主页」严格校验 URL 前缀为 `https://` 或 `http://` 且不含控制字符与空白，通过 `open` 启动；
- 中英文（`zh-Hans` / `en`）及深浅色主题完整对齐，按钮全部 `whitespace_nowrap()` 防窄窗折行变形。

## 4. 验证标准
- `crates/appcycle-core/src/brew_manage/pin_info.rs` 单元测试覆盖：`parse_pinned_formulas`（多行/重复/非法包名过滤）、`parse_brew_info_v2_json`（Formula 正常/带 caveats/pinned/deprecated、Cask 正常、空数组/非法 JSON 报错）、`format_brew_package_info_markdown`（中英文输出与控制字符净化）；
- `src/views/brew_hub_view/pin_info.rs` 单元测试覆盖：`is_safe_homepage_url` 安全校验与 `pinned_only` 过滤辅助函数；
- `./scripts/verify_guards.sh`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core brew_manage`、`cargo test --locked --bin appcycle` 全绿。
