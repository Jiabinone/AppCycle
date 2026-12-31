# AppCycle 全机健康体检引擎 (`appcycle doctor`) 规格说明

## 1. 背景与痛点
AppCycle 已具备应用扫描、缓存清理、APFS 本地快照、安全/重复应用检测、运行态内存与孤儿进程监测、启动项管理与完全磁盘访问权限（FDA）检测等完整底层能力，但缺少一个**统一聚合的整机健康评分与分级诊断入口**。macOS 重度用户和开发者在日常巡检、换机前检查或编写自动化脚本时，需要一条 `appcycle doctor` 命令即可获得量化的 0–100 健康分、按严重度排序的问题清单与可直接复制执行的修复建议。

## 2. 目标与范围
- 在 `crates/appcycle-core/src/doctor.rs` 新增与 UI 完全解耦的全机健康体检核心引擎，复用现有探测模块，**零新增外部 crate**。
- 在 CLI 新增 `appcycle doctor [--json] [--markdown] [--strict]` 子命令：
  - 默认输出美观、经 `sanitize_terminal_text` 净化的中英文终端体检报告；
  - `--json` 输出结构化 `DoctorReport` JSON；
  - `--markdown` 输出可直接粘贴到 Issue/运维文档的 Markdown 体检报告；
  - `--strict` 在存在至少 1 条 `Critical` 诊断项时返回非零退出码（`ExitCode::FAILURE`），便于接入 CI/dotfiles/定时巡检脚本。
- 全量支持简体中文 / English 双语输出（遵循 `current_locale()`）。

## 3. 核心领域设计 (`crates/appcycle-core/src/doctor.rs`)
### 3.1 数据模型
- `DoctorSeverity`: `Critical` | `Warning` | `Info`
- `DoctorGrade`: `Excellent` (>=90) | `Good` (75..=89) | `Fair` (55..=74) | `Attention` (<55)
- `DoctorCategory`: `Storage` | `Security` | `Runtime` | `Startup` | `System`
- `DoctorFinding`:
  - `id: String`（稳定机器可读标识，如 `"disk_low_free"`, `"apfs_snapshots_many"`, `"orphans_running"`, `"duplicate_apps"`, `"fda_missing"` 等）
  - `category: DoctorCategory`
  - `severity: DoctorSeverity`
  - `deduction: u8`
  - `title: String`
  - `detail: String`
  - `suggested_command: Option<String>`（如 `"appcycle snapshots"`, `"appcycle runtime --orphans"`, `"appcycle audit --duplicates-only"`）
- `DoctorMetrics`: 汇总关键原始观测值（卷可用空间/总空间/可用比例、APFS 快照数、可清理缓存字节数、应用总数、重复应用组数、孤儿进程数、内存压力等级、失效启动项数、是否具备 FDA）。
- `DoctorInput`: 纯数据输入结构体，便于单元测试 100% 确定性构造各种机器状态。
- `DoctorReport`: `score: u8`, `grade: DoctorGrade`, `generated_at: String`, `metrics: DoctorMetrics`, `findings: Vec<DoctorFinding>`。

### 3.2 确定性评分与诊断规则 (`evaluate_doctor_report`)
初始满分 100 分，按以下维度扣分（最低截断为 0）：
1. **磁盘可用空间**：
   - 可用比例 < 10% 或可用空间 < 15 GB → `Critical`（-25 分），建议运行 `appcycle large-files` / `appcycle snapshots`；
   - 可用比例 < 20% 或可用空间 < 35 GB → `Warning`（-12 分）。
2. **APFS 本地快照堆积**：
   - 快照数 >= 8 → `Warning`（-10 分），建议运行 `appcycle snapshots`；
   - 快照数 3..=7 → `Info`（-3 分）。
3. **可清理系统缓存与开发垃圾**：
   - 可清理总量 >= 10 GB → `Warning`（-10 分），建议运行 `appcycle purge`；
   - 可清理总量 >= 3 GB → `Info`（-4 分）。
4. **重复安装应用副本**：
   - 存在重复应用组（`duplicate_groups > 0`）→ `Warning`（每组 -4 分，上限 -12 分），建议运行 `appcycle audit --duplicates-only`。
5. **运行态内存压力与孤儿暗桩**：
   - 内存压力为 `Critical` → `Critical`（-20 分）；`Warn` → `Warning`（-10 分）；
   - 孤儿进程数 > 0 → `Warning`（-8 分），建议运行 `appcycle runtime --orphans`。
6. **完全磁盘访问权限 (FDA)**：
   - 未授权 FDA → `Info`（-5 分），提示授权以解锁完整缓存与残留扫描。
7. **排序保证**：`findings` 按 `severity`（Critical > Warning > Info）降序，再按 `deduction` 降序稳定排序。

### 3.3 编排入口与 Markdown 渲染
- `pub fn run_system_doctor(settings: &AppSettings) -> DoctorReport`：采集本机真实指标（`root_volume_space`、`scan_local_full`、`list_local_apfs_snapshots`、`detect_duplicate_apps`、`sample_runtime_snapshot(false)`），调用 `evaluate_doctor_report`。
- `pub fn render_doctor_markdown(report: &DoctorReport, loc: Locale) -> String`：输出结构化双语 Markdown 报告（总分、评级、关键指标表、按严重度列出的问题与建议命令）。

## 4. 安全与技术约束
- 生产代码（`#[cfg(test)]` 之前）严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- 所有修改或新建 Rust 文件严格 `<= 800` 行。
- CLI 严格使用 `validate_flags` 校验选项（禁止静默忽略未知参数，禁止 `--json` 与 `--markdown` 冲突未处理），所有输出走 `cli_println!` 防止 `BrokenPipe` panic，并对动态文本执行 `sanitize_terminal_text`。

## 5. 测试与验收标准
- `crates/appcycle-core/src/doctor.rs` 内置单元测试覆盖：健康满分机、爆盘+内存临界（Critical 扣分与截断）、多维度混合警告排序、中英文 Markdown 渲染对齐。
- `src/cli_doctor.rs` 或 `src/cli.rs` 覆盖标志校验与 `--help` 双语包含 `doctor`。
- 通过 `./scripts/verify_guards.sh`、`./scripts/check.sh`，并实测编译后二进制运行 `doctor --json` 与 `doctor --markdown`。
