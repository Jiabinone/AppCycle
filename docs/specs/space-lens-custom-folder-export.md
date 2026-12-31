# 空间透视升级：原生任意目录选择器、一键上级导航与 Markdown 清单导出规格说明

## 1. 背景与痛点
1. `src/views/space_lens_view.rs` 当前仅提供 5 个固定快捷目录（`~`、`Downloads`、`~/Library`、`Documents`、`/Applications`），用户无法主动选择外接 SSD（`/Volumes/...`）、`/opt/homebrew`、`/Library` 或任意深层目录进行空间透视分析。
2. 深入多层目录后，当前缺少快捷「↑ 上级」返回按钮与「在 Finder 中打开当前目录」入口；同时在定位到大体积目录后，无法将当前目录的占用占比清单一键复制为 Markdown 或导出归档。

## 2. 目标与范围
- 升级 `crates/appcycle-core/src/space_lens.rs`（严格 `<= 800` 行，零新增依赖）：
  - 新增纯函数 `pub fn parent_space_root(current_root: &str) -> Option<String>`：展开 `~` 并解析其父目录（根目录 `/` 返回 `None`），返回经 `shorten_home` 缩短的路径字符串；
  - 新增纯函数 `pub fn format_space_snapshot_markdown(snapshot: &SpaceSnapshot, loc: Locale) -> String`：生成规范的双语 Markdown 目录占用报告（包含目录路径、物理总占用、条目总数以及 Top 50 子项的 `# | 名称 | 类型 | 物理大小 | 占比` 表格）；
  - 新增导出函数 `pub fn export_space_snapshot_markdown_to_dir(snapshot: &SpaceSnapshot, dir: &Path, loc: Locale) -> Result<PathBuf, String>` 与 `pub fn export_space_snapshot_markdown(snapshot: &SpaceSnapshot, loc: Locale) -> Result<PathBuf, String>`：通过 `write_file_atomic_nofollow(..., 0o600)` 安全导出到 `~/Downloads/AppCycle-SpaceLens-<YYYYMMDD-HHMMSS>.md`。
- 升级 `src/views/space_lens_view.rs`（严格 `<= 800` 行，不触碰 `roadmap_state.rs` 与 `src/i18n/cleanup.rs`）：
  - 顶部快捷入口行新增「选择目录…」按钮，在后台线程调用 `appcycle_core::project_purge::pick_directory_path(...)` 调起 macOS 原生文件夹选择器，选中后自动触发 `trigger_space_scan(shorten_home(&dir), cx)`；
  - 顶部操作区在 `st.snapshot.is_some()` 时新增「复制清单 (MD)」与「导出 MD」按钮：
    - 「复制清单 (MD)」调用 `appcycle_core::process::copy_to_clipboard(&md)` 并弹双语 Toast；
    - 「导出 MD」在后台线程调用 `export_space_snapshot_markdown` 导出到 `~/Downloads` 并弹双语 Toast；
  - 面包屑行左侧在 `parent_space_root(&cur_root)` 为 `Some(parent)` 时新增「↑ 上级」按钮，右侧新增轻量「Finder」按钮一键打开当前扫描根目录。
  - 全部新增 UI 文案使用 `crate::i18n::{Locale, pick_for}` 就地实现中英双语对齐。

## 3. 安全与技术约束
- 生产代码（`#[cfg(test)]` 之前）严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- 导出文件必须使用 `write_file_atomic_nofollow(..., 0o600)`，拒绝向符号链接目标写入。
- 严禁修改 `crates/appcycle-core/src/lib.rs`、`src/views/roadmap_state.rs`、`src/i18n/cleanup.rs`、`src/app_view.rs`。

## 4. 测试与验收标准
- `crates/appcycle-core/src/space_lens.rs` 单元测试覆盖：
  - `parent_space_root`（`~/Downloads` -> `~`、`/Applications` -> `/`、`/` -> `None`、空路径处理）；
  - `format_space_snapshot_markdown` 中英文输出格式、百分比与空目录处理；
  - `export_space_snapshot_markdown_to_dir` 在临时目录成功写入并读取往返验证，以及拒绝写入符号链接目录/文件。
- 通过 `./scripts/verify_guards.sh` 与 `./scripts/check.sh`，并完成 Zero-Hijack `--nav cleanup` 视觉验收。
