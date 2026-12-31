# Ticket: 全机健康体检可视化工作台（system-doctor-dashboard-01）

## 目标
基于已有的 `crates/appcycle-core/src/doctor.rs` 引擎，补齐核心层修复目标映射与 JSON 安全导出，并在桌面端 `Settings` 新增「健康体检 / System Doctor」子页签与一键跳转治理工作台。

## 改动范围（owned_paths）
- `crates/appcycle-core/src/doctor.rs`（仅挂载 `#[path = "doctor/remediation.rs"] pub mod remediation; pub use remediation::*;`）
- `crates/appcycle-core/src/doctor/remediation.rs`（新建，≤ 300 行：包含 `DoctorFixTarget`、`DoctorSeverityFilter`、`fix_target_for_finding`、`filter_doctor_findings`、`export_doctor_json_to_downloads` 及单元测试）
- `src/views/roadmap_state.rs`（`SettingsSubTab` 新增 `SystemDoctor`，新增 `DoctorUiState` 字段挂载到 `RoadmapState`）
- `src/views/default_apps_view.rs`（`render_settings_sub_tabs` 新增第 4 枚子页签按钮「健康体检 / System Doctor」，点击切入并按需触发首次体检）
- `src/views/settings_page.rs`（`render_settings_page` 的 `SettingsSubTab` 分发新增 `SettingsSubTab::SystemDoctor` 1 处分支，注意文件总行数必须 ≤ 800 行）
- `src/views/mod.rs`（声明 `pub mod doctor_view;`）
- `src/views/doctor_view.rs`（新建，≤ 550 行：异步执行 `run_system_doctor`、总览评分卡、5 维指标条、严重度筛选胶囊、诊断卡片、一键复制建议命令、一键「前往处理」跨页跳转与 Markdown/JSON 导出）

## 关键实现约束
1. **跨页跳转接线**：在 `doctor_view.rs` 的 `jump_to_doctor_fix(&mut self, target: DoctorFixTarget, cx: &mut Context<Self>)` 中，根据目标切换 `self.section` 与对应子页签（如 `CleanupSubTab::LargeFiles` / `ApfsSnapshots` / `ProjectPurge`、`RuntimeSubTab::Families` / `Orphans`、`StartupSubTab::Launchd`、`SettingsSubTab::SecurityAudit` 并设 `SecurityAuditFilter::Duplicates`；`SystemSettingsFda` 调用 `appcycle_core::security_profile::open_privacy_settings_pane` 或系统设置 FDA URI），并在切换后按需触发对应页刷新。
2. **行数与护栏**：
   - `src/views/settings_page.rs` 修改后严格 ≤ 800 行（建议控制在 ≤ 792 行）；
   - 所有生产代码禁止 `.unwrap()`、`.expect()`、`panic!()`、`xattr`；
   - 中英文文案通过 `pick_for(loc, zh, en)` 完整对齐，所有按钮加 `whitespace_nowrap()` 防窄窗折行。
3. **验证命令**：
   - `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core doctor`
   - `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
   - `./scripts/verify_guards.sh`
