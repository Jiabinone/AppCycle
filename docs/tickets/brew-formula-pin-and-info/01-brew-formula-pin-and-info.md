# Ticket: brew-formula-pin-and-info-01

## 目标
为 Homebrew 控制台（`Discover -> Homebrew 控制台`）补齐 Formula 版本锁定（`brew list --pinned` / `brew pin` / `brew unpin`）与 Formula/Cask 元数据及 Caveats 深度检视器（`brew info --json=v2`），完整闭环 Core、UI、双语 i18n 与单元测试。

## 规格引用
- `docs/specs/brew-formula-pin-and-info.md`

## 允许修改的文件（owned_paths）
- `crates/appcycle-core/src/brew_manage.rs`
- `crates/appcycle-core/src/brew_manage/pin_info.rs`（新建）
- `src/views/brew_hub_view.rs`
- `src/views/brew_hub_view/pin_info.rs`（新建）
- `docs/specs/brew-formula-pin-and-info.md`
- `docs/tickets/brew-formula-pin-and-info/01-brew-formula-pin-and-info.md`

> 严禁修改 `src/views/mod.rs`、`src/views/roadmap_state.rs`、`src/views/brew_hub_extra.rs`、`src/cli.rs` 或其他非 owned_paths 文件。

## 实施步骤
1. **Core 层实现 (`crates/appcycle-core/src/brew_manage/pin_info.rs`)**
   - 定义 `BrewPackageInfo` 及 `parse_pinned_formulas`、`pin_brew_formula`、`unpin_brew_formula`、`parse_brew_info_v2_json`、`inspect_brew_package_info`、`format_brew_package_info_markdown`。
   - 所有命令执行前强制 `is_valid_brew_package_name(name)` 校验；输出日志通过 `append_console_log` / `append_console_block` 写入内置控制台。
   - 编写单元测试覆盖 Formula/Cask JSON 解析、pinned 解析、Markdown 格式化与错误路径。
2. **Core 层最小接线 (`crates/appcycle-core/src/brew_manage.rs`)**
   - 引入 `#[path = "brew_manage/pin_info.rs"] pub mod pin_info;` 并 `pub use` 核心符号。
   - 为 `BrewInventory` 添加 `#[serde(default)] pub pinned_formulas: Vec<String>` 并在 `inspect_brew_inventory()` 并发读取 `brew list --pinned`。
   - 确保 `brew_manage.rs` 保持 `<= 760` 行。
3. **UI 子模块 (`src/views/brew_hub_view/pin_info.rs`)**
   - 用 `thread_local! RefCell` 管理 `pinned_only`、`inspected_info`、`inspecting_pkg`。
   - 实现 `trigger_brew_toggle_pin`、`trigger_brew_inspect_info`、`render_brew_pinned_filter_pill`、`render_brew_info_inspector_card`、`render_brew_pkg_pin_badge`、`render_brew_pkg_extra_buttons`（Leaves/AutoDeps 显示「详情 / Info」+「锁定 / Pin / 解锁 / Unpin」，Casks 显示「详情 / Info」）。
   - 严格校验 `https://` / `http://` 安全主页链接后再调用 `open`，并附单元测试。
4. **UI 最小接线 (`src/views/brew_hub_view.rs`)**
   - 声明 `#[path = "brew_hub_view/pin_info.rs"] mod pin_info;`。
   - 接入 `pinned_only` 过滤、筛选栏胶囊、列表顶部详情检视卡片与行尾按钮；注意 `brew_hub_view.rs` 原为 783 行，可将 `AutoDeps` 或 `render_removable` 的行尾按钮组合抽取进 `pin_info.rs` 以确保 `brew_hub_view.rs` 严格 `<= 790` 行。
5. **验收门禁**
   - 执行 `./scripts/verify_guards.sh`
   - 执行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`
   - 执行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
   - 执行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core brew_manage`
   - 执行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle`
