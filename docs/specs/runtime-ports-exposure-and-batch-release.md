# Spec: 本地端口雷达安全暴露审计与开发端口一键批量释放

## 1. 背景与痛点
当前「运行监控 → 监听端口」页面仅按端口号归类（全部 / Web / 数据库 / 自定义），并将所有 `bind_addr`（`127.0.0.1`、`::1`、`0.0.0.0`、`*`、局域网 IP）以相同的灰底弱标签展示：
1. **安全暴露盲区**：开发者在咖啡厅或办公 Wi-Fi 下启动 Dev Server、数据库、Ollama、Jupyter 等服务时，若误绑定到 `0.0.0.0` / `*` / 非回环网卡地址，局域网设备可直接访问，但界面缺乏直观的「局域网暴露」警示与一键筛选。
2. **多端口释放繁琐**：日常前后端联调（Vite + Next.js + FastAPI + Worker）结束后或遭遇批量 `EADDRINUSE` 端口占用时，只能逐行点击「释放端口」。
3. **终端排障衔接缺失**：开发者常需在终端进一步用 `lsof -nP -iTCP:<port> -sTCP:LISTEN` 查看详细套接字连接状态，目前需手敲命令。

## 2. 目标与范围
### 核心领域层 (`crates/appcycle-core/src/runtime/ports_exposure.rs`)
在 `crates/appcycle-core/src/runtime.rs` 中仅增加 2 行模块声明（`#[path = "runtime/ports_exposure.rs"] pub mod ports_exposure;`），全部核心逻辑收口于独立子模块：
1. **暴露面分类枚举**：
   - `PortExposure`: `Loopback`（`127.0.0.1`、`127.*`、`::1`、`localhost`）、`LanExposed`（`0.0.0.0`、`*`、`::`、`[::]`）、`InterfaceBound`（其余具体非回环网卡 IP，如 `192.168.x.x` / `10.x.x.x` / `fe80::...`）。
   - `classify_port_exposure(bind_addr: &str) -> PortExposure`（纯函数，大小写/空白/方括号容错）。
2. **筛选与汇总**：
   - `PortExposureFilter`: `All`, `LanExposedOnly`（含 `LanExposed` 与 `InterfaceBound` 任何非回环监听）, `LoopbackOnly`。
   - `PortExposureSummary { total, loopback_count, lan_exposed_count, interface_bound_count, releasable_process_count }`。
   - `summarize_port_exposures(ports: &[ListeningPortItem]) -> PortExposureSummary`（`releasable_process_count` 按 `(pid, start_tvsec)` 去重并严格排除 `is_protected == true`）。
   - `filter_ports_by_exposure<'a>(ports: &[&'a ListeningPortItem], filter: PortExposureFilter) -> Vec<&'a ListeningPortItem>`。
3. **安全批量释放目标提取**：
   - `BatchPortTarget { pid: u32, start_tvsec: u64, exe_path: String, process_name: String, ports: Vec<u16> }`。
   - `select_batch_release_targets(ports: &[&ListeningPortItem]) -> Vec<BatchPortTarget>`：
     - 严格过滤 `pt.is_protected == false` 且 `pt.pid > 0`；
     - 按 `(pid, start_tvsec)` 合并同一进程占用的多个端口（端口升序去重），避免对同一进程重复发信号。
4. **终端排障命令生成**：
   - `format_port_lsof_command(port: u16, protocol: PortProtocol) -> String`：
     - TCP 返回 `lsof -nP -iTCP:<port> -sTCP:LISTEN`；
     - UDP 返回 `lsof -nP -iUDP:<port>`。

### 桌面端 UI (`src/views/runtime_ports_extra.rs` + `src/views/runtime_ports_orphans.rs`)
1. **模块局部状态（不改动 `AppCycleView` / `roadmap_state.rs`）**：
   - 在 `runtime_ports_extra.rs` 中用 `AtomicU8` 保存当前 `PortExposureFilter`；用 `LazyLock<Mutex<Option<(String, Instant)>>>` 保存批量释放二次确认武装态（5 秒自动过期，key 包含当前筛选模式与目标进程数）。
2. **端口工具栏升级**：
   - 在端口页顶部操作栏左侧/下方增加暴露面快筛胶囊：`全部暴露面 / All`、`仅局域网暴露 (N) / LAN Exposed (N)`、`仅本机回环 (N) / Loopback (N)`；当存在 `LanExposed` 时以醒目 `warning` 色突出计数。
   - 在右侧导出操作区旁增加 **「批量释放 (N) / Release (N)」** 按钮（仅当当前筛选结果存在可释放非保护进程时启用）：
     - 首次点击进入二次确认武装态（按钮转为 `warning`/`danger` 高亮：「确认释放 N 个进程？/ Confirm Release N?」）；
     - 5 秒内再次点击后，在后台线程逐个调用 `appcycle_core::runtime::terminate_single_process(pid, start_tvsec, &exe_path, false)`（优雅 `SIGTERM`，严格校验 `start_tvsec` 防 PID 复用）；
     - 完成后 Toast 汇总成功/失败进程数，并自动触发 `self.trigger_runtime_refresh(cx)` 刷新列表。
3. **单行暴露面语义徽章与 `lsof` 复制**：
   - 将原单调灰底 `pt.bind_addr` 徽章升级为语义徽章：
     - `LanExposed`：`warning_soft` 背景 + `warning` 文字，显示 `LAN · <bind_addr>`（中文 `局域网 · <bind_addr>`）；
     - `InterfaceBound`：`accent_soft` 背景 + `accent_text` 文字，显示 `网卡 · <bind_addr>` / `NIC · <bind_addr>`；
     - `Loopback`：保持克制 `surface_elevated` / `text_subtle`。
   - 行尾新增轻量「`lsof`」按钮，点击复制 `format_port_lsof_command(pt.port, pt.protocol)` 到剪贴板并弹双语 Toast。

## 3. 非目标与安全红线
- 不引入任何外部 crate，不修改 `src/cli.rs` 或 `crates/appcycle-core/src/proc_ports.rs`。
- 批量释放**仅发送优雅 `SIGTERM`**（绝不批量 `SIGKILL`），且严格跳过 `is_protected == true` 进程并校验 `start_tvsec`。
- 生产代码禁止 `.unwrap()` / `.expect()` / `panic!()` / `xattr`，所有文件严格 ≤ 800 行。

## 4. 验收标准
- `crates/appcycle-core/src/runtime/ports_exposure.rs` 覆盖 `classify_port_exposure`（IPv4/IPv6/通配/带括号/非回环网卡）、`summarize_port_exposures`、`filter_ports_by_exposure`、`select_batch_release_targets`（保护进程排除 + 同 PID 多端口去重合并）、`format_port_lsof_command` 全套单测。
- 中英文文案双语对齐，按钮均带 `whitespace_nowrap()` 防止窄窗折行。
- `./scripts/verify_guards.sh` 与 `cargo clippy` / `cargo test` 全绿。
