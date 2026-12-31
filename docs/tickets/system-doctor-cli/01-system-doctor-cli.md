# Ticket: `system-doctor-cli-01` — 实现全机健康体检引擎与 `appcycle doctor` CLI

## 目标
实现 `appcycle-core::doctor` 全机健康评分与诊断引擎，并在 `appcycle` CLI 中接入 `doctor [--json] [--markdown] [--strict]` 子命令，完整支持中英文双语与单元测试。

## 允许修改的文件 (`owned_paths`)
- `crates/appcycle-core/src/doctor.rs`（新建）
- `crates/appcycle-core/src/lib.rs`（仅注册 `pub mod doctor;`）
- `src/cli_doctor.rs`（新建）
- `src/cli.rs`（仅注册 `mod cli_doctor;` 并分发 `"doctor"`）
- `src/i18n/cli.rs`（补充 `doctor` 帮助与 CLI 双语文案）
- `docs/specs/system-doctor-cli.md`
- `docs/tickets/system-doctor-cli/01-system-doctor-cli.md`

## 实现步骤
1. **核心领域层 (`crates/appcycle-core/src/doctor.rs`)**：
   - 定义 `DoctorSeverity`, `DoctorGrade`, `DoctorCategory`, `DoctorFinding`, `DoctorMetrics`, `DoctorInput`, `DoctorReport`（全部 derive `Serialize, Deserialize, Debug, Clone`）。
   - 实现纯函数 `evaluate_doctor_report(input: &DoctorInput, loc: Locale) -> DoctorReport`，按 Spec 扣分规则计算 0–100 分、映射评级并稳定排序。
   - 实现 `run_system_doctor(settings: &AppSettings) -> DoctorReport`，复用 `crate::fs_utils::root_volume_space`、`crate::scan_local_full`、`crate::apfs_snapshots::list_local_apfs_snapshots`、`crate::security_audit::detect_duplicate_apps`、`crate::runtime::sample_runtime_snapshot`（若运行时采样耗时或权限受限应优雅降级，绝不 panic）。
   - 实现 `render_doctor_markdown(report: &DoctorReport, loc: Locale) -> String`。
   - 编写单元测试：满分场景、临界爆盘与内存压力场景、多维度排序、Markdown 中英文渲染、零分下限截断。
2. **注册模块 (`crates/appcycle-core/src/lib.rs`)**：添加 `pub mod doctor;`。
3. **CLI 实现 (`src/cli_doctor.rs` & `src/cli.rs` & `src/i18n/cli.rs`)**：
   - 实现 `run_cli_doctor(rest: &[String], as_json: bool) -> ExitCode`，支持 `--json`、`--markdown`、`--strict`；同时传入 `--json` 与 `--markdown` 时返回明确双语错误并退出非零；拒绝多余位置参数。
   - 终端默认输出显示总分、评级、关键指标摘要及每条 `DoctorFinding`（严重度标签 + 标题 + 详情 + 建议命令），所有动态文本经 `sanitize_terminal_text` 处理并通过 `cli_println!` 输出。
   - 若传入 `--strict` 且存在 `DoctorSeverity::Critical`，输出报告后返回 `ExitCode::FAILURE`。
   - 更新 `src/i18n/cli.rs` 的 `help_text` 中英文帮助文档。
4. **质量门禁与实测验证**：
   - 运行 `./scripts/verify_guards.sh`（确认所有文件 `<= 800` 行、无 `.unwrap()`/`.expect()`/`panic!()`）。
   - 运行 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh ./scripts/check.sh`。
   - 运行实机 CLI 冒烟验证：`cargo run --quiet -- doctor --json` 与 `cargo run --quiet -- doctor --markdown`（通过 `with-build-lock.sh`）。

## 验收标准
- [ ] `crates/appcycle-core/src/doctor.rs` 所有单测通过且无外部新依赖。
- [ ] `appcycle doctor` / `--json` / `--markdown` / `--strict` 行为与退出码符合规格，中英双语对齐。
- [ ] `./scripts/verify_guards.sh` 与 `./scripts/check.sh` 全部通过。
