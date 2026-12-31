# Ticket: app-capabilities-schemes-inspector-01

## 目标
实现 `docs/specs/app-capabilities-schemes-inspector.md`，在「应用管理 (`--nav apps`)」右侧详情面板新增按需展开的「协议与文档能力 / URL Schemes & File Types」透视卡，纯 Rust 解析 `.app/Contents/Info.plist` 并支持一键复制 URL 协议与能力报告。

## Owned Paths（严禁越界修改）
- `crates/appcycle-core/src/scanner.rs`
- `crates/appcycle-core/src/scanner/capabilities.rs`（新建）
- `src/views/app_detail_extra.rs`
- `src/views/app_detail_extra/capabilities.rs`（新建）
- `docs/specs/app-capabilities-schemes-inspector.md`
- `docs/tickets/app-capabilities-schemes-inspector/01-app-capabilities-schemes-inspector.md`

## 实施清单
1. **Core 层 (`crates/appcycle-core/src/scanner/capabilities.rs` + `scanner.rs`)**：
   - 在 `scanner.rs` 仅新增 `pub mod capabilities;` 导出。
   - 实现 `UrlSchemeEntry`、`DocumentTypeSummary`、`AppCapabilitiesReport`、`parse_info_plist_capabilities`、`inspect_app_capabilities`、`pretty_app_category`、`format_app_capabilities_markdown`。
   - 兼容 `LSUIElement` / `LSBackgroundOnly` 的 bool / string / integer 多形态表示，文件读取限制 8 MiB 上限。
   - 补充覆盖边界条件的单元测试（多形态 plist 值、URL scheme 去重、扩展名前导点与 `*` 过滤、缺文件报错、Markdown 输出）。
2. **UI 层 (`src/views/app_detail_extra.rs` + `src/views/app_detail_extra/capabilities.rs`)**：
   - 在 `src/views/app_detail_extra.rs` 引入 `mod capabilities;` 并挂载 `self.render_app_capabilities_card(app, cx)`。
   - 在 `src/views/app_detail_extra/capabilities.rs` 实现默认折叠、点击按需异步解析与缓存、URL Scheme 胶囊一键复制、文件扩展名折叠/展开、UTI 摘要与「复制报告」按钮。
   - 全量中英文对齐，确保深浅色模式下层次清晰且不破坏详情页底部留白。

## 验收与自检命令
- `./scripts/verify_guards.sh`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core capabilities`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle`
