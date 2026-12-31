# Ticket 01: 软件更新中心多选定向批量升级与跳过运行中应用

- **ID**: `updates-selective-batch-and-skip-running-01`
- **Spec**: `docs/specs/updates-selective-batch-and-skip-running.md`
- **Owned Paths**:
  - `crates/appcycle-core/src/updates_report.rs`
  - `crates/appcycle-core/src/updates_report/plan.rs`
  - `src/views/updates_page.rs`
  - `src/views/updates_page/batch_bar.rs`
  - `docs/specs/updates-selective-batch-and-skip-running.md`
  - `docs/tickets/updates-selective-batch-and-skip-running/01-updates-selective-batch-and-skip-running.md`

## 实施步骤
1. **核心定向升级规划层**
   - 新建 `crates/appcycle-core/src/updates_report/plan.rs`：
     - 实现 `update_selection_key`、`is_update_app_running`、`is_selective_batch_upgradable`、`SelectiveUpgradePlan`、`build_selective_upgrade_plan` 与 `collect_safe_selectable_keys`；
     - 编写完整单元测试（至少 6 个用例覆盖运行中匹配、跳过分流、跨源分组、不支持项提示、安全一键勾选与空输入）。
   - 在 `crates/appcycle-core/src/updates_report.rs` 顶部添加 `#[path = "updates_report/plan.rs"] pub mod plan;`（确认 ≤ 800 行）。
2. **UI 多选批量条与调度接线**
   - 新建 `src/views/updates_page/batch_bar.rs`：
     - 采用模块内轻量状态保存 `select_mode`、`skip_running` 与 `selected_keys: HashSet<String>`，不修改 `src/app_view.rs`；
     - 实现筛选胶囊（跳过运行中、多选开关）、批量操作条（勾选安全可升级、升级选中、忽略选中、清空）、卡片左侧复选框及运行中徽标；
     - 实现 `start_selective_batch_upgrade`（串行执行 `brew_items` + `toolchain_items`，复用 `upgrading_all` 与 `batch_upgrade_progress`，完成后写 `HistoryKind::Update` 并提示汇总/跳过原因）和 `batch_ignore_selected_updates`；
     - 全量中英文双语与深浅色主题适配，按钮均加 `whitespace_nowrap()`。
   - 在 `src/views/updates_page.rs` 最小接线（引入 `batch_bar`、在筛选栏和卡片行挂载委托渲染，控制主文件严格 ≤ 800 行）。
3. **验证门禁**
   - 运行 `./scripts/verify_guards.sh`；
   - 运行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings` 与 `cargo test --locked -p appcycle-core updates_report`、`cargo test --locked --bin appcycle`。
