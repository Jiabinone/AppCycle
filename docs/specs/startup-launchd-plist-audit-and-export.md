# launchd 自启动升级：plist 启动参数/触发规则解析复制与全量自启动审计报告导出

## 1. 背景与痛点
macOS 重度用户与开发者在排查开机慢、后台常驻进程复活或残留守护进程时，高频面临两大痛点：
1. **查看 `.plist` 启动细节成本极高**：很多第三方软件的 LaunchAgent / LaunchDaemon `.plist` 采用 Apple Binary Plist 格式，在 Finder 中打开或用文本编辑器查看直接乱码；用户无法一眼看清真实的 `ProgramArguments` 完整命令行、`RunAtLoad`、`KeepAlive`、`StartInterval` 以及标准输出/错误日志路径。
2. **缺少可归档的 launchd 自启动审计报告**：在排查完异常自启动项（如 `目标已失效 / Missing Binary` 或系统级 `LaunchDaemons`）后，无法一键复制或导出当前筛选视图的 Markdown 审计清单用于运维记录、安全复核或协作排查。

## 2. 目标与范围
### 2.1 核心领域层（`crates/appcycle-core/src/startup.rs` 声明 `pub mod audit;` + `crates/appcycle-core/src/startup/audit.rs`）
- **纯 Rust plist 解析与排障卡片生成**（复用现有 `plist` crate 与 `crate::plist_safe`，零新增依赖、不调用外部 `plutil`）：
  - 定义 `StartupPlistInspection`：
    - `label: String`
    - `path: String`
    - `command_line: Option<String>`（优先拼接 `ProgramArguments`，回退 `Program`）
    - `run_at_load: Option<bool>`
    - `keep_alive: Option<String>`（支持布尔值与字典型 KeepAlive 摘要）
    - `start_interval_secs: Option<u64>`
    - `working_directory: Option<String>`
    - `stdout_path: Option<String>`
    - `stderr_path: Option<String>`
    - `xml_excerpt: String`（通过 `plist::Value::to_writer_xml` 将 XML/Binary plist 统一格式化为可读 XML，超长时安全截断并标注）
  - 提供 `inspect_startup_plist(path: &Path) -> Result<StartupPlistInspection, String>`：
    - 校验目标文件为非符号链接常规文件且大小受限（复用 `plist_safe` 思路，防止超大文件/软链读取）；
    - 对非法/损坏 plist 返回清晰的本地化错误。
  - 提供 `format_startup_plist_summary(item: &StartupItem, info: &StartupPlistInspection, loc: Locale) -> String`：生成结构化 Markdown 排障卡片（状态、Scope、命令、触发条件、日志路径与 XML 片段）。
- **launchd 审计报告生成与安全原子导出**：
  - `format_startup_audit_markdown(items: &[&StartupItem], filter_label: &str, loc: Locale) -> String`：包含总览统计（总数、已启用、运行中、目标已失效、用户级/系统级数量）及逐条 Markdown 表格（名称/Label、作用域、状态、PID、路径与描述，转义 `|` 与换行）。
  - `export_startup_audit_markdown_to_dir` / `export_startup_audit_markdown_to_downloads`：使用 `write_file_atomic_nofollow` 原子写入 `~/Downloads/AppCycle-Startup-<YYYYMMDD-HHMMSS>.md`（`0o600` 权限、拒绝符号链接目录/目标文件）。

### 2.2 桌面端 UI 与 i18n（`src/views/startup_page.rs`、`src/views/startup_page/audit_actions.rs`、`src/i18n/startup.rs`、`src/i18n/startup/audit.rs`）
- **单条 launchd 卡片行尾新增「复制配置 / Copy Plist」按钮**：
  - 后台线程执行 `inspect_startup_plist` 并格式化排障卡片，复制到剪贴板并弹出成功/失败 Toast（展示解析到的启动命令摘要或错误原因）。
- **launchd 页头新增「复制报告 / Copy MD」与「导出 Markdown / Export MD」按钮**（与「刷新状态」并排放在页头右侧，由 `src/views/startup_page/audit_actions.rs` 封装渲染与动作逻辑，反而减轻 `startup_page.rs` 体积，确保所有文件严格 ≤ 800 行）。
- **双语 i18n 拆分**：在 `src/i18n/startup.rs`（当前 764 行）仅加 1 行 `pub mod audit;`，所有新增中英双语文案写在 `src/i18n/startup/audit.rs`。

## 3. 非目标与安全红线
- 不修改 `crates/appcycle-core/src/lib.rs`、`src/app_view.rs`、`src/views/roadmap_state.rs`、`src/views/mod.rs`、`src/i18n/mod.rs`、`Cargo.toml`。
- 零新增外部 crate；生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- 严格遵守单文件 ≤ 800 行红线（特别关注 `startup.rs`、`startup_page.rs`、`src/i18n/startup.rs`）。

## 4. 验收标准
1. 单元测试覆盖：XML plist 与 Binary plist 均能正确解析 `ProgramArguments`/`RunAtLoad`/`KeepAlive`/`StartInterval`/日志路径与可读 XML；拒绝符号链接与不存在路径；Markdown 审计报告中英文渲染与符号链接防劫持落盘测试通过。
2. `./scripts/check.sh` 与 `./scripts/verify_guards.sh` 全绿。
3. `--nav startup` 下中英文深浅色模式头部按钮与行尾按钮排版整洁无换行错位或截断。
