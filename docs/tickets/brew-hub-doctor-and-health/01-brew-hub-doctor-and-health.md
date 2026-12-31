# Ticket: brew-hub-doctor-and-health-01

## 目标
为 `Discover -> Homebrew 控制台` 增加原生 `brew doctor` 结构化健康诊断引擎与内联诊断卡片，支持告警分类展示、建议修复命令一键复制及 Markdown 诊断单导出。

## 允许修改/新建文件（`owned_paths`）
- `crates/appcycle-core/src/brew_manage.rs`（仅新增 `pub mod doctor;` 导出，严格 <= 800 行）
- `crates/appcycle-core/src/brew_manage/doctor.rs`（新建：执行 `brew doctor`、Warning 分段解析、分类与修复命令提取、Markdown 报告与单元测试）
- `src/views/brew_hub_view.rs`（仅挂载 `doctor_ui` 子模块并在操作栏/正文区插入极简渲染调用，严格 <= 800 行）
- `src/views/brew_hub_view/doctor_ui.rs`（新建：模块级状态、异步诊断触发、诊断卡片渲染、命令/报告复制动作）
- `docs/specs/brew-hub-doctor-and-health.md`
- `docs/tickets/brew-hub-doctor-and-health/01-brew-hub-doctor-and-health.md`

## 实施步骤
1. 在 `crates/appcycle-core/src/brew_manage/doctor.rs` 实现 `BrewDoctorCategory`、`BrewDoctorWarning`、`BrewDoctorReport`、`parse_brew_doctor_output`、`run_brew_doctor`、`format_brew_doctor_markdown`，并在 `brew_manage.rs` 声明 `pub mod doctor;`。
2. 在 `doctor.rs` 编写全面单元测试（健康态、多告警分段、分类识别、建议命令提取安全边界、双语 Markdown 渲染）。
3. 在 `src/views/brew_hub_view/doctor_ui.rs` 实现异步触发与内联诊断卡片（含一键复制命令、复制 Markdown 报告、折叠收起与历史记录），并在 `brew_hub_view.rs` 最小接线（保持 `brew_hub_view.rs <= 795` 行）。
4. 运行格式、clippy、定向单测与 `./scripts/verify_guards.sh` 确保全绿。

## 验收检查清单
- [ ] 所有改动严格限定在 `owned_paths` 内，不触碰 `lib.rs` / `roadmap_state.rs`
- [ ] 绝不自动执行提取的修复命令（仅复制至剪贴板）
- [ ] 无 `.unwrap()` / `.expect()` / `panic!()` 位于生产代码，无文件超过 800 行
- [ ] `verify_guards.sh`、`fmt`、`clippy` 与 `brew_manage` 单元测试全绿
