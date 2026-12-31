# 软件更新中心待更新报告导出与开发工具链批量升级

## 1. 背景与目标
当前「软件更新」页面（`src/views/updates_page.rs` 与 `src/views/updates_actions.rs`）已支持扫描 Homebrew、Mac App Store、Sparkle 与 10 类开发工具链更新，但存在两项明显体验短板：
1. 顶部「全部更新」仅支持批量升级 Homebrew 项，**无法一键批量升级开发工具链（Toolchain）**，也无法一键复制全部待更新工具链的终端升级命令；
2. 缺乏「导出待更新清单（Markdown / JSON）」能力，用户在批量升级前或团队环境同步时无法快速留档待升级软件与版本差异。

本规格新增独立核心模块 `crates/appcycle-core/src/updates_report.rs`，并在更新页面与操作层补齐端到端闭环。

## 2. 功能规格

### 2.1 核心更新报告与工具链命令模块 (`crates/appcycle-core/src/updates_report.rs`, `crates/appcycle-core/src/lib.rs`)
- 在 `crates/appcycle-core/src/lib.rs` 导出 `pub mod updates_report;`。
- `pub fn format_updates_markdown(items: &[UpdateItem], loc: Locale) -> String`：
  - 按 `UpdateSource`（Homebrew / App Store / Sparkle / 开发工具链）分组统计并输出 Markdown 表格（名称 / 来源 / 当前版本 → 目标版本 / 更新说明）；空列表输出双语“全部已最新”摘要。
- `pub fn export_updates_json(items: &[UpdateItem]) -> Result<PathBuf, String>`：
  - 构造带 `generated_at`、`total_count` 与 `items` 的结构化导出对象，原子写入 `~/Downloads/AppCycle-Updates-<YYYYMMDD-HHMMSS>.json`（Unix 权限 `0o600`）。
- `pub fn build_toolchain_upgrade_commands(items: &[UpdateItem]) -> Vec<String>` 与 `pub fn format_toolchain_upgrade_script(items: &[UpdateItem]) -> Option<String>`：
  - 仅筛选 `UpdateSource::Toolchain` 条目，根据 `package_name`（复用 `toolchain` 的安全标识符校验规则，拒绝包含 shell 元字符的非法输入）映射为对应的安全终端升级命令（如 `rustup update`、`uv self update`、`npm install -g <pkg>`、`brew upgrade <pkg>` 或回退 `item.notes` 中已校验命令）；
  - 去重后按行拼接返回可直接复制到终端执行的多行脚本；无可用命令时返回 `None`。
- 在 `#[cfg(test)]` 中覆盖上述全部核心与边界逻辑。

### 2.2 更新操作与批量工具链升级 (`src/views/updates_actions.rs`)
- 新增 `copy_updates_markdown_action(&mut self, cx: &mut Context<Self>)`：将当前可见待更新列表（`self.visible_updates()`）渲染为 Markdown 复制到剪贴板并弹 Toast。
- 新增 `export_updates_json_action(&mut self, cx: &mut Context<Self>)`：在后台线程原子导出 JSON 至 Downloads 并弹 Toast 提示路径。
- 新增 `copy_toolchain_commands_action(&mut self, cx: &mut Context<Self>)`：调用 `format_toolchain_upgrade_script` 复制全部待更新工具链升级命令到剪贴板并弹 Toast。
- 新增 `start_batch_toolchain_upgrade(&mut self, cx: &mut Context<Self>)`：
  - 复用 `self.upgrading_all` 防重入锁与 `self.batch_upgrade_progress` 进度横幅（**无需修改 `app_view.rs`**）；
  - 依次串行调用 `appcycle_core::toolchain::upgrade_toolchain_item` 升级所有可见 `UpdateSource::Toolchain` 条目，实时更新进度比与当前包名；
  - 完成后剔除已成功升级项、保存快照缓存、记录 `HistoryKind::Update` 操作历史、同步托盘状态并弹汇总 Toast（含成功/失败计数）。

### 2.3 UI 与双语接入 (`src/views/updates_page.rs`, `src/i18n/updates.rs`)
- 顶部操作栏新增紧凑的「复制清单 / Copy MD」与「导出 JSON / Export JSON」按钮（当 `visible_all.is_empty()` 时禁用）。
- 当存在待更新工具链（`toolchain_count > 0`）且当前在「全部」或「开发工具链」筛选下时，在工具链横幅或筛选栏右侧提供「复制工具链命令 / Copy Commands」与「一键升级工具链 (N) / Upgrade Toolchain (N)」按钮（离线或正在批量升级时禁用）。
- 中英双语文案统一收口在 `src/i18n/updates.rs`（严格 ≤ 800 行）。

## 3. 安全与质量红线
- 生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- 工具链命令拼接严格校验标识符字符集，防止命令注入。
- 所有修改与新增的 Rust 文件严格 ≤ 800 行。

## 4. 验证标准
- 单元测试覆盖：`format_updates_markdown`（分组、中英文、空列表）、`export_updates_json`、`build_toolchain_upgrade_commands`（合法包名、去重、非法字符拦截）。
- 运行 `./scripts/check.sh` 与 `./scripts/verify_guards.sh` 全绿。
- Zero-Hijack 视觉验收：`--nav updates`（中英文深浅色模式）核验顶部操作栏与工具链操作按钮无截断或溢出。
