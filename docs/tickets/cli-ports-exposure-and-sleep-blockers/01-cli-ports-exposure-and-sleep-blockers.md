# Ticket: 无头 CLI 端口暴露审计与休眠拦截排查（cli-ports-exposure-and-sleep-blockers-01）

## 目标
将核心层已有的 `ports_exposure` 与 `sleep_blockers` 领域能力接入无头 CLI（`appcycle ports` 与 `appcycle ps`），完善参数校验、安全护栏、JSON/Markdown 输出与中英文帮助文案。

## 改动范围（owned_paths）
- `src/cli_runtime.rs`（挂载 `#[path = "cli_runtime_ext.rs"] mod cli_runtime_ext;`；扩展 `PsCliOptions` 支持 `sleep_blockers` / `actionable_only`，委托 `cli_runtime_ext` 处理休眠拦截输出与 `ports` 暴露面审计/批量释放；保持 ≤ 550 行）
- `src/cli_runtime_ext.rs`（新建，≤ 450 行：实现 `PortsCliOptions` 解析与冲突校验、暴露面过滤与文本/Markdown 输出、`--release-dev --yes` 安全批量释放闭环、`run_cli_ps_sleep_blockers` 执行与渲染，以及完整单元测试）
- `src/i18n/cli.rs`（更新中英文 `help_text` 与新增选项冲突/安全护栏/摘要文案，严格 ≤ 800 行）

## 关键实现约束
1. **严格复用核心层函数**：
   - `appcycle_core::runtime::ports_exposure::{classify_port_exposure, filter_ports_by_exposure, select_batch_release_targets, summarize_port_exposures, PortExposure, PortExposureFilter}`
   - `appcycle_core::runtime::sleep_blockers::{filter_sleep_blockers, format_sleep_blockers_markdown, scan_sleep_blockers, SleepBlockerFilter}`
   - `appcycle_core::runtime::format_ports_markdown`
2. **安全护栏与无副作用测试**：
   - 所有终端输出字符串经 `sanitize_terminal_text` 净化；
   - `--release-dev` 未携带 `--yes` 时必须拒绝执行并返回 `ExitCode::FAILURE`；
   - 单元测试仅覆盖选项解析、冲突拦截、安全门禁与格式化逻辑，严禁在单测中真实 kill 本机进程。
3. **验证命令**：
   - `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle cli`
   - `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
   - `./scripts/verify_guards.sh`
