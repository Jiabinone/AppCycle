# Homebrew 控制台原生 `brew doctor` 健康诊断面板与修复建议

## 1. 背景与痛点
macOS 开发者高频使用 Homebrew，但长期使用后极易出现未链接 Keg、失效符号链接、PATH 顺序冲突、Xcode CLT 过期、陈旧 Cellar 残留等环境隐患。当前 `Discover -> Homebrew 控制台` 已覆盖主动包管理、孤儿依赖清理、版本锁定、服务日志与 Brewfile 导出，但尚无原生 `brew doctor` 环境健康体检入口，用户仍需切回终端手动运行并人工从大段英文输出里提取修复命令。

## 2. 目标与范围
- **核心领域层 (`crates/appcycle-core/src/brew_manage/doctor.rs`)**：
  1. 在 `crates/appcycle-core/src/brew_manage.rs` 仅新增 `pub mod doctor;` 导出（保持 `brew_manage.rs <= 750` 行，不修改 `lib.rs`）。
  2. 定义结构化诊断模型：
     - `BrewDoctorCategory` 枚举：`UnlinkedKeg`、`BrokenSymlink`、`PathOrder`、`XcodeClt`、`StaleCacheOrDep`、`General`（附双语 `label(self, loc: Locale) -> &'static str`）。
     - `BrewDoctorWarning { pub category: BrewDoctorCategory, pub title: String, pub detail: String, pub suggested_cmd: Option<String> }`。
     - `BrewDoctorReport { pub healthy: bool, pub warnings: Vec<BrewDoctorWarning>, pub raw_output: String }`。
  3. 纯函数 `parse_brew_doctor_output(stdout: &str, stderr: &str, success: bool) -> BrewDoctorReport`：
     - 将 `brew doctor` 的合并输出按 `Warning:` 分段拆解为结构化告警列表；
     - 自动识别常见分类（如 `unlinked kegs` -> `UnlinkedKeg`、`broken symlinks` -> `BrokenSymlink`、`PATH` -> `PathOrder`、`Xcode` / `Command Line Tools` -> `XcodeClt`）；
     - 安全提取首条可复制修复命令 `suggested_cmd`（仅提取以 `brew `、`xcode-select ` 或 `sudo xcode-select ` 开头的建议命令行，去除前导空白与反引号，绝不自动执行）；
     - 当 `success && warnings.is_empty()` 或输出包含 `Your system is ready to brew.` 且无 `Warning:` 段时判定 `healthy = true`。
  4. 执行函数 `run_brew_doctor() -> Result<BrewDoctorReport, String>`：
     - 使用 `crate::homebrew::find_brew()` 定位绝对路径，调用 `brew doctor`（带合理超时或直接捕获 stdout/stderr，注意 `brew doctor` 有告警时退出码为 1，不应把退出码 1 视为执行失败，而是交由 `parse_brew_doctor_output` 解析为结构化报告），同时将简明摘要写入 `console_log`。
  5. 纯函数 `format_brew_doctor_markdown(report: &BrewDoctorReport, loc: Locale) -> String`：生成可读的 Markdown 诊断单（含健康结论、分类告警列表与建议修复命令）。
- **桌面 UI 层 (`src/views/brew_hub_view/doctor_ui.rs` + `src/views/brew_hub_view.rs`)**：
  1. 在 `src/views/brew_hub_view.rs` 仅挂载 `#[path = "brew_hub_view/doctor_ui.rs"] mod doctor_ui;` 并在顶部操作栏与列表上方插入 2 处极简调用（保持 `brew_hub_view.rs <= 795` 行，不修改 `roadmap_state.rs`）。
  2. 使用模块内 `OnceLock<Mutex<BrewDoctorUiState>>` 维护 `running: bool`、`expanded: bool`、`report: Option<BrewDoctorReport>`、`error: Option<String>`。
  3. 在 Brew Hub 顶部操作栏新增「环境诊断 / Brew Doctor」按钮（带 `whitespace_nowrap()`，运行中显示「诊断中… / Checking…」）。
  4. 诊断完成后自动展开紧凑的内联诊断卡片：
     - 健康态显示绿色徽标「环境健康 · Ready to brew / Healthy · Ready to brew」；
     - 告警态显示告警总数徽标、按条展示分类胶囊 + 标题 + 精简详情；若某条告警提取到 `suggested_cmd`，提供一键「复制命令 / Copy Cmd」按钮（仅复制至剪贴板，不自动执行高危系统命令）；
     - 卡片头部提供「复制报告 / Copy Report」与「收起 / Collapse」按钮，诊断完成写入 `HistoryKind::Config` 记录并 Toast 提示结果摘要。

## 3. 非目标与红线
- 零新增外部 crate；不触碰 `crates/appcycle-core/src/lib.rs`、`src/views/roadmap_state.rs`。
- 严禁自动静默执行 `brew doctor` 文本中提取的修复命令（只读展示 + 一键复制，由用户知情后在终端执行）。
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()`；所有文件严格 <= 800 行。
- 单元测试仅基于纯文本 fixture 测试解析、分类、命令提取与 Markdown 渲染，不依赖本机真实 `brew doctor` 输出。

## 4. 验收标准
1. 单元测试完整覆盖「健康输出」「多段 Warning 分割」「4+ 种分类识别」「安全命令提取（忽略非白名单普通文本）」「Markdown 双语渲染」。
2. `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、定向 `brew_manage` 单元测试与 `./scripts/verify_guards.sh` 全部通过。
3. 中英文与深浅色模式下，Brew Hub 顶部按钮与诊断展开卡片布局整洁、无溢出折行。
