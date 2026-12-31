# Spec: macOS 系统维护与一键修复工具箱 (`settings-macos-maintenance-toolkit`)

## 1. 背景与痛点
macOS 开发者与重度用户在日常使用中频繁遇到以下系统级小故障：
- 切换 VPN / 修改 `/etc/hosts` 后 DNS 缓存未刷新；
- 「打开方式 (Open With)」右键菜单出现大量重复或已卸载应用残留条目（LaunchServices 索引过期）；
- 访达（Finder）快速查看（QuickLook）缩略图空白或卡死；
- 浏览器、Figma 或 Office 出现字体渲染错乱（用户字体缓存损坏）；
- Finder / Dock 图标或窗口偶发卡死需要安全重启。

用户目前不得不记忆或搜索冗长的终端命令（`dscacheutil`、`lsregister`、`qlmanage`、`atsutil`、`killall`），或额外安装重量级第三方维护软件。本规格在 AppCycle「设置 → 常规与外观」中提供透明、轻量、无需管理员提权（Zero-Admin）的原生 macOS 系统维护工具箱。

## 2. 目标与边界
- **零外部依赖、零管理员提权**：仅调用 macOS 内置绝对路径系统工具，不触发 `sudo` 弹窗。
- **命令完全透明**：每项任务均展示只读等宽命令预览并提供「复制命令 / Copy Cmd」按钮，极客用户可随时审查或自行在终端运行。
- **分级安全护栏**：
  - `SafeNoAdmin` 类任务（DNS 缓存、QuickLook 缓存、LaunchServices 用户域重建、用户字体缓存）点击即可异步执行；
  - `BriefUiRestart` 类任务（重启 Finder、重启 Dock）必须经过**行内两步确认**（「确认重启 / Confirm」+「取消 / Cancel」），防止误触打断当前桌面窗口操作。
- **严格行数红线**：`src/views/settings_page.rs` 当前已 787 行，本需求仅允许在其中增加 **1 行** `.child(self.render_maintenance_toolkit_card(cx))`，所有 UI 与状态逻辑必须独立收敛于 `src/views/settings_maintenance.rs`。

## 3. 核心领域层设计 (`crates/appcycle-core/src/maintenance.rs`)
在 `crates/appcycle-core/src/lib.rs` 中新增 `pub mod maintenance;`。

### 3.1 数据模型
- `MaintenanceTaskId` (`Copy, Clone, Debug, PartialEq, Eq, Hash`)：
  1. `FlushDnsCache` — 刷新 DNS 缓存：`/usr/bin/dscacheutil -flushcache`
  2. `ResetQuickLook` — 重置快速查看缓存：依次执行 `/usr/bin/qlmanage -r` 与 `/usr/bin/qlmanage -r cache`
  3. `RebuildLaunchServices` — 重建「打开方式」索引：`/System/Library/Frameworks/CoreServices.framework/Versions/A/Frameworks/LaunchServices.framework/Versions/A/Support/lsregister -kill -r -domain local -domain user`
  4. `ClearUserFontCache` — 清理用户字体缓存：`/usr/bin/atsutil databases -removeUser`
  5. `RestartFinder` — 重启访达 (Finder)：`/usr/bin/killall Finder`
  6. `RestartDock` — 重启程序坞 (Dock)：`/usr/bin/killall Dock`
- `MaintenanceRisk` (`Copy, Clone, Debug, PartialEq, Eq`)：
  - `SafeNoAdmin`
  - `BriefUiRestart`
- `MaintenanceStep`：
  - `pub program: &'static str`（必须为 `/` 开头的绝对路径）
  - `pub args: &'static [&'static str]`
- `MaintenanceTaskSpec`：
  - `pub id: MaintenanceTaskId`
  - `pub risk: MaintenanceRisk`
  - `pub title_zh: &'static str`, `pub title_en: &'static str`
  - `pub desc_zh: &'static str`, `pub desc_en: &'static str`
  - `pub steps: &'static [MaintenanceStep]`
- `MaintenanceRunResult` (`Clone, Debug, PartialEq, Eq`)：
  - `pub task_id: MaintenanceTaskId`
  - `pub success: bool`
  - `pub exit_code: Option<i32>`
  - `pub duration_ms: u64`
  - `pub message: String`（面向用户的双语摘要，不暴露开发者调试栈）
  - `pub stderr_snippet: Option<String>`（截断至 ≤ 240 字符且清洗控制字符）

### 3.2 公开接口
- `pub fn all_maintenance_tasks() -> &'static [MaintenanceTaskSpec]`
- `pub fn find_maintenance_task(id: MaintenanceTaskId) -> &'static MaintenanceTaskSpec`
- `pub fn format_task_command_preview(spec: &MaintenanceTaskSpec) -> String`（多步命令以 ` && ` 拼接）
- `pub fn run_maintenance_task(id: MaintenanceTaskId) -> MaintenanceRunResult`（串行执行 `spec.steps`，任一步骤失败立即中止并返回错误摘要；生产代码严禁 `.unwrap()` / `.expect()` / `panic!()`）

## 4. 桌面端 UI 接线 (`src/views/settings_maintenance.rs`)
- 在 `src/views/mod.rs` 注册 `mod settings_maintenance;`。
- 在 `src/views/settings_page.rs` 的 `settings-scroll` 中「配置档案备份卡片」之后、「维护与关于卡片」之前插入 1 行 `.child(self.render_maintenance_toolkit_card(cx))`。
- `src/views/settings_maintenance.rs`：
  - 模块内使用 `OnceLock<Mutex<MaintenanceUiState>>` 维护：
    - `running: Option<MaintenanceTaskId>`（单次互斥执行，防止连点并发）
    - `pending_confirm: Option<MaintenanceTaskId>`（用于 `BriefUiRestart` 项的行内确认）
    - `last_runs: HashMap<MaintenanceTaskId, (bool, String, String)>`（成功状态、简短摘要、本地时间 `HH:MM:SS`）
  - 卡片视觉采用与 `settings_profile.rs` / `settings_group` 一致的克制原生风格：
    - 顶栏标题：「系统维护工具箱 / System Maintenance Toolkit」+ 副文案说明无需管理员密码即可修复常见系统缓存与界面故障。
    - 任务列表（每项一行，分隔线清晰，深浅色对比度良好）：
      - 左侧：任务标题 + 风险徽章（`无需管理员 / No Admin` 中性绿/灰徽章，或 `短暂重启界面 / Brief UI Restart` 柔和警示徽章）+ 简洁说明 + 等宽命令预览（截断防溢出）；若已执行过则展示最近一次执行状态徽章（如 `✓ 已完成 14:20` / `✗ 失败`）。
      - 右侧：`whitespace_nowrap` 操作按钮组：「复制命令 / Copy Cmd」+「执行 / Run」（或 `BriefUiRestart` 确认态下的「确认重启 / Confirm」+「取消 / Cancel」）。
  - 执行完成后：
    - 更新 `last_runs` 状态并 `cx.notify()`；
    - 成功时写入 `self.push_history(HistoryKind::Clean, title, detail, Some(duration_label))`；
    - 弹出双语 Toast。

## 5. 测试与验收标准
- **Core 单元测试**（绝不在单测中真实触发 `killall Finder/Dock` 或修改宿主缓存）：
  - 校验全部 6 项任务 ID 唯一且可由 `find_maintenance_task` 命中；
  - 校验所有 `MaintenanceStep.program` 均为绝对路径且无空参数；
  - 校验 `format_task_command_preview` 对单步与双步（`ResetQuickLook`）输出精确格式；
  - 校验所有中英文标题、描述非空且无截断占位符；
  - 校验 stderr 清洗/截断辅助函数正确过滤控制字符并限制长度。
- **UI 逻辑单元测试**（在 `src/views/settings_maintenance.rs` 内 `#[cfg(test)]`）：
  - 校验 `BriefUiRestart` 需要确认态切换，且 `SafeNoAdmin` 直接执行不进入确认态；
  - 校验并发锁状态下不重复触发运行。
- **门禁**：`./scripts/verify_guards.sh`、`cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace` 全绿；`settings_page.rs` 行数严格 ≤ 800。
