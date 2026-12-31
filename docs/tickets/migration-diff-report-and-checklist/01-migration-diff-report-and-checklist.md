# Ticket 01: 换机迁移中心新旧机差异统计与 Markdown 换机待办清单导出

## 目标
为换机迁移中心的导入比对流程补齐分类差异统计与中英双语 Markdown 换机待办 Checklist（剪贴板复制 + 0o600 原子导出）。

## 文件边界（`owned_paths`）
- 新建 `crates/appcycle-core/src/migration/report.rs`
- 修改 `crates/appcycle-core/src/migration.rs`（仅增加 2 行声明与重导出，严禁超过 800 行，严禁修改 `lib.rs`）
- 修改 `src/views/migration_actions.rs`（新增复制与导出动作）
- 修改 `src/views/migration_modal.rs`（在导入差异区增加分类统计胶囊与「复制差异清单」「导出 Markdown」按钮）

## 实现步骤
1. **核心层 (`crates/appcycle-core/src/migration/report.rs`)**：
   - 实现 `MigrationDiffSummary`、`summarize_migration_diff`、`format_migration_diff_markdown`、`export_migration_diff_markdown_to_dir` 与 `export_migration_diff_markdown_to_downloads`。
   - 对所有包名、注释与描述执行控制字符与 Markdown 特殊字符清洗，导出文件使用 `write_file_atomic_nofollow` + `0o600` 权限。
2. **UI 层 (`src/views/migration_actions.rs` & `src/views/migration_modal.rs`)**：
   - 在 `migration_actions.rs` 实现 `copy_migration_diff_markdown_action`（复用 `appcycle_core::console_log::copy_text_to_clipboard`）和 `export_migration_diff_markdown_action`（后台导出 + `push_history(HistoryKind::Config, ...)` + Toast）。
   - 在 `migration_modal.rs` 的导入差异区渲染分类差异胶囊及两枚操作按钮，确保中英文深浅色模式均无挤压截断。
3. **测试与门禁**：
   - 在 `crates/appcycle-core/src/migration/report.rs` 编写完整单元测试。
   - 运行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、定向 `cargo test` 与 `./scripts/verify_guards.sh`。

## 验收标准
- 打开换机迁移中心并导入 Brewfile 或 JSON 后，差异区清晰展示已安装 / 缺失可自动安装 / 需手动或 MAS 安装数量。
- 点击「复制差异清单」可将双语 Markdown Checklist 复制到剪贴板；点击「导出 Markdown」可生成 `~/Downloads/AppCycle-Migration-Diff-*.md`（`0o600`）并记录操作历史。
- 所有文件严格 ≤ 800 行，生产代码零 `.unwrap()` / `.expect()` / `panic!()`。
