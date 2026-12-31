# APFS 本地快照一键创建与 Markdown/JSON 审计导出

## 1. 背景与目标
当前 AppCycle 的 APFS 本地快照模块（`crates/appcycle-core/src/apfs_snapshots.rs`、`src/views/apfs_snapshots_view.rs` 与 `appcycle snapshots` CLI）仅支持列出、瘦身（thin）与删除快照。macOS 重度用户与开发者在执行重大系统/工具链升级或大规模空间清理前，迫切需要一键创建本地 APFS 瞬时快照（`tmutil localsnapshot`）作为零成本“后悔药”，并支持将当前快照清单导出为 Markdown 或 JSON 做审计留档。

本规格在不改动 `roadmap_state.rs` 且零新增外部依赖的前提下，完成：
1. 核心层新增 `create_local_apfs_snapshot()`，以及独立子模块 `apfs_snapshots_report.rs` 提供 Markdown 渲染与 JSON 原子导出；
2. GUI「APFS 快照」Hero 操作栏新增「创建快照」「复制 Markdown」「导出 JSON」三个动作并写入操作历史与 Toast；
3. CLI 扩展 `appcycle snapshots --create [--json]`，支持终端与自动化脚本在变更前一键拍摄快照。

## 2. 功能规格

### 2.1 核心领域层 (`crates/appcycle-core/src/apfs_snapshots.rs` & `apfs_snapshots_report.rs`)
- **创建本地快照**：
  - 新增 `pub fn parse_created_snapshot_date(output: &str) -> Option<String>`：纯函数，从 `tmutil localsnapshot` 标准输出（例如 `Created local snapshot with date: 2026-12-31-204500`）中提取并校验合法的 17 位日期令牌（复用 `is_valid_snapshot_date`）。
  - 新增 `pub fn create_local_apfs_snapshot() -> Result<String, String>`：调用 `/usr/bin/tmutil localsnapshot`（非 macOS 平台返回友好错误），记录 `console_log`，解析生成的日期令牌并返回双语成功提示（如中文 `已创建本地 APFS 快照：2026-12-31 20:45:00` / 英文 `Created local APFS snapshot: 2026-12-31 20:45:00`）；失败时结合 `is_permission_denied` 与 `concise_output` 返回可读错误。
- **报告导出子模块 (`crates/appcycle-core/src/apfs_snapshots_report.rs`)**：
  - 由 `apfs_snapshots.rs` 通过 `#[path = "apfs_snapshots_report.rs"] mod report; pub use report::{export_apfs_snapshots_json, format_apfs_snapshots_markdown};` 重新导出（避免改动 `lib.rs`，并确保 `apfs_snapshots.rs` 严格 ≤ 800 行）。
  - `pub fn format_apfs_snapshots_markdown(report: &ApfsSnapshotsReport, loc: Locale) -> String`：输出包含标题、卷路径、根卷可用空间、快照总数以及 Markdown 表格（时间 / 相对年龄 / 来源 / 快照 ID）；当快照列表为空时给出明确双语空状态说明。
  - `pub fn export_apfs_snapshots_json(report: &ApfsSnapshotsReport) -> Result<PathBuf, String>`：将 `ApfsSnapshotsReport` 以格式化 JSON 原子写入 `~/Downloads/AppCycle-APFS-Snapshots-<YYYYMMDD-HHMMSS>.json`（先写同目录临时文件并设置 `0o600` 权限后 `rename`，使用纯标准库时间戳格式化）。

### 2.2 GUI 接线 (`src/views/apfs_snapshots_view.rs` & `src/i18n/apfs_snapshots.rs`)
- 复用现有 `self.roadmap.apfs_snapshots.busy` 与 `self.run_apfs_mutation`，**不修改 `src/views/roadmap_state.rs`**。
- 新增 `execute_apfs_create(&mut self, cx: &mut Context<Self>)`，调用 `create_local_apfs_snapshot()`，成功后记录 `HistoryKind::Config` 操作历史、刷新快照列表与根卷可用空间并弹 Toast。
- 在 Hero 卡片操作栏中：
  - 新增「创建快照 / Create Snapshot」主按钮（`busy || loading` 时禁用）；
  - 新增「复制 Markdown / Copy Markdown」与「导出 JSON / Export JSON」次级按钮（无 `report` 时禁用；导出 JSON 在后台线程执行并通过 Toast 展示导出路径）；
  - 保持操作按钮使用 `flex_wrap` 避免窄窗溢出。
- 中英双语文案全部收口到 `src/i18n/apfs_snapshots.rs`。

### 2.3 CLI 扩展 (`src/cli_evolution.rs` & `src/i18n/cli.rs`)
- `appcycle snapshots [--create] [--json]`：
  - 校验允许标志为 `&["--create", "--json"]`；
  - 传入 `--create` 时执行 `create_local_apfs_snapshot()`，随后刷新 `list_local_apfs_snapshots()`；`--json` 模式输出包含 `created_message` 与最新 `report` 的结构化 JSON，文本模式打印创建成功提示与最新快照摘要；创建失败返回 `ExitCode::FAILURE`。
  - 在 `src/i18n/cli.rs` 的 `help_text` 中同步补充 `snapshots [--create] [--json]` 说明。

## 3. 安全与质量红线
- 生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- 所有修改与新增的 Rust 文件严格 ≤ 800 行。
- `tmutil` 始终使用绝对路径 `/usr/bin/tmutil`，不经过 shell 拼接。

## 4. 验证标准
- 单元测试覆盖：`parse_created_snapshot_date` 正常/异常/注入输入解析、`format_apfs_snapshots_markdown` 中英文含数据与空列表渲染、`export_apfs_snapshots_json` JSON 序列化结构校验。
- 执行 `./scripts/check.sh` 与 `./scripts/verify_guards.sh` 全绿。
- Zero-Hijack 视觉验收：`--nav cleanup`（中英文深浅色模式）核验 APFS 快照页面按钮排版无溢出。
