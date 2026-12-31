# 无头 CLI Homebrew 深度运维与健康诊断升级 (`appcycle brew`)

## 1. 背景与痛点
当前 `appcycle brew` 子命令仅支持最基础的 `inventory`、`autoremove` 与 `cleanup`（且仅支持 `--json`），而 `crates/appcycle-core/src/brew_manage/` 已沉淀了原生 `brew doctor` 结构化健康诊断、`services` 后台服务清单、`pin_info` 包元数据/Caveats 深度检视、`tap_cleanup` 缓存清理干跑预演与 `generate_brewfile` 导出能力。终端极客与 CI/自动化脚本无法在无头模式下直接复用这些高价值能力，且 `src/i18n/cli.rs` 的帮助文本尚未同步记录 `appcycle apps` 与扩展后的 `appcycle brew` 用法。

## 2. 目标与范围
1. **核心层报告渲染 (`crates/appcycle-core/src/brew_manage/report.rs`)**：
   - 新增独立子模块 `brew_manage::report`（通过 `brew_manage.rs` 导出，不修改 `lib.rs`），提供纯函数：
     - `format_brew_inventory_markdown(inv: &BrewInventory, loc: Locale) -> String`
     - `format_brew_services_markdown(services: &[BrewServiceEntry], filter_label: Option<&str>, loc: Locale) -> String`
     - `format_brew_cleanup_preview_markdown(preview: &BrewCleanupPreview, loc: Locale) -> String`
   - 所有文本单元格均经过 `sanitize_terminal_text` 与 `fs_utils::escape_markdown_cell` 安全清洗，严禁控制字符或 Markdown 表格注入。
2. **CLI 独立模块 (`src/cli_brew.rs`)**：
   - 将 `src/cli.rs` 中原有 `"brew"` 内联分支抽取至 `src/cli_brew.rs`（`pub(crate) fn run_cli_brew(rest: &[String], as_json: bool) -> ExitCode`），保持 `src/cli.rs` 精简（≤ 700 行）。
   - 支持以下子命令与选项（严格通过 `validate_flags` 校验，拦截未知选项、互斥选项与多余位置参数）：
     - `appcycle brew [inventory] [--json | --markdown]`：盘点 Leaves / AutoDeps / Casks / Pinned / Taps / Services / 缓存占用。
     - `appcycle brew doctor [--strict] [--json | --markdown]`：执行 `brew_manage::doctor::run_brew_doctor`，结构化输出健康告警与修复建议；启用 `--strict` 且 `!report.healthy` 时返回非零退出码。
     - `appcycle brew services [--running | --stopped] [--json | --markdown]`：盘点 Homebrew 后台服务，支持按运行态筛选（`--running` 与 `--stopped` 互斥报错）。
     - `appcycle brew info <pkg> [--json | --markdown]`：使用 `is_valid_brew_package_name` 校验包名，调用 `inspect_brew_package_info` 输出元数据、依赖、Pin 状态与 Caveats（支持 Markdown 复用于 `format_brew_package_info_markdown`）。
     - `appcycle brew cleanup [--dry-run] [--json | --markdown]`：新增 `--dry-run` 干跑模式调用 `preview_brew_cleanup`，零副作用预览待清理路径与预计释放提示；非 `--dry-run` 保持原有 `run_brew_cleanup` 行为（且不支持 `--markdown` 时明确报错）。
     - `appcycle brew autoremove [--json]`：保持兼容。
     - `appcycle brew brewfile`：调用 `inspect_brew_inventory` + `generate_brewfile` 直接向 stdout 输出标准 Brewfile 文本，方便 `appcycle brew brewfile > Brewfile`。
3. **CLI 帮助文案对齐 (`src/i18n/cli.rs`)**：
   - 在 `help_text` 中更新 `appcycle brew` 用法说明，并同步补齐已交付但未录入帮助文本的 `appcycle apps` 用法说明（严格控制 `src/i18n/cli.rs` ≤ 795 行）。

## 3. 非目标与安全红线
- 不触碰 `crates/appcycle-core/src/lib.rs` 及任何 GUI 视图文件。
- 单元测试不得调用真实 `brew cleanup` / `brew autoremove` 产生宿主副作用；所有参数解析、互斥校验、包名防注入校验、服务过滤与 Markdown 渲染均以纯函数单元测试验证。
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()`，单文件严格 ≤ 800 行，零新增外部 crate。

## 4. 验收标准
- `crates/appcycle-core/src/brew_manage/report.rs` 单元测试覆盖中英文 inventory / services / cleanup preview Markdown 渲染与特殊字符转义。
- `src/cli_brew.rs` 单元测试覆盖子命令解析、互斥参数拦截（`--json` + `--markdown`、`--running` + `--stopped`）、非法包名拒绝、`--strict` 退出码策略与服务筛选逻辑。
- `src/cli.rs` 既有测试与新增帮助文本校验全绿；`./scripts/verify_guards.sh` 与 workspace clippy/test 全绿。
