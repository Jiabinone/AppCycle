# 应用管理升级：筛选清单 Markdown/CSV 资产导出与单应用排障诊断信息一键复制

## 1. 背景与痛点
应用管理页（`--nav apps`）是 AppCycle 使用频率最高的主阵地，但当前存在两个明显的专业运维缺口：
1. **无法导出应用资产清单**：当用户通过筛选胶囊（如「仅 Intel (Rosetta)」「长期未用」「大体积」「可更新」或关键词搜索）整理出一批目标应用后，无法将当前清单导出为 Markdown 盘点表或标准 CSV 表格用于换机清点、IT 资产登记或清理前留底。
2. **单应用排障诊断信息无法一键复制**：当用户排查某个软件的架构、体积膨胀、安装源、关联残留或签名/公证/沙盒状态，需要发给同事、提 GitHub Issue 或交给 AI 辅助排障时，只能手工逐项抄录。

## 2. 目标与范围
### 2.1 核心领域层（`crates/appcycle-core/src/scanner.rs` 声明 `pub mod report;` + `crates/appcycle-core/src/scanner/report.rs`）
- **筛选清单 Markdown 与 CSV 格式化**（纯函数，零外部依赖）：
  - `format_apps_inventory_markdown(apps: &[&AppEntry], scope_label: &str, loc: Locale) -> String`：
    - 顶部摘要：应用数量、去重总占用（复用 `deduped_total_bytes`）、架构分布（Apple Silicon / Universal / Intel）、运行中数量与可更新数量；
    - 表格列：名称、版本、Bundle ID、架构、安装来源、总大小（本体+关联）、最近打开时间、路径（安全转义 `|` 与换行）。
  - `format_apps_inventory_csv(apps: &[&AppEntry], loc: Locale) -> String`：
    - 标准 RFC 4180 CSV（含 UTF-8 BOM 可选或标准 UTF-8，字段正确引号转义，且对以 `=`/`+`/`-`/`@` 开头的危险单元格做公式注入防护前缀）；
    - 字段包含：Name、Version、Bundle ID、Architecture、Source、Total Bytes、Formatted Size、Running、Last Opened、Path。
  - `export_apps_inventory_csv_to_dir` / `export_apps_inventory_csv_to_downloads`：
    - 使用 `write_file_atomic_nofollow` 原子写入 `~/Downloads/AppCycle-Apps-<YYYYMMDD-HHMMSS>.csv`（`0o600` 权限、拒绝符号链接目录或文件）。
- **单应用排障诊断卡片格式化**：
  - `format_app_diagnostics_markdown(app: &AppEntry, profile: Option<&AppSecurityProfile>, extension_count: usize, loc: Locale) -> String`：
    - 结构化输出应用基础信息（名称、版本、Bundle ID、路径、架构、来源渠道、运行状态/内存）、磁盘占用拆分（本体大小、缓存大小、残留项数量与总大小、去重合计）、扩展数量，以及已加载的安全画像摘要（签名团队/开发者、公证/沙盒状态与隐私权限概览）。

### 2.2 桌面端 UI 与 i18n（`src/views/apps_page.rs`、`src/views/app_detail_extra.rs`、`src/i18n/apps.rs`）
- **应用管理页工具栏新增导出操作**（`src/views/apps_page.rs`）：
  - 在筛选/排序工具条右侧（紧邻排序按钮）新增紧凑按钮 **「复制清单 / Copy MD」** 与 **「导出 CSV / Export CSV」**，操作对象严格为当前 `filtered` 列表（搜索词 + 筛选胶囊 + 当前排序均保留）；列表为空或扫描加载中时给出友好 Toast 提示。
- **单应用详情区新增「复制诊断 / Copy Diagnostics」按钮**（`src/views/app_detail_extra.rs`）：
  - 在安全画像与排障卡片头部右侧（不触碰已 770 行的 `app_detail.rs`），新增「复制诊断 / Copy Diagnostics」按钮，一键生成并复制 `format_app_diagnostics_markdown` 结果至剪贴板并弹出 Toast。
- **双语 i18n**：全部文案补齐至 `src/i18n/apps.rs`，中英文完整对齐。

## 3. 非目标与安全红线
- 不修改 `crates/appcycle-core/src/lib.rs`、`src/app_view.rs`、`src/views/app_detail.rs`、`src/views/roadmap_state.rs`、`Cargo.toml`。
- 零新增外部 crate；生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- 所有文件严格 ≤ 800 行。

## 4. 验收标准
1. 单元测试覆盖：Markdown 资产清单汇总与表格转义、CSV RFC 4180 转义与公式注入防护、CSV 原子导出 `0o600` 权限与符号链接拒绝、单应用诊断卡片（含与不含 `AppSecurityProfile` 两种态）中英文渲染。
2. `./scripts/check.sh` 与 `./scripts/verify_guards.sh` 全绿。
3. `--nav apps` 中英文深浅色模式下，工具栏与右侧详情区按钮布局克制紧凑、无截断或溢出。
