# Spec: 运行监控内置防休眠控台 `caffeinate` (`runtime-keep-awake-caffeinate-control`)

## 1. 背景与痛点
macOS 开发者与重度用户在执行长时编译、大型模型下载、视频导出、演示投屏或远程调试时，经常需要临时阻止 Mac 进入睡眠或息屏，往往被迫额外安装 Amphetamine / Caffeine 等独立常驻工具。
AppCycle 已经在「运行监控 → 休眠拦截 (Sleep Blockers)」中实现了 `pmset -g assertions` 实时透视，但目前只能“看谁阻止了休眠”，还不能“主动控制防休眠”。本规格基于 macOS 系统内置的 `/usr/bin/caffeinate` 与 `-w <self_pid>` 父进程绑定机制，在运行监控中补齐「可观测 + 可控制」的原生防休眠控台。

## 2. 目标与边界
- **零外部依赖、零孤儿进程风险**：调用 macOS 原生 `/usr/bin/caffeinate` 并始终附带 `-w <std::process::id()>`，确保即便 AppCycle 异常退出或被强杀，系统也会立即自动释放防休眠断言，绝不留下僵尸 `caffeinate` 进程。
- **灵活时长与作用域**：
  - 时长预设：`15 分钟`、`30 分钟`、`1 小时`、`2 小时`、`持续 (∞)`；
  - 作用域模式：`屏幕 + 系统 (-d -i)` 与 `仅防止系统休眠 (-i)`。
- **实时联动**：
  - 在「运行监控 → 休眠拦截」子页顶部展示紧凑的「防休眠控台」卡片；
  - 一旦防休眠处于激活状态，在「运行监控」顶部子页签栏右侧显示全局状态胶囊（如 `防休眠中 · 29:42` / `Awake · 29:42`）及一键停止 `×` 按钮，切换到任意运行监控子页签都清晰可见；
  - 开启或停止防休眠后自动触发一次休眠拦截列表刷新，让用户直观看到 AppCycle 自身的 `caffeinate` 断言生效与消失。
- **行数控制**：`crates/appcycle-core/src/runtime.rs` 仅新增 1 行 `pub mod keep_awake;`；`src/views/runtime_page.rs`（当前 591 行）仅做轻量挂载，全部控台渲染逻辑收敛在 `src/views/runtime_page/keep_awake.rs`。

## 3. 核心领域层设计 (`crates/appcycle-core/src/runtime/keep_awake.rs`)
在 `crates/appcycle-core/src/runtime.rs` 新增 `pub mod keep_awake;`。

### 3.1 数据模型
- `KeepAwakeDuration` (`Copy, Clone, Debug, PartialEq, Eq, Default`)：
  - `Minutes15` (900s)
  - `Minutes30` (1800s，默认)
  - `Hours1` (3600s)
  - `Hours2` (7200s)
  - `Indefinite` (`None`)
  - 提供 `pub fn seconds(self) -> Option<u64>`、`pub fn all() -> &'static [Self]`、`pub fn label(self, loc: Locale) -> &'static str`。
- `KeepAwakeScope` (`Copy, Clone, Debug, PartialEq, Eq, Default`)：
  - `DisplayAndSystem`（默认，对应 `-d -i`）
  - `SystemOnly`（对应 `-i`）
  - 提供 `pub fn label(self, loc: Locale) -> &'static str`。
- `KeepAwakeStatus` (`Clone, Debug, PartialEq, Eq`)：
  - `pub active: bool`
  - `pub pid: Option<u32>`
  - `pub scope: KeepAwakeScope`
  - `pub duration: KeepAwakeDuration`
  - `pub remaining_secs: Option<u64>`（定时模式下剩余秒数，已到期则为 `Some(0)`，无限模式为 `None`）

### 3.2 公开接口与进程安全
- `pub fn build_caffeinate_args(scope: KeepAwakeScope, duration: KeepAwakeDuration, watch_pid: u32) -> Vec<String>`：
  - 纯函数，便于单测：
    - `DisplayAndSystem` → `["-d", "-i"]`，`SystemOnly` → `["-i"]`；
    - 若 `duration.seconds()` 为 `Some(secs)`，追加 `["-t", secs.to_string()]`；
    - 始终追加 `["-w", watch_pid.to_string()]`。
- `pub fn format_keep_awake_remaining(remaining_secs: Option<u64>, loc: Locale) -> String`：
  - `None` → `"持续" / "Indefinite"`；
  - `Some(s)` → `HH:MM:SS`（≥ 3600s）或 `MM:SS`（< 3600s）。
- 进程会话管理（`OnceLock<Mutex<Option<KeepAwakeSession>>>`）：
  - `pub fn start_keep_awake(scope: KeepAwakeScope, duration: KeepAwakeDuration) -> Result<KeepAwakeStatus, String>`：若已有活跃会话先安全终止并回收，再启动 `/usr/bin/caffeinate`（`stdin/stdout/stderr` 均设为 `Stdio::null()`）。
  - `pub fn stop_keep_awake() -> Result<bool, String>`：若存在活跃子进程则 `kill()` + `wait()` 彻底回收，返回 `Ok(true)`；若未激活则幂等返回 `Ok(false)`。
  - `pub fn current_keep_awake_status() -> KeepAwakeStatus`：检查 `child.try_wait()`，若已自然到期退出则自动清理会话并返回 `active: false`；否则计算当前剩余秒数并返回最新状态。
  - 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()`。

## 4. 桌面端 UI 接线 (`src/views/runtime_page/keep_awake.rs` + `src/views/runtime_page.rs`)
- 在 `src/views/runtime_page.rs` 新增 `#[path = "runtime_page/keep_awake.rs"] mod keep_awake;`。
- 顶部子页签栏 (`render_runtime_sub_toolbar`)：
  - 当 `current_keep_awake_status().active == true` 时，在子页签行右侧渲染紧凑的活跃胶囊（带绿/琥珀色圆点 + 倒计时或 `∞` + 一键 `×` 停止按钮，`whitespace_nowrap` 防折行）。
- `RuntimeSubTab::SleepBlockers` 内容区：
  - 在 `render_runtime_page` 中将 `RuntimeSubTab::SleepBlockers` 包装为垂直容器：顶部渲染 `self.render_keep_awake_control_card(cx)`，下方紧接现有的 `self.render_runtime_sleep_blockers_list(cx)`（无需改动 749 行的 `sleep_blockers.rs`！）。
- `src/views/runtime_page/keep_awake.rs`：
  - 使用 `OnceLock<Mutex<KeepAwakePrefs>>` 记住用户当前选中的 `KeepAwakeScope` 与 `KeepAwakeDuration`；
  - 卡片含：
    - 标题行：「防休眠控台 / Keep-Awake Control」+ 当前状态徽章（未开启 / 已开启 + PID + 剩余时间）；
    - 控制行：5 枚时长预设胶囊 (`15m` / `30m` / `1h` / `2h` / `∞`) + 作用域切换胶囊（`屏幕 + 系统` / `仅系统`）+ 右侧主操作按钮（`开启防休眠 / Start` 或 `停止防休眠 / Stop`）；
    - 开启/停止后记录 `HistoryKind::Config`、弹双语 Toast，并调用 `this.trigger_refresh_sleep_blockers(cx)` 同步刷新下方休眠拦截列表。

## 5. 测试与验收标准
- **Core 单元测试**：
  - `build_caffeinate_args` 覆盖 `DisplayAndSystem` / `SystemOnly` × 定时 / `Indefinite` 组合，确认 `-w <pid>` 始终存在；
  - `format_keep_awake_remaining` 覆盖 0s、65s、3661s、`None` 在中英文下的格式化输出；
  - `stop_keep_awake` 与 `current_keep_awake_status` 在空闲态的幂等安全测试；
  - `KeepAwakeDuration::all()` 5 项秒数与中英文标签完整性校验。
- **UI 单元测试**（在 `src/views/runtime_page/keep_awake.rs` 内 `#[cfg(test)]`）：
  - 校验状态徽章文案格式化与中英文胶囊标签。
- **门禁**：`./scripts/verify_guards.sh`、`cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked` 全绿；所有涉及文件 ≤ 800 行。
