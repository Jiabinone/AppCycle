# Ticket 01: 配置中心一键导出/导入配置档案（Profile JSON）与安全校验闭环

## 目标
在 `appcycle-core` 与设置页中落地版本化配置档案（Profile JSON）的导出、导入校验清洗、即时应用及 Finder 定位闭环。

## 允许修改文件（owned_paths）
- `crates/appcycle-core/src/settings.rs`（仅加 1 行 `pub mod profile;`）
- `crates/appcycle-core/src/settings/profile.rs`（新建）
- `src/views/mod.rs`（仅加 1 行 `mod settings_profile;`）
- `src/views/settings_page.rs`（仅加 1–2 行插入 `.child(self.render_settings_profile_card(cx))`）
- `src/views/settings_profile.rs`（新建）
- `docs/specs/settings-profile-backup-and-restore.md`
- `docs/tickets/settings-profile-backup-and-restore/01-settings-profile-backup-and-restore.md`

## 实现步骤
1. 在 `crates/appcycle-core/src/settings/profile.rs` 实现 `SettingsProfileArchive`、`SettingsProfileImportResult`、`build_settings_profile_archive`、`export_settings_profile_to_path`、`export_settings_profile_to_downloads`、`parse_and_sanitize_settings_profile` 与 `import_settings_profile_from_path`，并在 `settings.rs` 挂载 `pub mod profile;`。
2. 在 `src/views/settings_profile.rs` 实现 `render_settings_profile_card` 与异步/同步导出、导入应用、Finder 定位逻辑（中英文文案使用 `pick_for`，按钮遵守 `flex_shrink_0()` + `whitespace_nowrap()` 规范），并在 `src/views/mod.rs` 与 `src/views/settings_page.rs` 做最小接线。
3. 在 `crates/appcycle-core/src/settings/profile.rs` 编写单元测试：
   - 版本化归档导出→导入往返一致性测试（含 `0o600` 权限检查）；
   - 裸 `AppSettings` JSON 兼容导入测试；
   - 未知高版本 `schema_version` 拒绝、非法 JSON 拒绝、超大文件拒绝与符号链接拒绝测试；
   - 字段清洗测试（`purge_roots` 过滤 `..` 与空白、`ignored_update_apps` 去重小写、数值阈值钳位）。

## 验收标准
- `cargo fmt --all -- --check` 通过；
- `cargo clippy --locked --workspace --all-targets -- -D warnings` 通过；
- `cargo test --locked -p appcycle-core settings` 与 `cargo test --locked --bin appcycle` 全绿；
- 所有改动与新增文件严格 ≤ 800 行，生产代码零 `.unwrap()` / `.expect()` / `panic!()`；
- 合入主仓后需通过 Zero-Hijack `--nav settings` 核验中英文深浅色模式下的卡片排版。
