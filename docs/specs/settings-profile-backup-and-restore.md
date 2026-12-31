# 配置中心一键导出/导入配置档案（Profile JSON）规格书

## 1. 背景与痛点
- 重度用户在 AppCycle 中长期维护了扫描范围、安全清理策略、自动更新周期、代码构建清理根目录（`purge_roots`）、键盘快捷键及更新忽略规则（`ignored_update_apps` / `skipped_versions`）等个人配置。
- 目前设置页仅展示 `settings.json` 路径并提供「恢复全部默认」，缺少图形化的 **「导出配置档案 JSON」**、**「导入配置档案 JSON」** 与 **「在 Finder 中定位配置文件」** 能力；用户在重装系统、换机或双机同步时只能手工翻找隐藏的 `~/Library/Application Support/` 目录。

## 2. 目标与范围
1. **Core 配置档案模块（`crates/appcycle-core/src/settings/profile.rs`）**：
   - 在 `crates/appcycle-core/src/settings.rs` 仅新增 1 行 `pub mod profile;`。
   - 定义版本化归档结构 `SettingsProfileArchive`：
     - `schema_version: u32`（当前 `1`）
     - `app_version: String`（`env!("CARGO_PKG_VERSION")`）
     - `exported_at: String`（本地可读时间戳）
     - `settings: AppSettings`
   - 定义导入摘要结构 `SettingsProfileImportResult`：`settings: AppSettings`、`schema_version: u32`、`purge_roots_count: usize`、`ignored_rules_count: usize`。
   - 提供纯函数与文件 IO 函数：
     - `build_settings_profile_archive(settings: &AppSettings) -> SettingsProfileArchive`
     - `export_settings_profile_to_path(settings: &AppSettings, path: &Path) -> Result<PathBuf, String>`：序列化为格式化 JSON 并通过 `write_file_atomic_nofollow(path, ..., 0o600)` 原子写入（拒绝符号链接与非法路径）。
     - `export_settings_profile_to_downloads(settings: &AppSettings) -> Result<PathBuf, String>`：复用 `fs_utils::unique_export_path` 写入 `~/Downloads/AppCycle-Settings-<timestamp>.json`，防同秒覆写。
     - `parse_and_sanitize_settings_profile(raw: &str) -> Result<SettingsProfileImportResult, String>`：
       - 兼容带 `schema_version` 的 `SettingsProfileArchive` JSON 与裸 `AppSettings` JSON；
       - 拒绝高于当前支持的 `schema_version`（给出明确双语升级提示）；
       - 对导入字段执行安全清洗：裁剪超长字符串、去重并过滤空白的 `ignored_update_apps` / `purge_roots`、剔除含 `..` 的非法 `purge_roots` 路径、将异常快捷键或过小/过大数值阈值（如 `auto_clean_threshold_mb`、`auto_clean_interval_hours`、`auto_check_updates_hours`）钳位到安全有效区间。
     - `import_settings_profile_from_path(path: &Path) -> Result<SettingsProfileImportResult, String>`：拒绝符号链接、拒绝 > 1 MB 的异常大文件、读取并调用 `parse_and_sanitize_settings_profile`。
2. **设置页配置档案卡片（`src/views/settings_profile.rs`）**：
   - 在 `src/views/mod.rs` 仅新增 1 行 `mod settings_profile;`；
   - 在 `src/views/settings_page.rs` 仅新增 1–2 行 `.child(self.render_settings_profile_card(cx))`（严格保持 `settings_page.rs` ≤ 785 行）。
   - 卡片提供 3 个紧凑操作按钮（双语自适应、`flex_shrink_0()`、`whitespace_nowrap()`）：
     - **导出配置 / Export Profile**：调用 `pick_export_json_path`（或直接导出到下载目录/用户选择路径，沿用 `appcycle_core::discover::pick_export_json_path` 原生对话框，用户取消则静默无误报）并调用 `export_settings_profile_to_path`，成功后展示含短路径的双语 Toast 并记录 `HistoryKind::Config`。
     - **导入配置 / Import Profile**：调用 `appcycle_core::discover::pick_import_json_path` 选择 JSON 文件，调用 `import_settings_profile_from_path`，校验成功后完整应用新配置：同步 `this.settings`、`this.theme`、登录自启（`set_login_autostart`）、托盘常驻（`enable_tray`/`disable_tray`）、语言切换（`apply_language_change`）与持久化保存，记录 `HistoryKind::Config` 并弹出汇总 Toast（展示生效的忽略规则数与代码目录数）。
     - **打开配置目录 / Reveal Config**：若 `settings.json` 不存在则先确保保存，随后调用 `reveal_in_finder` 定位配置文件。

## 3. 安全与技术红线
- 零新增外部 crate；生产代码严禁 `.unwrap()` / `.expect()` / `panic!()`。
- 导入文件严格限制 ≤ 1 MB、拒绝符号链接与路径穿越；导出文件使用 `0o600` 原子写入。
- 所有改动与新增文件严格 ≤ 800 行；不修改 `roadmap_state.rs` 与其他在途模块。
