# Ticket 01: 本地端口雷达「浏览器直达 + 报告导出」与托盘活跃端口快览

- **ID**: `runtime-ports-open-and-export-01`
- **Spec**: `docs/specs/runtime-ports-open-and-export.md`
- **Complexity**: `standard`
- **Touches UI**: `true`

## 任务清单
1. **核心端口 URL 与报告导出 (`crates/appcycle-core/src/proc_ports.rs`)**
   - 实现 `port_browser_url(port: u16, protocol: PortProtocol, bind_addr: &str) -> Option<String>`。
   - 实现 `format_ports_markdown(ports: &[ListeningPortItem], loc: Locale) -> String`。
   - 实现 `export_ports_json(ports: &[ListeningPortItem]) -> Result<PathBuf, String>`（原子写入 `~/Downloads/AppCycle-Ports-<YYYYMMDD-HHMMSS>.json`，Unix 权限 `0o600`）。
   - 添加覆盖上述逻辑的单元测试。
2. **端口雷达子模块 (`src/views/runtime_ports_extra.rs`, `src/views/runtime_ports_orphans.rs`)**
   - 新建 `src/views/runtime_ports_extra.rs`，封装端口导出栏渲染（「复制 MD」「导出 JSON」）与安全浏览器打开按钮（「打开」），避免 `runtime_ports_orphans.rs` 超出 800 行。
   - 在 `runtime_ports_orphans.rs` 通过 `#[path = "runtime_ports_extra.rs"] mod runtime_ports_extra;` 接入顶部工具栏与单行端口操作区。
3. **托盘浮窗活跃端口快览 (`src/views/tray_runtime_card.rs`, `src/views/tray_popover.rs`)**
   - 在 `PopoverSnapshot` 采集监听端口总数与前 3 个活跃 TCP 端口摘要。
   - 在 `render_tray_runtime_card` 底部新增紧凑活跃端口快览条：点击 `:port` 芯片直接跳转运行监控端口雷达并自动过滤该端口；右侧点击「端口雷达 →」直达端口页。

## 验收与自检
- 运行 `./scripts/check.sh` 与 `./scripts/verify_guards.sh`（严格 ≤ 800 行、无 `.unwrap()`/`.expect()`/`panic!()`）。
- 确认 `git diff` 严格限定在 `owned_paths` 范围内。
