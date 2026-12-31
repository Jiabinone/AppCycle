# 默认应用开发者类型扩展、一键批量设编辑器与方案导出规格说明

## 1. 背景与痛点
1. AppCycle「设置 → 默认应用」目前仅覆盖 10 个基础文件类型/协议，缺少 macOS 开发者日常高频编辑的 YAML、XML、CSV、Shell 脚本、HTML 与 SVG 图像等 UTI 槽位。
2. 当开发者安装或切换主力代码编辑器（如 VS Code、Cursor、Zed、Sublime Text）时，仍需对 Markdown、JSON、纯文本、源码、YAML、XML、Shell 等近十个类型逐条点击设置，操作繁琐。
3. 换机迁移或重装系统前，用户缺少一键导出当前 LaunchServices 默认打开方式方案（Markdown 摘要复制到剪贴板 / JSON 归档保存到 `~/Downloads`）的能力。

## 2. 目标与范围
- 扩展 `crates/appcycle-core/src/default_apps.rs`（严格 `<= 780` 行，零新增依赖）：
  - 在 `DEFAULT_SLOTS` 新增 6 个开发者/媒体高频 UTI：`yaml` (`public.yaml`)、`xml` (`public.xml`)、`csv` (`public.comma-separated-values-text`)、`shell` (`public.shell-script`)、`html` (`public.html`)、`svg` (`public.svg-image`)，并为其提供完整的中英文分类与显示名（使用 `pick_for`，避免触碰已有 729 行的 `i18n_core.rs`）；
  - 新增纯函数 `pub fn is_code_text_slot(slot_id: &str) -> bool` 与 `pub fn common_code_editor_candidates(slots: &[DefaultAppSlot]) -> Vec<(DefaultAppCandidate, usize)>`：聚合能处理 `>= 2` 个代码/文本类槽位的候选应用，按可覆盖槽位数降序、再按显示名升序排序（最多返回前 8 个）；
  - 新增 `#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)] pub struct BatchDefaultResult { pub updated: usize, pub skipped: usize, pub failed: Vec<(String, String)> }` 与 `pub fn batch_set_code_editor(slots: &[DefaultAppSlot], bundle_id: &str) -> BatchDefaultResult`：仅对 `is_code_text_slot` 且已注册 `bundle_id` 为候选处理器的槽位执行 `set_default_app_for_slot`；
  - 新增 `pub fn format_default_apps_markdown(slots: &[DefaultAppSlot], loc: Locale) -> String` 与 `pub fn export_default_apps_json_to_dir(slots: &[DefaultAppSlot], dir: &Path) -> Result<PathBuf, String>` / `pub fn export_default_apps_json(slots: &[DefaultAppSlot]) -> Result<PathBuf, String>`，使用 `write_file_atomic_nofollow(..., 0o600)` 导出到 `~/Downloads/AppCycle-DefaultApps-<YYYYMMDD-HHMMSS>.json`。
- 扩展 `src/views/default_apps_view.rs`（严格 `<= 720` 行）：
  - 顶部卡片右侧操作栏新增「复制方案 (MD)」与「导出 JSON」按钮（当 `slots` 非空时展示），分别调用 `copy_text_to_clipboard` 与 `export_default_apps_json` 并弹双语 Toast；
  - 当 `common_code_editor_candidates(&slots)` 非空时，在列表上方渲染紧凑的「一键统一代码与文本默认编辑器」卡片，展示候选编辑器快捷胶囊（附带可覆盖槽位数如 `Cursor (8)`）；点击后在后台执行 `batch_set_code_editor`，成功后写入 `HistoryKind::Config` 记录、弹双语汇总 Toast 并自动刷新列表。

## 3. 安全与技术约束
- 生产代码（`#[cfg(test)]` 之前）严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- JSON 导出必须使用 `crate::fs_utils::write_file_atomic_nofollow(..., 0o600)`，严禁裸写或跟随符号链接。
- 严禁修改 `crates/appcycle-core/src/lib.rs`、`crates/appcycle-core/src/i18n_core.rs`、`src/i18n/settings.rs`、`src/views/roadmap_state.rs` 等公共文件。

## 4. 测试与验收标准
- `crates/appcycle-core/src/default_apps.rs` 内置单元测试覆盖：
  - 新增 6 个槽位的中英文标签与分类解析；
  - `common_code_editor_candidates` 跨槽位计数、去重、阈值过滤（`< 2` 忽略）与排序；
  - `format_default_apps_markdown` 中英文表格渲染与空列表处理；
  - `export_default_apps_json_to_dir` 在临时目录的原子写入、文件名前缀与 JSON 反序列化往返校验。
- 通过 `./scripts/verify_guards.sh`、`./scripts/check.sh`，并完成 Zero-Hijack `--nav settings` 视觉验收。