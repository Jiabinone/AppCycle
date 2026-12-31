# 系统扩展中心「未匹配宿主（孤儿扩展）治理」与安全审计报告导出

## 1. 背景与痛点
- AppCycle 的「启动项 -> 系统扩展」已可扫描 System Extensions、App Plugins、浏览器扩展、输入法及 QuickLook/Spotlight 插件，并在核心层通过 `mark_orphan_extensions` 标记 `orphan_residual = true`（未匹配宿主）。
- 然而当前界面存在两大高频体验断层：
  1. 即使已识别出未匹配宿主的孤儿扩展，用户无法一键筛选出全部孤儿扩展，只能在上百条插件中逐条肉眼翻找；
  2. 在排查 Finder/Spotlight 卡顿、合规安全审计或换机盘点第三方插件时，缺少一键复制 Markdown 扩展清单与导出 JSON 审计报告的能力。

## 2. 目标与范围
### 2.1 核心领域层 (`crates/appcycle-core/src/extensions_clean/report.rs`)
- 通过 `crates/appcycle-core/src/extensions_clean.rs`（当前 393 行）声明 `#[path = "extensions_clean/report.rs"] mod report;` 并 `pub use`，严禁修改 `extensions.rs` 与 `lib.rs`。
- 定义 `ExtensionsAuditSummary`（`Serialize`）：统计总数、按 `ExtensionKind` 分类计数、活跃/启用数、已禁用数、未匹配宿主（`orphan_residual`）数量与可移除数量。
- 提供纯函数与安全导出：
  - `summarize_extensions(items: &[ExtensionItem]) -> ExtensionsAuditSummary`
  - `matches_extension_query(item: &ExtensionItem, query: &str) -> bool`
    - 向下兼容现有名称 / ID / 宿主 / 路径模糊子串匹配；
    - 新增极客语义筛选前缀：`orphan:` / `孤儿:`（仅匹配 `orphan_residual`）、`system:`（仅匹配 `SystemExtension`）、`removable:`（仅匹配 `is_removable()`），支持前缀后继续追加关键词（如 `orphan:ql`）。
  - `format_extensions_markdown(items: &[ExtensionItem], locale: Locale) -> String`
    - 生成中英双语 Markdown 审计报告：顶部汇总统计（总数、系统扩展、浏览器扩展、孤儿扩展）+ 优先置顶的「未匹配宿主（孤儿扩展）」警示区块 + 完整扩展表格（名称、类型、状态、宿主、Identifier，含 Markdown 管道符与控制字符清洗）。
  - `export_extensions_json_to_downloads(items: &[ExtensionItem]) -> Result<PathBuf, String>`（及可测的 `export_extensions_json_to_dir`）
    - 原子写入 `~/Downloads/AppCycle-Extensions-<YYYYMMDD-HHMMSS>.json`，权限 `0o600`，使用 `write_file_atomic_nofollow`。

### 2.2 桌面端 UI (`src/views/extensions_view.rs` & `src/views/extensions_view/report_actions.rs`)
- 严禁触碰 `src/views/roadmap_state.rs` 与 `src/i18n/startup.rs`（避免与在途票冲突）；新增双语 UI 文案统一内置于 `src/views/extensions_view/report_actions.rs`（使用 `pick_for(loc, ...)`）。
- 在 `src/views/extensions_view.rs` 引入 `#[path = "extensions_view/report_actions.rs"] mod report_actions;`：
  - 复用 `matches_extension_query` 替换原有内联子串过滤逻辑（保持代码更精简，确保 `extensions_view.rs` ≤ 770 行）。
  - 当存在未匹配宿主扩展（`orphan_count > 0`）时，在类型筛选胶囊行末增加一枚高亮警示胶囊 **「仅看未匹配宿主 (N) / Orphan Only (N)」**：点击时在搜索框中切换 `orphan:` 与空字符串（零新增 `roadmap_state` 字段！）。
  - 在工具栏右侧新增两枚紧凑按钮（`whitespace_nowrap`）：
    - **复制清单 / Copy MD**：复制当前筛选范围或全量扩展的 Markdown 审计报告到剪贴板并弹 Toast；
    - **导出 JSON / Export JSON**：后台导出 JSON 审计报告至 Downloads，记录 `HistoryKind::Config` 操作历史并弹 Toast。

## 3. 安全与质量红线
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- 零新增外部 crate，所有文件严格 ≤ 800 行。
- 单元测试覆盖：`summarize_extensions`、`matches_extension_query`（普通子串 + `orphan:` / `orphan:<kw>` / `system:` / `removable:`）、`format_extensions_markdown` 中英文与特殊字符转义、以及 `export_extensions_json_to_dir` 原子写入与 `0o600` 权限验证。
