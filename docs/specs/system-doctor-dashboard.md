# 全机健康体检可视化工作台（Settings → 健康体检）与一键跳转治理

## 1. 背景与痛点
AppCycle 已在 `crates/appcycle-core/src/doctor.rs` 实现 100 分制全机健康体检引擎（覆盖系统卷可用空间、APFS 快照堆积、可清理缓存、重复应用、内存压力、孤儿暗桩进程、失效启动项与完全磁盘访问权限），但目前仅支持无头 CLI（`appcycle doctor`）与 `⌘K` 静默复制 Markdown，桌面端用户缺少直观的交互式体检面板与一键定位治理入口。

## 2. 目标与范围
在「设置（Settings）」新增第 4 枚子页签「健康体检 / System Doctor」（`SettingsSubTab::SystemDoctor`），提供端到端可视体检与治理闭环：
1. **核心领域层增强（`crates/appcycle-core/src/doctor/remediation.rs` + `doctor.rs` 最小接线）**：
   - 新增 `DoctorFixTarget` 枚举，将各 `DoctorFinding::id` 映射为精确的页面/功能修复目标：
     - `disk_low_free` / `disk_tight_free` -> `DoctorFixTarget::LargeFiles`
     - `apfs_snapshots_many` / `apfs_snapshots_moderate` -> `DoctorFixTarget::ApfsSnapshots`
     - `cleanable_caches_high` / `cleanable_caches_moderate` -> `DoctorFixTarget::ProjectPurge`
     - `duplicate_apps` -> `DoctorFixTarget::SecurityAuditDuplicates`
     - `memory_pressure_critical` / `memory_pressure_warning` -> `DoctorFixTarget::RuntimeFamilies`
     - `orphans_running` -> `DoctorFixTarget::RuntimeOrphans`
     - `broken_startup_items` -> `DoctorFixTarget::StartupLaunchd`
     - `fda_missing` -> `DoctorFixTarget::SystemSettingsFda`
   - 新增 `DoctorSeverityFilter`（`All` / `Critical` / `Warning` / `Info`）与纯函数 `filter_doctor_findings(findings, filter)`、`fix_target_for_finding(id)`。
   - 新增 `export_doctor_json_to_downloads(report: &DoctorReport) -> Result<PathBuf, String>`，使用 `fs_utils::unique_export_path` 与 `fs_utils::write_file_atomic_nofollow` 以 `0o600` 原子写入 `~/Downloads/AppCycle-Doctor-<YYYYMMDD-HHMMSS>.json`。
2. **桌面端交互工作台（`src/views/doctor_view.rs`）**：
   - **顶部总览卡**：展示 0–100 体检分值、健康等级徽章（`优秀/良好/一般/需关注`）、彩色进度条、上次体检时间；右侧提供「立即体检 / Run Checkup」、「复制 Markdown / Copy Report」、「导出 JSON / Export JSON」按钮。
   - **5 维遥测指标条**：可用磁盘空间、APFS 快照与缓存占用、内存压力与孤儿进程数、重复应用与异常启动项、完全磁盘访问状态。
   - **可筛选诊断清单**：支持按严重级别筛选（全部 / 严重 / 警告 / 提示），每条诊断卡展示分类徽章、严重度徽章、扣分标签（如 `-12`）、标题与详情、建议 CLI 命令一键复制按钮，以及「前往处理 / Go Fix」一键跳转按钮（自动切换对应一级导航与子页签，或对 `SystemSettingsFda` 调用系统完全磁盘访问隐私面板）。
   - **首次进入自动触发或提供清晰空态引导**，全流程在后台线程执行 `run_system_doctor`，绝不阻塞 GPUI 主线程。
3. **双语与红线约束**：
   - 完整支持 `zh-Hans` / `en` 实时切换；
   - `src/views/settings_page.rs`（当前 779 行）仅新增 ≤ 10 行分支接线，严格控制 ≤ 800 行；所有新建/修改文件均严格 ≤ 800 行；
   - 生产代码禁止 `.unwrap()` / `.expect()` / `panic!()` / `xattr`，零新增外部 crate。

## 3. 验收标准
- `crates/appcycle-core` 新增单元测试覆盖：`fix_target_for_finding` 全量 12 条规则映射与未知 ID 回退、`filter_doctor_findings` 筛选逻辑、`export_doctor_json_to_downloads` 原子写入与 JSON 反序列化往返。
- 桌面端 `--nav settings` 切换至「健康体检 / System Doctor」子页签可完成体检、按严重度筛选、一键复制 Markdown、导出 JSON 与一键跳转对应治理视图。
- 通过 `./scripts/verify_guards.sh`、`cargo clippy --locked --workspace --all-targets -- -D warnings` 与定向/全量单测。
