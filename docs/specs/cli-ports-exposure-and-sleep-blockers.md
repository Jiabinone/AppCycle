# 无头 CLI 运行态深度运维：`appcycle ports` 暴露面审计/批量释放与 `appcycle ps --sleep-blockers` 休眠拦截排查

## 1. 背景与痛点
AppCycle 桌面端已具备「本地端口安全暴露审计与一键批量释放」以及「`pmset` 休眠拦截雷达」，但无头 CLI（`src/cli_runtime.rs`）目前仅支持按单端口查杀（`appcycle ports <PORT> --kill`）与进程家族内存/CPU 列表（`appcycle ps`）。开发者在终端、SSH、tmux、Raycast 或自动化脚本中仍无法：
- 一键筛选所有对局域网/全网卡暴露的端口（`0.0.0.0` / `::` / 非回环网卡）并输出 Markdown/JSON 审计报告；
- 一键批量释放所有可安全终止的本地开发端口进程（`--release-dev --yes`）；
- 直接在终端诊断“MacBook 为什么无法休眠/合盖掉电”（`appcycle ps --sleep-blockers`）。

## 2. 目标与范围
基于 `crates/appcycle-core/src/runtime/{ports_exposure.rs, sleep_blockers.rs}` 与 `format_ports_markdown` 现有纯 Rust 领域能力，升级无头 CLI 运行态命令：
1. **`appcycle ports` 暴露面审计与安全批量释放**：
   - 新增筛选选项：
     - `--exposed`：仅保留 `PortExposureFilter::LanExposedOnly`（`LanExposed` 与 `InterfaceBound`）；
     - `--loopback`：仅保留 `PortExposureFilter::LoopbackOnly`（与 `--exposed` 互斥，同时传入报错退出）；
   - 新增输出格式选项：
     - `--markdown`：输出 Markdown 端口暴露审计报告（与 `--json` 互斥，同时传入报错退出）；
     - 默认终端文本输出升级展示暴露面标签（`Loopback` / `LAN 0.0.0.0` / `LAN Bind`）及汇总行（总数 / 局域网暴露数 / 可安全释放进程数）。
   - 新增安全批量释放选项：
     - `--release-dev`：基于 `select_batch_release_targets` 仅提取非受保护的可安全释放开发端口目标（可叠加 `--exposed` / `--loopback` 进一步收窄）；
     - **严格安全护栏**：`--release-dev` 不可与单端口 `<PORT>` 或 `--kill` 同时使用；未传 `--yes` 时必须报错并拒绝执行（给出安全预览提示）；传入 `--yes` 后执行 `terminate_single_process`（支持可选 `--force` 强杀）并等待短暂退出确认，输出 JSON 或中英文逐条释放结果。
2. **`appcycle ps --sleep-blockers` 休眠拦截排查**：
   - 为 `appcycle ps` 新增 `--sleep-blockers`（以及可选组合 `--actionable` 仅看可安全终止的非系统受保护断言）；
   - `--actionable` 仅允许与 `--sleep-blockers` 搭配（单独传入报错）；`--sleep-blockers` 不可与 `--orphans` 同时传入；
   - 支持 `--json`（输出 `SleepBlockersSnapshot` 或过滤后条目 JSON）、`--markdown`（调用 `format_sleep_blockers_markdown`）与默认人类可读终端表格（展示类别、PID、进程名、断言类型、保护状态与原因）。
3. **CLI 帮助与双语对齐**：
   - 在 `src/i18n/cli.rs` 补充 `appcycle ports` 与 `appcycle ps --sleep-blockers` 的中英文帮助文案及参数校验错误文案；
   - 将新增解析、渲染与批量释放执行逻辑抽入独立子模块 `src/cli_runtime_ext.rs`，确保 `src/cli_runtime.rs` 与 `src/i18n/cli.rs` 均严格 ≤ 800 行。
   - 严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`，零新增外部 crate。

## 3. 验收标准
- 单元测试覆盖：
  - `parse_ports_options`：正常解析 `--exposed` / `--loopback` / `--markdown` / `--release-dev --yes --force`、拦截 `--exposed --loopback` 冲突、拦截 `--json --markdown` 冲突、拦截 `--release-dev` 缺 `--yes` 或与 `<PORT>`/`--kill` 冲突；
  - `parse_ps_options`：正常解析 `--sleep-blockers` / `--sleep-blockers --actionable --markdown`、拦截 `--actionable` 单独使用及 `--sleep-blockers --orphans` 冲突；
  - 文本/Markdown 格式化辅助函数与帮助文案中英文包含新子选项断言。
- 通过 `./scripts/verify_guards.sh`、`cargo clippy --locked --workspace --all-targets -- -D warnings` 与 `cargo test --locked --bin appcycle cli`。
