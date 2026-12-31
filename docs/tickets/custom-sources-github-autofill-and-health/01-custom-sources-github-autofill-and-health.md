# Ticket 01: Discover 自定义软件源 GitHub Release 一键识别与全量链接存活巡检

- **ID**: `custom-sources-github-autofill-and-health-01`
- **Spec**: `docs/specs/custom-sources-github-autofill-and-health.md`
- **Owned Paths**:
  - `crates/appcycle-core/src/discover.rs`
  - `crates/appcycle-core/src/discover/custom_health.rs`
  - `src/views/custom_source_modal.rs`
  - `src/views/custom_source_form.rs`
  - `src/views/custom_source_modal/health.rs`

## 实施清单
1. **Core 层 (`crates/appcycle-core/src/discover/custom_health.rs`)**：
   - 在 `crates/appcycle-core/src/discover.rs` 顶部**仅添加 1 行** `pub mod custom_health;`（严禁额外增加行数，保持 797 ≤ 800）。
   - 实现 `parse_github_repo_input`、`GitHubReleaseAsset`、`GitHubReleasePrefill`、`select_best_macos_asset`、`parse_github_release_json`、`fetch_github_release_prefill`（经 `/usr/bin/curl`）。
   - 实现 `CustomSourceHealth`、`CustomSourceHealthResult`、`validate_https_probe_url`、`classify_http_status`、`probe_custom_source_url`、`audit_custom_sources_health`。
   - 编写完整纯逻辑离线单元测试。
2. **UI 状态与子模块 (`src/views/custom_source_modal/health.rs`)**：
   - 使用 `thread_local!` 管理巡检结果缓存、巡检加载态与 GitHub 拉取加载态。
   - 提供 `trigger_github_prefill_for_form`、`trigger_audit_custom_sources_health`、`clear_custom_health_cache` 及列表行内状态徽章/复制链接渲染辅助。
3. **表单与弹窗极薄接线 (`src/views/custom_source_form.rs` & `src/views/custom_source_modal.rs`)**：
   - 在 `custom_source_modal.rs` 挂载 `#[path = "custom_source_modal/health.rs"] pub(crate) mod health;`，在列表头部接入「检测链接 / Check Links」按钮，行内展示健康徽章与复制链接按钮；增删改或关闭时清理对应状态。
   - 在 `custom_source_form.rs` 接入「从 GitHub 识别 / Auto-fill GitHub」快捷按钮与双语提示文案，点击后将解析结果自动回填至表单字段。

## 验收与自检命令
- `./scripts/verify_guards.sh`
- `cargo test --locked -p appcycle-core custom_health`
- `cargo test --locked --bin appcycle custom_source`
- `./scripts/check.sh`
