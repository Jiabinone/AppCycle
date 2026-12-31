# Ticket 01: app-bundle-anatomy-lens

## 目标
实现 `.app` 应用包内部体积解剖与技术栈/框架探测核心引擎，并在应用详情页（「全部应用」右侧详情区）接入按需展开的「应用包深度透视 / Bundle Anatomy」卡片，支持一键复制包结构 Markdown 报告与 Finder 定位 `Contents`。

## 严格范围（Owned Paths）
仅允许新建或修改以下文件（严禁修改 `src/views/mod.rs`、`src/app_view.rs`、`src/views/roadmap_state.rs` 及其他未列出的文件）：
- `docs/specs/app-bundle-anatomy-lens.md`
- `docs/tickets/app-bundle-anatomy-lens/01-app-bundle-anatomy-lens.md`
- `crates/appcycle-core/src/scanner.rs`（仅顶部新增 `pub mod bundle_anatomy;`）
- `crates/appcycle-core/src/scanner/bundle_anatomy.rs`（新建）
- `src/views/app_detail_extra.rs`（仅顶部新增 `mod bundle_anatomy;` 并在 `render_app_detail_extra` 挂载 `.child(self.render_bundle_anatomy_card(app, cx))`）
- `src/views/app_detail_extra/bundle_anatomy.rs`（新建）

## 实施步骤
1. **Core 解剖引擎（`crates/appcycle-core/src/scanner/bundle_anatomy.rs`）**：
   - 在 `crates/appcycle-core/src/scanner.rs` 顶部加入 `pub mod bundle_anatomy;`。
   - 在 `bundle_anatomy.rs` 实现：
     - `BundleFramework`、`BundleSectionSize`、`BundleHeavyItem`、`LprojSummary`、`BundleAnatomyReport`（均 derive `Clone, Debug, Serialize, Deserialize`）；
     - `detect_bundle_framework(contents_dir: &Path) -> BundleFramework`（含 `Electron Framework.framework` Info.plist 版本提取）；
     - `inspect_app_bundle_anatomy(app_path: &Path) -> Result<BundleAnatomyReport, String>`（使用 `symlink_metadata` 跳过软链，带深度与条目上限护栏，按物理占用/文件大小统计 `Contents` 各分区、Top 6 最大子项与 `*.lproj` 多语言包摘要）；
     - `format_bundle_anatomy_markdown(app_name: &str, bundle_id: &str, report: &BundleAnatomyReport, loc: Locale) -> String`。
   - 编写完整单元测试（模拟 Electron/Native `.app` 目录树、软链防循环、缺失 `Contents` 报错、中英文 Markdown 渲染）。
2. **UI 透视卡片（`src/views/app_detail_extra/bundle_anatomy.rs` + `src/views/app_detail_extra.rs`）**：
   - 在 `src/views/app_detail_extra.rs` 顶部声明 `mod bundle_anatomy;` 并在 `render_app_detail_extra` 尾部追加 `.child(self.render_bundle_anatomy_card(app, cx))`。
   - 在 `bundle_anatomy.rs` 使用 `OnceLock<Mutex<BundleAnatomyUiState>>` 维护进程内按需展开/加载/报告缓存（无需修改 `AppCycleView` 或 `RoadmapState`）。
   - 实现 `trigger_inspect_bundle_anatomy`、`copy_bundle_anatomy_markdown` 与 `render_bundle_anatomy_card`（折叠态紧凑单行 + 展开态技术栈徽章、分区进度条、Top 5 组件、语言包统计、复制报告 / Reveal Contents / 重新扫描按钮，所有按钮 `whitespace_nowrap()` 且完整双语对齐）。

## 验收标准
- [ ] `crates/appcycle-core/src/scanner/bundle_anatomy.rs` 单元测试全部通过；
- [ ] 所有改动文件 ≤ 800 行，生产代码零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`；
- [ ] `bash scripts/verify_guards.sh`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace` 全绿；
- [ ] `--nav apps` 在中英文与深浅色模式下详情页卡片排版整洁、无溢出或截断。
