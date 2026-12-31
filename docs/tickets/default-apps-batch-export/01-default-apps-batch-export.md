# Ticket: default-apps-batch-export-01

## 目标
增强 AppCycle「设置 → 默认应用」：扩展 6 个开发者高频 UTI 槽位、提供「一键统一代码/文本默认编辑器」批量应用能力，并支持将当前默认应用绑定方案一键复制为 Markdown 或原子导出为 JSON。

## 范围与拥有文件 (`owned_paths`)
- `crates/appcycle-core/src/default_apps.rs`
- `src/views/default_apps_view.rs`
- `docs/specs/default-apps-batch-export.md`
- `docs/tickets/default-apps-batch-export/01-default-apps-batch-export.md`

## 实施步骤
1. 在 `crates/appcycle-core/src/default_apps.rs` 中：
   - 向 `DEFAULT_SLOTS` 追加 `yaml` (`public.yaml`)、`xml` (`public.xml`)、`csv` (`public.comma-separated-values-text`)、`shell` (`public.shell-script`)、`html` (`public.html`)、`svg` (`public.svg-image`)，并在本文件内实现槽位分类/标签辅助函数（既有 10 项继续复用 `i18n_core`，新增 6 项用 `pick_for` 对齐中英文）；
   - 实现 `is_code_text_slot`、`common_code_editor_candidates`、`BatchDefaultResult` 与 `batch_set_code_editor`；
   - 实现 `format_default_apps_markdown(slots, loc)` 与 `export_default_apps_json_to_dir` / `export_default_apps_json`（复用 `crate::fs_utils::write_file_atomic_nofollow` 并设 `0o600` 权限）。
2. 在 `src/views/default_apps_view.rs` 中：
   - 顶部操作栏新增「复制方案 (MD)」与「导出 JSON」按钮，完成剪贴板复制与 `~/Downloads` 导出并弹双语 Toast；
   - 新增 `trigger_batch_code_editor` 异步方法（在 `background_executor` 执行 `batch_set_code_editor`，完成后记录 `HistoryKind::Config`、弹双语结果 Toast 并调用 `refresh_default_apps`）；
   - 在槽位列表上方新增「一键统一代码与文本默认编辑器」快捷卡片，列出 `common_code_editor_candidates(&slots)` 胶囊按钮。
3. 在 `crates/appcycle-core/src/default_apps.rs` 补充 `#[cfg(test)] mod tests`，覆盖槽位标签、公共编辑器聚合排序、双语 Markdown 渲染与临时目录 JSON 导出往返。

## 验收检查
- 生产代码无 `.unwrap()`、`.expect()`、`panic!()`、`xattr`，两个文件均 `<= 800` 行。
- `./scripts/verify_guards.sh` 与 `./scripts/check.sh` 全部通过。
- Zero-Hijack 启动 `--nav settings`（中英文深浅色）确认排版克制、无溢出。