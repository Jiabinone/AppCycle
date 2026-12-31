# Homebrew 控制台一键导出 Brewfile 与反向依赖洞察规格说明

## 1. 背景与痛点
1. AppCycle「发现 → Homebrew 控制台」已并发采集本机全部 `taps`、`leaves`、`casks`、`auto_deps` 与 `services`，但用户在换机备份或维护 dotfiles 时，仍无法在控制台内**一键复制或导出标准 `Brewfile`**（必须切回终端手敲 `brew bundle dump`）。
2. 当用户在「主动包 (Leaves)」或「自动依赖 (AutoDeps)」列表准备卸载某个 Formula 时，无法快速查看**当前哪些已安装包依赖它**（`brew uses --installed <pkg>`），导致不敢删或误删公共依赖。

## 2. 目标与范围
- 扩展 `crates/appcycle-core/src/brew_manage.rs`（严格 `<= 720` 行，零新增依赖）：
  - 新增纯函数 `pub fn format_brewfile_from_inventory(inv: &BrewInventory) -> String`：
    - 基于 `inv.taps`（过滤官方核心 Tap `is_protected_core_tap`，按字典序去重）、`inv.leaves`（去重排序）、`inv.casks`（去重排序）生成可直接给 `brew bundle --file=...` 使用的标准确定性 `Brewfile`（含头部注释与统计，过滤非法包名/引号防止注入）；
  - 新增 `pub fn export_brewfile_to_dir(inv: &BrewInventory, dir: &Path) -> Result<PathBuf, String>` 与 `pub fn export_brewfile_to_downloads(inv: &BrewInventory) -> Result<PathBuf, String>`：通过 `write_file_atomic_nofollow(..., 0o600)` 导出至 `~/Downloads/Brewfile-AppCycle-<YYYYMMDD-HHMMSS>`；
  - 新增 `pub fn parse_brew_uses_output(output: &str) -> Vec<String>` 与 `pub fn inspect_brew_reverse_deps(formula: &str) -> Result<Vec<String>, String>`：
    - 严格校验 `is_valid_brew_package_name(formula)`，以 `--` 参数隔离调用 `brew uses --installed -- <formula>`（只读查询，带 `NO_COLOR=1` / `HOMEBREW_NO_AUTO_UPDATE=1`），将结果记录到 `console_log` 并返回排序去重后的反向依赖包名列表。
- 扩展 `src/views/brew_hub_extra.rs`（严格 `<= 720` 行）并在 `src/views/brew_hub_view.rs`（严格 `<= 780` 行，仅做极简 2 处 1–3 行调用接线）：
  - 在 `brew_hub_extra.rs` 新增 `render_brewfile_export_actions(&self, inv: &BrewInventory, cx)`，提供「复制 Brewfile」与「导出 Brewfile」两个轻量按钮（接入 `brew_hub_view.rs` 顶部操作栏）；
  - 在 `brew_hub_extra.rs` 新增 `trigger_inspect_brew_uses(&mut self, pkg: String, cx)` 与 `render_brew_uses_button(&self, idx: usize, pkg: &str, is_cask: bool, cx) -> Option<AnyElement>`（接入 `brew_hub_view.rs` 的 `render_removable` 行尾，仅对 Formula 显示「反查依赖 / Used By」按钮）；点击后后台查询并以双语 Toast 直观提示被哪些已安装包依赖（超 6 个时摘要展示前 6 个并提示总数，完整清单写入 Brew 控制台日志）。

## 3. 安全与技术约束
- 生产代码（`#[cfg(test)]` 之前）严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- `src/views/brew_hub_view.rs` 当前为 752 行，改动必须极度克制（严格保持 `<= 780` 行），所有新增渲染与异步动作全部落在 `src/views/brew_hub_extra.rs`。
- 严禁修改 `crates/appcycle-core/src/lib.rs`、`src/views/roadmap_state.rs`、`src/i18n/brew.rs` 等公共文件；新增 UI 文案在 `brew_hub_extra.rs` 中用 `pick_for` 完整实现双语对齐。
- `export_brewfile_to_dir` 必须使用 `write_file_atomic_nofollow(..., 0o600)`。

## 4. 测试与验收标准
- `crates/appcycle-core/src/brew_manage.rs` 内置单元测试覆盖：
  - `format_brewfile_from_inventory`：核心 Tap 过滤、第三方 Tap 保留、leaves/casks 排序去重、非法包名/含引号脏数据过滤；
  - `export_brewfile_to_dir`：临时目录原子写入与内容往返验证；
  - `parse_brew_uses_output`：多行/空行/警告行过滤、去重与排序；
  - `inspect_brew_reverse_deps` 对非法包名（如 `"--evil"`、`"foo;rm"`）直接拒绝报错。
- 通过 `./scripts/verify_guards.sh`、`./scripts/check.sh`，并完成 Zero-Hijack `--nav discover` 视觉验收。