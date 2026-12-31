# Ticket 01: 运行监控实时内存/Swap/CPU 趋势迷你图（Sparklines）与峰值回溯

- **ID**: `runtime-memory-cpu-telemetry-sparklines-01`
- **Spec**: `docs/specs/runtime-memory-cpu-telemetry-sparklines.md`
- **Owned Paths**:
  - `crates/appcycle-core/src/runtime.rs`
  - `crates/appcycle-core/src/runtime/telemetry_history.rs`
  - `src/runtime_actions.rs`
  - `src/views/runtime_page.rs`
  - `src/views/runtime_page/telemetry_sparkline.rs`

## 实施清单
1. **Core 层 (`crates/appcycle-core/src/runtime/telemetry_history.rs`)**：
   - 在 `crates/appcycle-core/src/runtime.rs` 仅新增 `pub mod telemetry_history;`（确保 `runtime.rs` ≤ 770 行）。
   - 实现 `TelemetryPoint`、`TrendDirection`、`TelemetrySummary`、`TelemetryHistory`（上限 36 点 `VecDeque`）。
   - 实现 `push_snapshot`、`push_memory_only`、`points`、`summary`、`format_telemetry_markdown(loc)`，安全处理 `total_bytes == 0`、`NaN`/`inf` 与空历史。
   - 编写完整单元测试（缓冲裁剪、趋势判定、压力计数、双语 Markdown 输出）。
2. **采样接线 (`src/runtime_actions.rs`)**：
   - 仅在 `refresh_runtime_now` 写回新 `RuntimeSnapshot` 处增加 1 行 `crate::views::runtime_page::telemetry_sparkline::record_runtime_snapshot(&s);`，以及在待机内存探针更新 `view.runtime.snapshot.memory = mem;` 处增加 1 行 `record_memory_probe(mem);`（保持 `runtime_actions.rs` ≤ 785 行）。
3. **UI 微柱状图组件 (`src/views/runtime_page/telemetry_sparkline.rs` & `src/views/runtime_page.rs`)**：
   - 在 `src/views/runtime_page.rs` 声明 `pub(crate) mod telemetry_sparkline;`，并将 3 组微柱状图接入 `render_runtime_overview_cards` 对应三联卡底部。
   - 在 `telemetry_sparkline.rs` 实现 `thread_local!` 历史状态管理、归一化柱高计算纯函数 `normalize_bar_heights`、纯 GPUI `22px` 微柱状 Sparkline 渲染（按内存压力/Swap 阈值/CPU 负载动态着色）与紧凑双语峰值/趋势脚标，以及「复制趋势 / Copy Trend」快捷按钮与剪贴板 Toast 闭环。
   - 补充 `normalize_bar_heights` 等纯逻辑单元测试。

## 验收与自检命令
- `./scripts/verify_guards.sh`
- `cargo test --locked -p appcycle-core telemetry_history`
- `cargo test --locked --bin appcycle telemetry_sparkline`
- `./scripts/check.sh`
