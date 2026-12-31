# Ticket: project-purge-sort-search-and-report-01

## 目标
为 `Cleanup -> 开发者项目清理` 增加多维排序、零重扫「智选陈旧 ≥30天」安全勾选以及 Markdown 复制 / JSON 原子导出闭环。

## 允许修改/新建文件（`owned_paths`）
- `crates/appcycle-core/src/project_purge.rs`（仅新增 `pub mod report;` 导出，严格 <= 800 行）
- `crates/appcycle-core/src/project_purge/report.rs`（新建：排序、陈旧智选、Markdown 渲染、0o600 JSON 导出与单元测试）
- `src/views/purge_view.rs`（仅挂载 `extra` 子模块并调用排序与工具栏渲染，严格 <= 800 行）
- `src/views/purge_view/extra.rs`（新建：排序模式状态、排序胶囊、智选按钮、复制/导出报告按钮与动作）
- `docs/specs/project-purge-sort-search-and-report.md`
- `docs/tickets/project-purge-sort-search-and-report/01-project-purge-sort-search-and-report.md`

## 实施步骤
1. 在 `crates/appcycle-core/src/project_purge/report.rs` 实现 `PurgeSortMode`、`sort_purge_groups`、`select_stale_purge_artifacts`、`format_purge_markdown`、`export_purge_json_to_dir`、`export_purge_json_to_downloads`，并在 `project_purge.rs` 声明 `pub mod report;`。
2. 在 `report.rs` 编写完整单元测试（排序确定性、陈旧智选分类过滤、Markdown 特殊字符转义、JSON 导出 0o600 权限与防覆写）。
3. 在 `src/views/purge_view/extra.rs` 实现排序状态与紧凑操作条（排序胶囊 + 智选陈旧 ≥30天 + 复制报告 + 导出 JSON），在 `purge_view.rs` 接线渲染（注意保持 `purge_view.rs <= 795` 行）。
4. 运行格式、clippy、定向单测与 `./scripts/verify_guards.sh` 确保全绿。

## 验收检查清单
- [ ] 所有改动严格限定在 `owned_paths` 内，不触碰 `lib.rs` / `roadmap_state.rs`
- [ ] 无 `.unwrap()` / `.expect()` / `panic!()` 位于生产代码，无文件超过 800 行
- [ ] 中英文双语文案完整对齐，按钮 `whitespace_nowrap()` 无截断
- [ ] `verify_guards.sh`、`fmt`、`clippy` 与 `project_purge` 单元测试全绿
