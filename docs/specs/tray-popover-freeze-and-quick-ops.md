# 菜单栏托盘浮窗极客控台升级：高占应用秒冻结/解冻、一键全解冻与端口实时保鲜规格书

## 1. 背景与痛点
- 菜单栏托盘浮窗（`TrayPopoverView`，364×548）是 macOS 重度用户最高频的快捷运维入口。
- 当前托盘内的「统一内存」卡片仅给 Top 2 高占应用提供了「退出 / Quit」按钮：用户在开会、编译或内存吃紧时，往往不想直接退出浏览器/IDE 导致丢失几十个标签页或现场，而希望直接从菜单栏一键 **SIGSTOP 冻结 / SIGCONT 解冻**。
- 此外，若用户未曾打开过主窗口的「运行监控 -> 监听端口」页，`v.runtime.snapshot.ports` 保持未扫描状态，导致托盘浮窗中的「监听端口」快览区长期空白。

## 2. 目标与范围
1. **托盘快照扩展（`src/views/tray_popover.rs`）**：
   - 保持 `tray_popover.rs` 精简（严格 ≤ 800 行，改动控制在 ~25 行以内）。
   - 为 `PopoverTopConsumer` 增加 `is_frozen: bool` 字段（来自 `f.is_frozen()`）。
   - 在 `PopoverSnapshot` 中新增 `frozen_family_count: usize`（统计当前 `v.runtime.snapshot.families` 中 `is_frozen()` 为 `true` 的家族数量）。
   - 扩展 `TrayPopoverView::new` 与 `reset_focus`：当浮窗弹出/重新获得焦点时，若主实体存在且 `!v.runtime.ports_scanned && !v.runtime.sampling`，轻量触发一次 `v.refresh_runtime_now(true, cx)`，确保托盘浮窗无需先开主窗口也能实时展示开发监听端口。
2. **托盘内存卡片秒冻结/解冻与全部解冻（`src/views/tray_runtime_card.rs`）**：
   - 在每条 Top 高占应用行右侧操作区，在「退出 / Quit」左侧新增紧凑的 **「冻结 / 解冻」（Freeze / Thaw）** 胶囊按钮：
     - 未冻结时显示「冻结 / Freeze」（悬停高亮 `p.accent_soft` / `p.accent`）；
     - 已冻结时显示「解冻 / Thaw」（常亮 `p.accent_soft` / `p.accent_text`），并在应用名旁或状态上清晰体现已冻结态；
     - 点击直接调用主实体既有的 `view.action_toggle_freeze_family(family_key, cx)`（无需改动 `runtime_actions.rs` 或 `runtime.rs`）。
   - 当 `frozen_family_count > 0` 时，在卡片顶部或运行监控链接左侧展示紧凑的 **「全部解冻 (N) / Thaw All (N)」** 胶囊按钮，点击直接调用主实体既有的 `view.action_thaw_all_families(cx)`，避免用户遗忘被冻结应用。
   - 严格保障 364px 窄浮窗排版：所有按钮加 `flex_shrink_0()` 与 `whitespace_nowrap()`，应用名容器保留 `flex_1()`、`min_w(px(0.0))`、`overflow_hidden()`，中英文深浅色均不截断重叠。
3. **纯函数与单元测试（`src/views/tray_runtime_card.rs`）**：
   - 提取纯函数 `select_popover_top_consumers`（挑选非受保护、内存 > 0 的 Top 2 家族并透出 `is_frozen`）与 `count_frozen_families`，并补充单元测试覆盖冻结计数、受保护过滤与中英文按钮文案。

## 3. 安全与技术红线
- 严禁触碰 `src/views/runtime_page.rs`、`src/views/runtime_family_row.rs`、`src/views/roadmap_state.rs`、`crates/appcycle-core/src/runtime.rs` 等在途文件（仅只读调用已有公开方法）。
- 零新增外部 crate；生产代码严禁 `.unwrap()` / `.expect()` / `panic!()`。
- `tray_popover.rs` 与 `tray_runtime_card.rs` 均须严格 ≤ 800 行。
