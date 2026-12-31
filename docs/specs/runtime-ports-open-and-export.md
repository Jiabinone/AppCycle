# 本地端口雷达「浏览器直达 + 报告导出」与托盘活跃端口快览

## 1. 背景与目标
AppCycle 的「运行监控 -> 本地端口雷达」已实现零 `lsof` 的内核级端口扫描与一键释放，但开发者高频工作流中仍存在两个明显断层：
1. 看到 `:3000` / `:5173` / `:8080` 等本地 Web/API 监听端口时，无法一键在默认浏览器打开 `http://localhost:<port>`，也无法将当前活跃端口表导出为 Markdown/JSON 供排障或团队共享；
2. 菜单栏快捷状态浮窗（`TrayPopoverView`）目前仅展示内存压力与 Top 2 高占应用，看不到本机正在监听的开发端口，无法从菜单栏一秒定位并跳转端口雷达。

本规格在不改动 `lib.rs`、`views/mod.rs`、`roadmap_state.rs` 及 `src/i18n/runtime.rs` 的前提下，通过独立子模块实现端到端升级。

## 2. 功能规格

### 2.1 核心端口工具与报告导出 (`crates/appcycle-core/src/proc_ports.rs`)
- `pub fn port_browser_url(port: u16, protocol: PortProtocol, bind_addr: &str) -> Option<String>`：
  - 仅对 `PortProtocol::Tcp` 且 `port > 0` 返回浏览器 URL；
  - 对 `0.0.0.0`、`*`、`::`、`127.0.0.1`、`::1` 统一映射为 `http://localhost:{port}`（对 443 / 8443 使用 `https://localhost:{port}`），对具体本机非环回 IPv4 地址（校验仅含数字与点）映射为 `http://{bind_addr}:{port}`，对异常/非安全地址返回 `None`。
- `pub fn format_ports_markdown(ports: &[ListeningPortItem], loc: Locale) -> String`：
  - 生成中英双语 Markdown 端口清单表格（端口 / 协议 / 绑定地址 / 进程 / PID / 内存 / 项目目录或路径），空列表给出清晰提示。
- `pub fn export_ports_json(ports: &[ListeningPortItem]) -> Result<PathBuf, String>`：
  - 将当前端口列表以格式化 JSON 原子写入 `~/Downloads/AppCycle-Ports-<YYYYMMDD-HHMMSS>.json`（Unix `0o600` 权限）。
- 在 `proc_ports.rs` 的 `#[cfg(test)]` 模块中补齐上述函数的完整单元测试。

### 2.2 端口雷达 UI 增强 (`src/views/runtime_ports_orphans.rs` & `src/views/runtime_ports_extra.rs`)
- 为严守 800 行红线（`runtime_ports_orphans.rs` 当前 737 行），新建 `src/views/runtime_ports_extra.rs` 并在 `runtime_ports_orphans.rs` 中以 `#[path = "runtime_ports_extra.rs"] mod runtime_ports_extra;` 引入。
- **顶部工具栏右侧**：在分类筛选芯片同行的右侧区域增加「复制 Markdown / Copy MD」与「导出 JSON / Export JSON」两个紧凑按钮（当前筛选列表为空时禁用；导出 JSON 后台写盘并弹 Toast）。
- **单行端口操作区**：对 `port_browser_url` 返回 `Some(url)` 的 TCP 端口，在「复制地址」旁新增「打开 / Open」按钮，点击通过 `/usr/bin/open` 安全打开对应本地 URL（仅允许 `http://` / `https://` 前缀）并弹轻量提示。
- 所有新增 UI 文案通过 `crate::i18n::pick_for(loc, ...)` 提供完整中英双语。

### 2.3 菜单栏托盘活跃端口快览 (`src/views/tray_popover.rs` & `src/views/tray_runtime_card.rs`)
- 在 `tray_runtime_card.rs` 新增 `PopoverActivePort { pub(crate) port: u16, pub(crate) process_name: String }`。
- `tray_popover.rs` 在读取 `AppCycleView` 快照时，采集 `active_port_count: usize`（全部活跃监听端口数）与 `active_ports: Vec<PopoverActivePort>`（优先选取常见开发端口段或按端口升序取前 3 个 TCP 端口），传给 `render_tray_runtime_card`。
- 在 `render_tray_runtime_card` 底部（当 `active_port_count > 0` 时）渲染一行紧凑的「监听端口 (N)」快览条：
  - 展示最多 3 个可点击 `:port` 小标签（带进程名简写，截断防溢出），点击关闭浮窗、唤醒主窗口并直达「运行监控 -> 本地端口雷达」且自动填入该端口号过滤；
  - 右侧提供「端口雷达 → / Ports →」快捷跳转入口。

## 3. 安全与质量红线
- 生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- 浏览器打开严格校验 URL 仅以 `http://` 或 `https://` 开头且不含控制字符，直接以参数形式传给 `/usr/bin/open`（不经 shell）。
- 所有修改与新增的 Rust 文件严格 ≤ 800 行。

## 4. 验证标准
- 单元测试覆盖：`port_browser_url`（TCP/UDP、443/8443/3000、`0.0.0.0`/`*`/`127.0.0.1`/非法字符）、`format_ports_markdown`（中英双语与空态）、`export_ports_json` 输出校验。
- 运行 `./scripts/check.sh` 与 `./scripts/verify_guards.sh` 全绿。
- Zero-Hijack 视觉验收：`--nav runtime`（中英文深浅色模式）确认端口行按钮与顶部导出栏排版整洁无溢出。
