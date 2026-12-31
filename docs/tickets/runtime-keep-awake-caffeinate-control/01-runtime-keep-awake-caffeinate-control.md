# Ticket 01: 运行监控内置防休眠控台 `caffeinate` (`runtime-keep-awake-caffeinate-control-01`)

## 目标
实现 `docs/specs/runtime-keep-awake-caffeinate-control.md`：在 `appcycle-core::runtime::keep_awake` 实现基于 `/usr/bin/caffeinate -w <self_pid>` 的安全防休眠控制器，并在「运行监控」接入紧凑控台卡片与跨子页签活跃状态胶囊。

## 严格边界 (`owned_paths`)
仅允许新增或修改以下文件：
- `crates/appcycle-core/src/runtime.rs`（仅新增 `pub mod keep_awake;` 1 行）
- `crates/appcycle-core/src/runtime/keep_awake.rs`（新建，建议 ≤ 320 行）
- `src/views/runtime_page.rs`（挂载子模块、状态胶囊与 SleepBlockers 顶部控台卡片，总行数 ≤ 640）
- `src/views/runtime_page/keep_awake.rs`（新建，建议 ≤ 420 行）
- `docs/specs/runtime-keep-awake-caffeinate-control.md`
- `docs/tickets/runtime-keep-awake-caffeinate-control/01-runtime-keep-awake-caffeinate-control.md`

## 实现步骤
1. **Core 层 (`crates/appcycle-core/src/runtime/keep_awake.rs`)**：
   - 定义 `KeepAwakeDuration`、`KeepAwakeScope`、`KeepAwakeStatus`。
   - 实现纯函数 `build_caffeinate_args(scope, duration, watch_pid)` 与 `format_keep_awake_remaining(remaining_secs, loc)`。
   - 实现全局 `OnceLock<Mutex<Option<KeepAwakeSession>>>` 进程管理器：`start_keep_awake`、`stop_keep_awake`、`current_keep_awake_status`；确保子进程 `Stdio::null()` 且 `try_wait()` 自动回收已到期子进程，严禁 `.unwrap()` / `.expect()` / `panic!()`。
   - 在 `crates/appcycle-core/src/runtime.rs` 导出 `pub mod keep_awake;`。
   - 编写完整纯逻辑单元测试（避免在单测中残留真实后台进程）。
2. **UI 层 (`src/views/runtime_page/keep_awake.rs` + `src/views/runtime_page.rs`)**：
   - 在 `src/views/runtime_page.rs` 中声明 `#[path = "runtime_page/keep_awake.rs"] mod keep_awake;`。
   - 在 `render_runtime_sub_toolbar` 中接入 `self.render_keep_awake_active_pill(cx)`（仅当激活时显示，含倒计时与一键停止 `×`）。
   - 在 `render_runtime_page` 的 `RuntimeSubTab::SleepBlockers` 分支，将 `self.render_keep_awake_control_card(cx)` 置于 `self.render_runtime_sleep_blockers_list(cx)` 之上（保持 `flex_1 min_h(0)` 滚动正常）。
   - 在 `src/views/runtime_page/keep_awake.rs` 实现预设时长胶囊、作用域切换胶囊、启停按钮、历史记录写入（`HistoryKind::Config`）、双语 Toast 以及启动/停止后联动 `this.trigger_refresh_sleep_blockers(cx)`。
   - 编写 UI 文案与状态格式化单元测试。

## 验证清单
- [ ] `./scripts/verify_guards.sh` 通过（无超 800 行文件，生产代码无 `.unwrap()` / `.expect()` / `panic!()` / `xattr`）
- [ ] `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`
- [ ] `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
- [ ] `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core keep_awake`
- [ ] `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle keep_awake`
- [ ] 视觉验收视图：`--nav runtime`（中英文 + 深浅色）
