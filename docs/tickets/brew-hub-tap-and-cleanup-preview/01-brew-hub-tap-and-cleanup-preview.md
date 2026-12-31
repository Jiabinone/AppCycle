# Ticket 01: Homebrew 控制台第三方 Tap 管理与缓存清理干跑预演

## 范围与文件归属 (`owned_paths`)
- `crates/appcycle-core/src/brew_manage.rs`（仅挂载 `pub mod tap_cleanup;` 并重导出）
- `crates/appcycle-core/src/brew_manage/tap_cleanup.rs`（新建核心逻辑与单元测试）
- `src/views/brew_hub_view.rs`（极简接线：挂载 `mod tap_cleanup;`、替换 Taps 渲染调用与清理预览按钮/卡片，严格控制总行数 ≤ 800）
- `src/views/brew_hub_view/tap_cleanup.rs`（新建 UI 状态机与渲染逻辑）

## 实现步骤
1. 在 `crates/appcycle-core/src/brew_manage/tap_cleanup.rs` 实现：
   - `is_valid_brew_tap_name`、`is_core_official_tap`、`tap_github_url`、`untap_brew_repo`；
   - `BrewCleanupPreview`、`parse_brew_cleanup_dry_run`、`preview_brew_cleanup`；
   - 编写完整单元测试覆盖边界输入、命令参数防注入校验与 dry-run 解析。
2. 在 `crates/appcycle-core/src/brew_manage.rs` 挂载模块并重导出公开 API。
3. 在 `src/views/brew_hub_view/tap_cleanup.rs` 实现：
   - `render_brew_taps_rows_managed`（官方/第三方徽章、GitHub 直达、复制、第三方 Tap 内联二次确认 Untap）；
   - `render_brew_cleanup_preview_button` 与 `render_brew_cleanup_preview_card`（加载态、空态、前 12 条预览、确认执行 `trigger_brew_cleanup` 与关闭）。
4. 在 `src/views/brew_hub_view.rs` 做最小接线（注意文件当前 792 行，替换现有 `btn-brew-cleanup` 块为 helper 调用可净减行数，确保 ≤ 790 行）。

## 验证清单
- `cargo test --locked -p appcycle-core tap_cleanup`
- `cargo clippy --locked --workspace --all-targets -- -D warnings`
- `./scripts/verify_guards.sh`
- Zero-Hijack 视觉验收：`--nav discover`（中英文、深浅色）核验 Homebrew 控制台 Taps 行与清理预演卡片。
