# 换机迁移中心升级：新旧机差异统计与 Markdown 换机待办清单导出

## 1. 背景与痛点
- AppCycle 的「换机迁移中心（Migration Hub）」已支持预览/导出本机 Brewfile 与 JSON 清单，以及导入旧机 Brewfile/JSON 自动比对缺失项并批量通过 Homebrew 安装。
- 但在真实换新 Mac 或团队环境对齐场景中，存在明显断层：
  1. 导入旧机清单比对完差异后，无法一目了然看到分类差异计数（已安装 vs 缺失可自动安装 vs 缺失需手动安装/MAS vs 第三方 Tap 风险项）；
  2. 无法将比对出的「新旧机差异待办清单（含 `brew install` / `brew install --cask` 恢复命令与需手动下载安装的软件 Checklist）」一键复制为 Markdown 或导出为 `.md` 文件保存到 Downloads，导致非 Homebrew 软件的迁移仍需人工逐条抄录。

## 2. 目标与范围
### 2.1 核心领域层 (`crates/appcycle-core/src/migration/report.rs`)
- 通过 `crates/appcycle-core/src/migration.rs`（当前 766 行）增加 2 行 `#[path = "migration/report.rs"] mod report; pub use report::{...};`，确保 `migration.rs` ≤ 772 行，绝不修改 `lib.rs`。
- 定义 `MigrationDiffSummary`（`Serialize`）：
  - `total_count`、`installed_count`、`missing_total`、`missing_auto_installable`（Tap/Formula/Cask）、`missing_manual_or_mas`（MAS / Manual）、`third_party_tap_count`。
- 提供纯函数与安全导出：
  - `summarize_migration_diff(entries: &[BrewfileEntry]) -> MigrationDiffSummary`
  - `format_migration_diff_markdown(entries: &[BrewfileEntry], locale: Locale) -> String`
    - 输出中英双语 Markdown 换机差异待办清单：
      - 差异概览统计（总项数、本机已安装、缺失可自动安装、缺失需手动/MAS 安装）；
      - 「待自动安装（Homebrew）」Checklist（`- [ ]` 格式，并附带可直接执行的单行 `brew` 参考命令提示，清洗控制字符与 shell 危险字符）；
      - 「需手动或 App Store 安装」Checklist（`- [ ]` 格式）；
      - 「本机已安装（已就绪）」折叠/汇总段（`- [x]` 格式）。
  - `export_migration_diff_markdown_to_downloads(entries: &[BrewfileEntry], locale: Locale) -> Result<PathBuf, String>`（及可测的 `export_migration_diff_markdown_to_dir`）
    - 原子写入 `~/Downloads/AppCycle-Migration-Diff-<YYYYMMDD-HHMMSS>.md`，权限 `0o600`，复用 `write_file_atomic_nofollow`。

### 2.2 桌面端 UI (`src/views/migration_modal.rs` & `src/views/migration_actions.rs`)
- 严禁修改 `src/views/roadmap_state.rs` 与 `src/i18n/brew.rs`；新增双语 UI 文案直接使用 `pick_for(loc, ...)`。
- 在 `src/views/migration_actions.rs`（当前 337 行）新增：
  - `copy_migration_diff_markdown_action(&mut self, cx: &mut Context<Self>)`：调用 `format_migration_diff_markdown` 复制到剪贴板并弹双语 Toast；
  - `export_migration_diff_markdown_action(&mut self, cx: &mut Context<Self>)`：后台线程调用 `export_migration_diff_markdown_to_downloads`，成功后写入 `HistoryKind::Config` 操作历史并弹带短路径的双语 Toast。
- 在 `src/views/migration_modal.rs`（当前 605 行）导入差异区：
  - 展示紧凑的分类差异胶囊条（已就绪 N · 缺失可装 N · 需手动/MAS N）；
  - 在「仅选可装缺失 / 清除导入」旁新增 **「复制差异清单 / Copy Diff」** 与 **「导出 Markdown / Export MD」** 两枚紧凑按钮（`whitespace_nowrap`，保持弹窗 720px 宽布局平衡不溢出）。

## 3. 安全与质量红线
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- 零新增外部 crate，所有文件严格 ≤ 800 行。
- 单元测试覆盖：`summarize_migration_diff`（空列表、全已装、混合 Tap/Formula/Cask/MAS/Manual 与第三方 Tap）、`format_migration_diff_markdown` 中英文与特殊字符清洗、`export_migration_diff_markdown_to_dir` 原子写入与 `0o600` 权限校验。
