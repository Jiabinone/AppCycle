# Spec: 运行监控休眠拦截雷达（Sleep Blockers Inspector）

## 1. 背景与痛点
macOS 笔记本用户与开发者经常遇到「合盖发烫掉电」「Mac 拒绝自动休眠或息屏」的问题，却很难快速定位元凶（如残留的 `caffeinate`、播放音频的标签页、失控的 Electron 应用或后台守护进程）。系统自带「活动监视器」仅提供隐藏的「防止睡眠」布尔列，既看不到具体断言类型（`PreventUserIdleSystemSleep` / `PreventSystemSleep` / `PreventUserIdleDisplaySleep` / `NoDisplaySleepAssertion`），也看不到持续时长、触发原因与代持 PID（`Created for PID`），更无法一键安全处置。

## 2. 目标与范围
在「运行监控 (`--nav runtime`)」新增第 4 个二级子标签 **休眠拦截 / Sleep Blockers**，提供：
1. **原生 `pmset` 电源断言解析引擎**（零新增外部 crate、无 shell 拼接，直接执行 `/usr/bin/pmset -g assertions`）；
2. **系统级休眠状态汇总 + 进程级断言列表**：展示全局休眠/亮屏拦截态势、按类别筛选（全部 / 阻止系统休眠 / 阻止亮屏 / 可治理）、搜索框联动、PID、进程名、断言类型徽标、原因文案、持续时长与 `Details` / `Created for PID`；
3. **系统进程安全护栏 + 一键安全终止**：通过 `query_pid_live_identity` 与 `is_critical_protected_process`（并额外保护 `powerd`、`WindowServer`、`coreaudiod`、`mds`、`mds_stores`、`backupd`、`loginwindow`、`kernel_task`、`AppCycle` 自身）标记受保护系统进程；仅对非受保护用户进程开放「结束 / Quit」按钮（内部复用 `terminate_single_process` 防 PID 复用 TOCTOU）；
4. **一键复制 Markdown 审计报告**：将当前休眠断言态势与进程清单格式化为标准 Markdown 复制到剪贴板。

## 3. 核心数据结构与接口（`crates/appcycle-core/src/runtime/sleep_blockers.rs`）
在 `crates/appcycle-core/src/runtime.rs` 仅新增 1 行 `pub mod sleep_blockers;`（保持 `runtime.rs` <= 800 行）。

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SleepBlockerCategory {
    SystemSleep,    // PreventUserIdleSystemSleep / PreventSystemSleep / NoIdleSleepAssertion
    DisplaySleep,   // PreventUserIdleDisplaySleep / NoDisplaySleepAssertion
    DiskOrNetwork,  // PreventDiskIdle / NetworkClientActive / ExternalMedia
    BackgroundTask, // BackgroundTask / ApplePushServiceTask / SoftwareUpdateTask
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SleepBlockerFilter {
    #[default]
    All,
    SystemSleep,
    DisplaySleep,
    Actionable, // !protected && pid > 0
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SleepBlockerItem {
    pub pid: u32,
    pub process_name: String,
    pub assertion_type: String,
    pub category: SleepBlockerCategory,
    pub reason: String,
    pub duration_secs: u64,
    pub duration_label: String,
    pub details: Option<String>,
    pub created_for_pid: Option<u32>,
    pub protected: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SleepBlockersSnapshot {
    pub system_sleep_blocked: bool,
    pub display_sleep_blocked: bool,
    pub prevent_system_sleep_count: u32,
    pub prevent_user_idle_system_sleep_count: u32,
    pub prevent_user_idle_display_sleep_count: u32,
    pub items: Vec<SleepBlockerItem>,
}
```

### 核心函数
- `pub fn parse_pmset_assertions(output: &str) -> SleepBlockersSnapshot`
  - 解析 `Assertion status system-wide:` 区块提取全局标志计数（如 `PreventSystemSleep 1`、`PreventUserIdleSystemSleep 1`、`PreventUserIdleDisplaySleep 1`）。
  - 解析 `Listed by owning process:` 区块，兼容真实 macOS 行格式：
    `   pid 87531(caffeinate): [0x0003212e00018928] 02:36:28 PreventUserIdleSystemSleep named: "caffeinate command-line tool"`
  - 解析后续缩进元信息行：`\tDetails: ...` 与 `\tCreated for PID: 87528.`。
  - 将 `HH:MM:SS`（支持 >24h 如 `105:12:03`）解析为 `duration_secs` 与原样 `duration_label`。
  - 按「类别优先级（SystemSleep > DisplaySleep > DiskOrNetwork > BackgroundTask > Other）→ 持续时长降序 → PID 升序」排序。
  - 对未知/畸形行安全跳过，严禁 `.unwrap()` / `.expect()` / `panic!()`。
- `pub fn is_sleep_blocker_protected(pid: u32, process_name: &str, exe_path: &str) -> bool`
  - 复用 `crate::proc_protect::is_critical_protected_process(pid, exe_path, process_name)`，同时保护 `pid == std::process::id()` 及 macOS 核心电源/音频/索引守护进程（`powerd`、`WindowServer`、`coreaudiod`、`mds`、`mds_stores`、`backupd`、`loginwindow`、`kernel_task`、`cloudd`、`apsd`、`bluetoothd`、`runningboardd`）。
- `pub fn scan_sleep_blockers() -> Result<SleepBlockersSnapshot, String>`
  - 直接执行 `Command::new("/usr/bin/pmset").args(["-g", "assertions"])`（非 macOS 或命令失败返回清晰双语错误），解析后对每条 item 用 `query_pid_live_identity(pid)` 补齐 `exe_path` 并计算最终 `protected`。
- `pub fn filter_sleep_blockers<'a>(items: &'a [SleepBlockerItem], filter: SleepBlockerFilter, query: &str) -> Vec<&'a SleepBlockerItem>`
  - 支持按 `SleepBlockerFilter` 与关键词（匹配 `process_name` / `assertion_type` / `reason` / `pid` / `details`）过滤。
- `pub fn format_sleep_blockers_markdown(snap: &SleepBlockersSnapshot, loc: Locale) -> String`
  - 生成带态势摘要与 Markdown 表格的审计报告（转义表格内 `|` 与换行）。

## 4. UI 接线与交互设计
- `src/runtime_actions.rs`（776 行 -> ~779 行）：在 `RuntimeSubTab` 枚举新增 `SleepBlockers` 变体（严格保持 `<= 800` 行）。
- `src/views/runtime_page.rs`（540 行 -> ~575 行）：
  - 在 `render_runtime_page` 的 `match tab` 中新增 `RuntimeSubTab::SleepBlockers => self.render_runtime_sleep_blockers_list(cx)`；
  - 顶部「立即采样 / Sample」按钮在处于 `SleepBlockers` 页签时联动触发 `trigger_refresh_sleep_blockers(cx)`；
  - 在 `render_runtime_sub_toolbar` 中增加第 4 枚页签胶囊「休眠拦截 / Sleep Blockers」（若有活跃断言显示数量角标），点击切换时若尚未加载则自动异步采样。
- `src/views/runtime_page/sleep_blockers.rs`（新建，严格 `<= 550` 行）：
  - 使用模块内 `OnceLock<Mutex<SleepBlockersUiState>>` 缓存最近一次 `SleepBlockersSnapshot`、当前 `SleepBlockerFilter`、`loading`、`error` 与 `busy_pid`，避免膨胀 `RuntimeUiState` 和 `src/runtime_actions.rs`。
  - 顶部态势横幅：
    - 若 `system_sleep_blocked` 或 `display_sleep_blocked` 为真：暖色/警示态提示当前阻止系统休眠与阻止亮屏计数；
    - 否则：绿色健康态提示「当前无活跃休眠拦截，Mac 可正常进入休眠」。
  - 工具条：4 枚筛选胶囊（全部 / 阻止系统休眠 / 阻止亮屏 / 可治理）+ 「刷新 / Refresh」 + 「复制报告 / Copy Report」按钮（全部 `flex_shrink_0` + `whitespace_nowrap`）。
  - 列表项卡片：进程名 + `PID` + 断言类别徽标 + 持续时长徽标；副行展示 `assertion_type`、`reason` 与可选 `Created for PID` / `Details`；右侧对受保护进程显示「系统受保护 / Protected」只读徽标，对可治理进程提供「结束 / Quit」按钮（点击先调用 `query_pid_live_identity(pid)` 校验存活，再后台调用 `terminate_single_process` 并写入 `HistoryKind::Runtime` 与 Toast 提示，随后自动刷新休眠断言列表）。
  - 全量文案通过 `pick_for(loc, zh, en)` 双语严格对齐。

## 5. 验收与红线
- `crates/appcycle-core/src/runtime.rs`、`crates/appcycle-core/src/runtime/sleep_blockers.rs`、`src/runtime_actions.rs`、`src/views/runtime_page.rs`、`src/views/runtime_page/sleep_blockers.rs` 全部 `<= 800` 行；
- 生产代码零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`，零新增外部 crate；
- 单元测试覆盖：真实多行 `pmset -g assertions` 解析（含 `Details`、`Created for PID`、超 24 小时时长、畸形行跳过）、分类与保护进程判定、过滤与搜索、Markdown 转义输出。
