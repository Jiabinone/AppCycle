# Ticket: discover-preinstall-preview-drawer-01

## 目标
实现 `docs/specs/discover-preinstall-preview-drawer.md`，在「应用发现 (`--nav discover`)」结果列表新增「详情 / Inspect」按钮与内联展开预览抽屉，让用户在安装前即可查看精确安装命令、Brewfile 声明、依赖、许可证与 Caveats，并支持一键复制。

## Owned Paths（严禁越界修改）
- `crates/appcycle-core/src/discover.rs`
- `crates/appcycle-core/src/discover/preview.rs`（新建）
- `src/views/discover_page.rs`
- `src/views/discover_page/preview_drawer.rs`（新建）
- `docs/specs/discover-preinstall-preview-drawer.md`
- `docs/tickets/discover-preinstall-preview-drawer/01-discover-preinstall-preview-drawer.md`

## 实施清单
1. **Core 层 (`crates/appcycle-core/src/discover/preview.rs` + `discover.rs`)**：
   - 在 `discover.rs` 仅新增 `pub mod preview;` 导出（保持 `<= 800` 行）。
   - 实现 `DiscoverInstallPreview`、`build_base_install_preview`、`fetch_discover_install_preview`（复用 `crate::brew_manage::inspect_brew_package_info` 并支持离线/无 brew 优雅降级）、`format_discover_preview_markdown`。
   - 严格校验 Cask/Formula token 防命令拼接注入。
   - 编写单元测试覆盖 4 类来源的命令与 Brewfile 生成、非法 token 拦截、域名提取、离线降级及 Markdown 渲染。
2. **UI 层 (`src/views/discover_page.rs` + `src/views/discover_page/preview_drawer.rs`)**：
   - 在 `src/views/discover_page.rs` 引入 `mod preview_drawer;` 并挂载行尾「详情 / Inspect」按钮与卡片下方内联抽屉。
   - 在 `src/views/discover_page/preview_drawer.rs` 实现单展开态缓存、异步拉取 Homebrew 元数据、安装命令与 Brewfile 一键复制、依赖胶囊（超 12 枚折叠 `+N`）、Caveats 提示块及「复制预检报告」按钮。
   - 确保中英文双语对齐与深浅色主题对比度。

## 验收与自检命令
- `./scripts/verify_guards.sh`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core discover::preview`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle`
