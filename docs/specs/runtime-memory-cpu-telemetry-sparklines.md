# Spec: 运行监控实时内存/Swap/CPU 趋势迷你图（Sparklines）与峰值回溯

## 1. 背景与痛点
当前「运行监控（Runtime）」顶部三联实时态势卡（统一内存压力、交换内存 Swap、活跃负载拓扑）仅展示当前单帧瞬时数值与静态进度条。面对 Apple Silicon Mac 上突发的内存泄漏、Swap 爬升或后台进程 CPU 飙高，用户无法直观判断「负载正在持续爬升还是已经回落」「刚刚峰值冲到了多少」，缺少类似原生 Activity Monitor / iStat Menus 的时间轴微趋势感知。

## 2. 目标与范围
在不引入任何外部图表 crate、不增加后台轮询功耗的前提下：
1. **Core 环形采样缓冲与统计引擎（`crates/appcycle-core/src/runtime/telemetry_history.rs`）**：
   - 定义 `TelemetryPoint`：
     - `epoch_secs: u64`
     - `mem_used_ratio: f32`（clamp 至 `0.0..=1.0`）
     - `mem_used_bytes: u64`
     - `mem_total_bytes: u64`
     - `swap_used_bytes: u64`
     - `swap_total_bytes: u64`
     - `total_cpu_pct: f32`（所有家族 `total_cpu_pct` 之和，clamp `>= 0.0`）
     - `pressure: MemoryPressure`
   - 定义 `TrendDirection`：`Rising` / `Steady` / `Falling`（比较末段均值与前段均值，采用抗抖动死区阈值，如内存占比 `±0.02`、CPU `±5.0%`、Swap `±64 MiB`）。
   - 定义 `TelemetryHistory`（固定上限 `MAX_POINTS = 36` 的 `VecDeque<TelemetryPoint>`）：
     - `push_snapshot(&mut self, snap: &RuntimeSnapshot, epoch_secs: u64)`：当 `snap.memory.total_bytes == 0` 时忽略无效采样；若超过上限自动弹出最旧点；
     - `push_memory_only(&mut self, mem: SystemMemorySnapshot, epoch_secs: u64)`：用于待机轻量探针（`total_cpu_pct` 沿用上一采样或 `0.0`）；
     - `summary(&self) -> TelemetrySummary`：计算样本数、内存峰值占比与趋势方向、Swap 峰值字节与趋势方向、CPU 当前值/峰值/均值与趋势方向、是否出现过 `Warning`/`Critical` 压力；
     - `format_telemetry_markdown(&self, loc: Locale) -> String`：输出结构化双语 Markdown 趋势诊断摘要（含时间跨度、样本数、内存/Swap/CPU 当前与峰值、趋势方向）。
2. **UI 原生微柱状 Sparkline 与三联卡增强（`src/views/runtime_page/telemetry_sparkline.rs`）**：
   - 通过模块内 `thread_local!` 持有 `TelemetryHistory`，对外暴露 `record_runtime_snapshot(snap)` 与 `record_memory_probe(mem)`；
   - 在 `src/runtime_actions.rs` 的采样写回路径和待机内存探针路径各接入 1 行记录调用；
   - 渲染零依赖纯 GPUI 微柱状 Sparkline（固定高度 `22px`，最多 36 根等宽圆角细柱，不足时右对齐填充淡底轨，单柱按压力/阈值自动着色：正常绿/主色、告警琥珀、危急红）；
   - 分别嵌入 `runtime_page.rs` 顶部三联卡底部：
     - **统一内存压力卡**：内存占比 Sparkline + 右侧紧凑摘要 `Peak xx% · ↑/→/↓`（双语）；
     - **交换内存 (Swap) 卡**：Swap 占用 Sparkline（动态缩放基准 `max(swap_total, peak_swap, 512 MiB)`，全程 0 B 时展示平滑基线）+ `Peak x.x GB`；
     - **活跃负载拓扑卡**：总 CPU% Sparkline（动态缩放基准 `max(peak_cpu, 100.0)`）+ `CPU xx% · Peak xx%`；
   - 在 `runtime_page.rs` 的「活跃负载拓扑」卡或头部摘要行提供轻量「复制趋势 / Copy Trend」小按钮（有 ≥1 条样本时可用），一键将 `format_telemetry_markdown` 写入剪贴板并 Toast 提示。

## 3. 安全与约束
- **严格零新增依赖**：纯 `std::collections::VecDeque` + GPUI 原生 `div` 布局渲染。
- **行数红线**：`crates/appcycle-core/src/runtime.rs`（766 行）仅增加 1–2 行 `pub mod telemetry_history;`；`src/runtime_actions.rs`（777 行）仅增加 2 行记录调用；所有新增逻辑独立落在 `telemetry_history.rs` 与 `telemetry_sparkline.rs`。
- **生产代码安全**：零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`；对 `NaN` / `inf` / 除零做安全 clamp。
- **双语与主题**：全部标签、方向符号与 Toast 完整适配 `zh-Hans` / `en` 与 Dark / Light 主题，所有数值行使用 `whitespace_nowrap()` 防止窄窗折行。

## 4. 验收标准
- `TelemetryHistory` 单测覆盖：无效全零快照过滤、环形缓冲超 36 条 FIFO 淘汰、上升/平稳/回落趋势判定、NaN/负值安全钳位、中英文 Markdown 趋势摘要生成。
- `telemetry_sparkline` 归一化柱高纯函数单测覆盖：全零序列、单点序列、动态缩放上限与边界值。
- `./scripts/verify_guards.sh` 与 `./scripts/check.sh` 全部通过。
- `--nav runtime`（zh-Hans / en、dark / light）三联卡内微柱状图清晰对齐、无溢出或重叠。
