# Ticket: updates-changelog-preview-and-restore-all-01

## 目标
提升「软件更新」页的升级决策效率与忽略规则治理体验：在卡片内提供变更说明展开抽屉与官方发布页直达，并在「已忽略更新」页新增汇总统计与一键全部恢复。

## 所属文件路径 (`owned_paths`)
- `crates/appcycle-core/src/updates_report.rs`
- `crates/appcycle-core/src/updates_report/notes.rs`
- `crates/appcycle-core/src/settings.rs`
- `src/views/updates_page.rs`
- `src/views/updates_page/notes_drawer.rs`
- `src/views/updates_ignored.rs`
- `docs/specs/updates-changelog-preview-and-restore-all.md`
- `docs/tickets/updates-changelog-preview-and-restore-all/01-updates-changelog-preview-and-restore-all.md`

## 实现步骤
1. 在 `crates/appcycle-core/src/updates_report/notes.rs` 实现：
   - `UpdateNotesPreview` 与 `build_update_notes_preview(item: &UpdateItem, loc: Locale) -> UpdateNotesPreview`（剥离 HTML 标签、解码常见 HTML 实体、提取精炼要点、识别安全/破坏性变更提示、安全推导 GitHub Releases 与 Homebrew Formulae 官方发布页 HTTPS URL）；
   - `format_update_item_brief_markdown(item: &UpdateItem, loc: Locale) -> String`；
   - `#[cfg(test)]` 单元测试覆盖上述全部逻辑与边界（空 notes、HTML 文本、非 https 链接拒绝、GitHub/Homebrew URL 推导）。
2. 在 `crates/appcycle-core/src/updates_report.rs` 挂载 `#[path = "updates_report/notes.rs"] pub mod notes;`（保持 ≤ 800 行）。
3. 在 `crates/appcycle-core/src/settings.rs` 为 `AppSettings` 添加 `pub fn clear_all_ignored(&mut self) -> usize` 与单元测试。
4. 在 `src/views/updates_page/notes_drawer.rs` 实现：
   - 使用模块内 `thread_local! { static EXPANDED_NOTES: RefCell<HashSet<String>> = ... }` 管理展开状态（避免修改 `src/app_view.rs`）；
   - `render_update_notes_toggle_btn`（紧凑「详情 / Details」与「收起 / Hide」按钮）；
   - `render_update_notes_drawer`（内联变更说明卡片，含安全/变更提示 badge、要点展示、「打开发布页 ↗」按钮与「复制信息」按钮）。
5. 在 `src/views/updates_page.rs` 声明 `#[path = "updates_page/notes_drawer.rs"] mod notes_drawer;` 并将切换按钮与展开抽屉接入单条更新卡片（保持 `updates_page.rs` ≤ 800 行）。
6. 在 `src/views/updates_ignored.rs` 顶部新增忽略统计栏（永久忽略数 / 跳过版本数）与「全部恢复 / Restore All」按钮，触发 `clear_all_ignored()`、保存设置、记录历史与双语 Toast。

## 验收标准
- [ ] `updates_report::notes` 与 `settings` 新增单测全部通过。
- [ ] 生产代码零 `.unwrap()` / `.expect()` / `panic!()`；零新增外部依赖；所有修改文件 ≤ 800 行。
- [ ] 通过 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`./scripts/verify_guards.sh` 及相关测试。
- [ ] UI 视觉规范：中英文与深浅色模式下，更新卡片按钮组、展开抽屉与忽略汇总栏布局紧凑不溢出。
