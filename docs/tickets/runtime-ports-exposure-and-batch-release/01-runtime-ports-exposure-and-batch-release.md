# Ticket: runtime-ports-exposure-and-batch-release-01

## 目标
实现 `docs/specs/runtime-ports-exposure-and-batch-release.md` 规定的端口暴露面安全审计、快筛、`lsof` 复制与安全批量释放闭环。

## 允许修改/新建文件 (`owned_paths`)
- `crates/appcycle-core/src/runtime.rs`（仅增加 `#[path = "runtime/ports_exposure.rs"] pub mod ports_exposure;` 2 行声明）
- `crates/appcycle-core/src/runtime/ports_exposure.rs`（新建，核心分类、汇总、筛选、批量目标去重、`lsof` 生成与单元测试）
- `src/views/runtime_ports_orphans.rs`（最小接线：单行调用暴露面徽章与 `lsof` 按钮，顶部挂载暴露面筛选与批量释放工具条，确保 ≤ 760 行）
- `src/views/runtime_ports_extra.rs`（暴露面筛选状态、汇总胶囊、暴露面徽章、`lsof` 剪贴板动作、两段确认异步批量释放逻辑与单元测试）
- `docs/specs/runtime-ports-exposure-and-batch-release.md`
- `docs/tickets/runtime-ports-exposure-and-batch-release/01-runtime-ports-exposure-and-batch-release.md`

## 实施步骤
1. **Core 引擎**：新建 `crates/appcycle-core/src/runtime/ports_exposure.rs` 并在 `runtime.rs` 声明 `pub mod ports_exposure;`。实现 `PortExposure`、`PortExposureFilter`、`PortExposureSummary`、`BatchPortTarget` 及全部纯函数；在 `#[cfg(test)] mod tests` 补齐边界单测。
2. **UI 扩展 (`runtime_ports_extra.rs`)**：
   - 将 `filtered_listening_port_refs()` 叠加当前 `PortExposureFilter` 过滤，确保导出 Markdown/JSON 与列表显示口径一致；
   - 实现 `render_port_exposure_badge(pt)`、`render_port_lsof_button(pid_port_id, pt, cx)`、`render_ports_exposure_filter_bar(cx)` 与带 5 秒两段武装确认的 `render_ports_batch_release_button(&targets, cx)`；
   - 批量释放后台任务调用 `appcycle_core::runtime::terminate_single_process(t.pid, t.start_tvsec, &t.exe_path, false)`，完成后更新双语 Toast 并触发 `view.trigger_runtime_refresh(cx)`。
3. **视图接线 (`runtime_ports_orphans.rs`)**：
   - 在端口页顶部工具栏接入暴露面筛选胶囊与批量释放按钮；
   - 在 `render_port_row` 中以 `self.render_port_exposure_badge(pt)` 替换原灰底 `bind_addr` 徽章，并在操作区追加 `render_port_lsof_button`。
4. **验证**：
   - 运行 `scripts/verify_guards.sh` 确认全仓 ≤ 800 行、无 `.unwrap()`/`.expect()`/`panic!()`；
   - 运行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core ports_exposure` 与 `cargo test --locked --bin appcycle runtime_ports` 及 `cargo clippy --locked --workspace --all-targets -- -D warnings`。
