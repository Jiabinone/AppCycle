# Ticket 01: 默认应用中心升级（分类快筛 + 任意扩展名/UTI/协议实时探测改绑）

## 目标
基于 [default-apps-uti-inspector-and-category-filter.md](../../specs/default-apps-uti-inspector-and-category-filter.md)，在 `default_apps` 核心层实现任意扩展名/UTI/URL Scheme 原生探测与改绑引擎，并在 `default_apps_view` 中接入分类快筛与实时探测改绑面板。

## 允许修改文件 (`owned_paths`)
- `crates/appcycle-core/src/default_apps.rs`
- `crates/appcycle-core/src/default_apps/probe.rs`（新建）
- `src/views/default_apps_view.rs`
- `src/views/default_apps_view/probe_bar.rs`（新建）
- `docs/specs/default-apps-uti-inspector-and-category-filter.md`
- `docs/tickets/default-apps-uti-inspector-and-category-filter/01-default-apps-uti-inspector-and-category-filter.md`

## 实施步骤
1. **Core 层探测与改绑引擎**：
   - 在 `crates/appcycle-core/src/default_apps.rs` 中声明 `pub mod probe;` 并重导出核心类型与函数；将 `macos_ls` 模块中的 `get_default_handler` / `list_all_handlers` / `set_default_handler` 设为 `pub(super)` 供 `probe.rs` 复用（同时开放 `bundle_display_name` 辅助函数为 `pub(super)`）。
   - 新建 `crates/appcycle-core/src/default_apps/probe.rs`：
     - 实现 `normalize_probe_input`（支持 `.ext` / `ext` / `public.uti` / `scheme://` / `scheme:`，拦截空输入、控制字符与非法字符）。
     - 在 `#[cfg(target_os = "macos")]` 下通过 CoreServices `UTTypeCreatePreferredIdentifierForTag` 原生将文件扩展名解析为系统 UTI，并辅以常见开发后缀静态回退表。
     - 实现 `probe_custom_handler(raw_input, apps)` 与 `set_custom_handler(resolved_spec, is_url_scheme, bundle_id)`。
     - 补充完整纯逻辑单元测试（不改写系统默认应用）。
2. **UI 分类快筛与实时探测面板**：
   - 新建 `src/views/default_apps_view/probe_bar.rs`：
     - 实现槽位分类筛选枚举（全部 / 浏览器与邮件 / 代码与文档 / 媒体与归档）与过滤辅助函数。
     - 实现「任意扩展名/协议实时探测」紧凑面板：提供常见开发者后缀与协议一键快测胶囊（`.rs`, `.toml`, `.ts`, `.py`, `.log`, `.webp`, `.mkv`, `ssh://`）及「探测剪贴板 / Probe Clipboard」按钮。
     - 展示探测结果卡片（解析 UTI/Scheme、当前接管 App、全部候选 App 一键切换按钮与关闭复位按钮），改绑成功后记录 `HistoryKind::Config` 并提示 Toast。
     - 补充分类筛选与状态逻辑单元测试。
3. **主视图接线**：
   - 在 `src/views/default_apps_view.rs` 引入 `mod probe_bar;`，挂载分类快筛胶囊栏（按选中分类过滤展示槽位列表）与实时探测面板。
   - 确认 `default_apps.rs`、`probe.rs`、`default_apps_view.rs`、`probe_bar.rs` 全部严格 ≤ 800 行。

## 验证清单
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core default_apps`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle default_apps`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
- `./scripts/verify_guards.sh`
