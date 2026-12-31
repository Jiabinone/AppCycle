# Spec: 软件更新页变更说明展开预览、官方发布页直达与忽略规则批量恢复

## 1. 背景与痛点
在软件更新中心，用户在点击「更新」之前常需要确认本次版本变更细节、查看官方 Release 页面或快速复制单条更新信息用于团队同步；同时，目前 Sparkle/Homebrew/Toolchain 的 `UpdateItem.notes` 在列表中仅单行/简短展示，缺少结构化的变更详情抽屉与官方发布页链接推导。此外，「已忽略更新」面板（`updates_ignored.rs`）目前仅支持逐条点击「恢复提醒」，当用户积攒多条跳过版本或永久忽略规则时，缺少分类统计与「全部恢复」快捷操作。

## 2. 目标与范围
1. **Core 变更说明解析与发布页推导 (`crates/appcycle-core/src/updates_report/notes.rs`)**：
   - 新增 `UpdateNotesPreview` 结构体：`clean_summary: String`、`bullets: Vec<String>`、`release_page_url: Option<String>`、`has_security_hint: bool`、`has_breaking_hint: bool`。
   - 实现 `build_update_notes_preview(item: &UpdateItem, loc: Locale) -> UpdateNotesPreview`：
     - 安全剥离 `item.notes` 中可能残留的简易 HTML 标签与常见实体（`&amp;` / `&lt;` / `&gt;` / `&quot;` / `&#39;` / `&nbsp;`），规范空白并拆分出最多 6 条精炼要点；
     - 识别安全修复（`security` / `cve` / `漏洞` / `安全`）与破坏性变更（`breaking` / `deprecated` / `不兼容` / `移除`）轻量提示标签；
     - 推导安全 HTTPS 官方发布页 URL（仅允许 `https://` 且通过 `update_verify::is_https_url` 校验）：
       - 若 `download_url` 指向 GitHub Releases 下载链接，推导 `https://github.com/<owner>/<repo>/releases`；
       - 若 `source == UpdateSource::Homebrew` 且 `package_name` 合法，推导 `https://formulae.brew.sh/cask/<pkg>`（`is_cask`）或 `https://formulae.brew.sh/formula/<pkg>`；
       - 否则若 `download_url` 本身为合法 HTTPS 且非元清单文件，可作为回退参考页。
   - 实现 `format_update_item_brief_markdown(item: &UpdateItem, loc: Locale) -> String`：生成单条更新的 Markdown 简要说明（名称、来源、版本变更、发布时间、清洗后说明与发布页链接）。
   - 在 `crates/appcycle-core/src/updates_report.rs` 中仅增加 `#[path = "updates_report/notes.rs"] pub mod notes;`（保持 ≤ 800 行）。
2. **Core 设置批量恢复 (`crates/appcycle-core/src/settings.rs`)**：
   - 新增 `AppSettings::clear_all_ignored(&mut self) -> usize`：清空 `ignored_update_apps` 与 `skipped_versions` 并返回恢复的规则总数。
3. **UI 更新变更详情抽屉 (`src/views/updates_page/notes_drawer.rs` + 最小接入 `src/views/updates_page.rs`)**：
   - 使用模块内轻量 `RefCell<HashSet<String>>` 记录当前展开的 `item.stable_key()`（零改动 `src/app_view.rs` 与 `src/views/roadmap_state.rs`）。
   - 在每张待更新卡片操作区增加紧凑按钮「详情 / Details」（展开态显示「收起 / Hide」）。
   - 展开后在卡片底部渲染精致的变更说明抽屉：展示清洗后的要点/说明、可选「安全更新 / Security」或「注意变更 / Breaking」提示徽章，以及「打开发布页 ↗ / Release Page ↗」（若有合法 HTTPS URL）与「复制信息 / Copy Info」两枚动作按钮。
4. **UI 已忽略更新面板增强 (`src/views/updates_ignored.rs`)**：
   - 当存在忽略规则时，在列表顶部渲染紧凑汇总条：展示「永久忽略 X 项 · 跳过版本 Y 项」以及右侧「全部恢复 / Restore All」按钮；点击后调用 `settings.clear_all_ignored()`、持久化设置、写入 `HistoryKind::Config` 记录并弹出双语 Toast。

## 3. 安全与硬性红线
- 外部链接打开严格复用 `appcycle_core::update_verify::open_https_url`，拒绝非 `https://` 协议。
- 零新增外部 crate；生产代码严禁 `.unwrap()` / `.expect()` / `panic!()`；所有文件 ≤ 800 行。
- 完整中英文双语对齐（`pick_for(loc, zh, en)`）。

## 4. 验证方案
- 单元测试覆盖：HTML 标签/实体剥离、安全/破坏性变更标签识别、GitHub/Homebrew 发布页 URL 推导、非法协议拦截、`format_update_item_brief_markdown` 双语输出、`AppSettings::clear_all_ignored`。
- 执行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core updates_report`、`cargo test --locked -p appcycle-core settings` 与 `./scripts/verify_guards.sh`。
