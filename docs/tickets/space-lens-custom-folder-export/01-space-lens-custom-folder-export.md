# Ticket 01: 空间透视升级 — 原生任意目录选择器、上级导航与 Markdown 清单导出

## 关联规格
- Spec: `docs/specs/space-lens-custom-folder-export.md`

## 独占修改路径 (`owned_paths`)
- `crates/appcycle-core/src/space_lens.rs`
- `src/views/space_lens_view.rs`

## 执行步骤
1. **核心领域逻辑 (`crates/appcycle-core/src/space_lens.rs`)**
   - 实现 `parent_space_root(current_root: &str) -> Option<String>`。
   - 实现 `format_space_snapshot_markdown(snapshot: &SpaceSnapshot, loc: Locale) -> String`。
   - 实现 `export_space_snapshot_markdown_to_dir` 与 `export_space_snapshot_markdown`（使用 `write_file_atomic_nofollow(..., 0o600)`，文件名 `AppCycle-SpaceLens-<YYYYMMDD-HHMMSS>.md`）。
   - 补齐 `parent_space_root`、中英文 Markdown 格式化及临时目录原子导出单元测试。
2. **桌面端视图接线 (`src/views/space_lens_view.rs`)**
   - 新增 `pick_space_root_action` 与 `export_space_markdown_action` 方法。
   - 在顶部工具栏增加「选择目录…」、「复制清单 (MD)」、「导出 MD」按钮；在面包屑行增加「↑ 上级」与当前目录「Finder」按钮。
   - 使用 `crate::i18n::pick_for` 保持中英双语对齐，严禁修改 `roadmap_state.rs` 或 `src/i18n/cleanup.rs`。
3. **验证与验收**
   - 执行 `./scripts/verify_guards.sh` 与 `./scripts/check.sh`，确认双文件均 `<= 800` 行且零禁令模式。
   - 在主仓执行 Zero-Hijack `--nav cleanup` 视觉核验。
