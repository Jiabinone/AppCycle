# Ticket 01: 菜单栏托盘浮窗极客控台升级（秒冻结/解冻、一键全解冻与端口保鲜）

## 目标
为菜单栏托盘浮窗的高占内存应用新增零数据丢失「冻结 / 解冻」与「全部解冻」快捷按钮，并在浮窗激活时按需刷新活跃监听端口。

## 允许修改文件（owned_paths）
- `src/views/tray_popover.rs`
- `src/views/tray_runtime_card.rs`
- `docs/specs/tray-popover-freeze-and-quick-ops.md`
- `docs/tickets/tray-popover-freeze-and-quick-ops/01-tray-popover-freeze-and-quick-ops.md`

## 实现步骤
1. 在 `src/views/tray_runtime_card.rs` 中：
   - 为 `PopoverTopConsumer` 增加 `is_frozen: bool` 字段；
   - 新增纯函数 `select_popover_top_consumers(families: &[AppFamilyUsage]) -> Vec<PopoverTopConsumer>` 与 `count_frozen_families(families: &[AppFamilyUsage]) -> usize`；
   - 更新 `render_tray_runtime_card` 接收 `frozen_family_count: usize`，在 Top 高占应用行渲染紧凑的「冻结 / 解冻」胶囊按钮（调用 `view.action_toggle_freeze_family`），并在 `frozen_family_count > 0` 时渲染「全部解冻 (N)」胶囊按钮（调用 `view.action_thaw_all_families`）；
   - 确保所有按钮具备 `flex_shrink_0()` + `whitespace_nowrap()`，在 364px 宽浮窗中中英文均不溢出或重叠。
2. 在 `src/views/tray_popover.rs` 中：
   - 通过 `select_popover_top_consumers` 与 `count_frozen_families` 填充 `PopoverSnapshot` 并传给 `render_tray_runtime_card`；
   - 新增辅助方法 `ensure_popover_ports_fresh(&self, cx: &mut Context<Self>)`，在 `new` 与 `reset_focus` 时若 `!v.runtime.ports_scanned && !v.runtime.sampling` 则异步触发 `v.refresh_runtime_now(true, cx)`。
3. 在 `src/views/tray_runtime_card.rs` 补充单元测试，覆盖 `select_popover_top_consumers`、`count_frozen_families` 与已有 `select_popover_active_ports`。

## 验收标准
- `cargo fmt --all -- --check` 通过；
- `cargo clippy --locked --workspace --all-targets -- -D warnings` 通过；
- `cargo test --locked --bin appcycle tray_runtime_card` 全绿；
- `tray_popover.rs` 与 `tray_runtime_card.rs` 均严格 ≤ 800 行，无生产 `.unwrap()` / `.expect()` / `panic!()`；
- 合入主仓后需用 Zero-Hijack 复核托盘浮窗与 `--nav runtime` 在中英文、深浅色模式下的渲染排版。
