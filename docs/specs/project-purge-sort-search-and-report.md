# 开发者项目清理升级：多维排序、陈旧产物智选与审计导出

## 1. 背景与痛点
在 `Cleanup -> 开发者项目清理` 中，开发者面对数十个多语言仓库的 `target`、`node_modules`、`.venv`、`.build` 等构建产物时存在三大高频痛点：
1. 项目分组只能按默认顺序展示，无法切换「最久未动优先（安全清理优先）」或「按项目名排序」；
2. 想要只勾选「≥30 天未活跃的安全陈旧产物」时，切换顶部天数阈值会触发耗时的全盘重新扫描；
3. 缺少一键复制 Markdown 审计清单或导出 JSON 报告，难以记录清理前磁盘占用或分享给团队。

## 2. 目标与范围
- **核心领域层 (`crates/appcycle-core/src/project_purge/report.rs`)**：
  1. 在 `crates/appcycle-core/src/project_purge.rs` 仅新增 `pub mod report;` 导出（保持 `project_purge.rs <= 740` 行，不修改 `lib.rs`）。
  2. 定义排序模式 `PurgeSortMode`：`SizeDesc`（体积从大到小，默认）、`StaleDesc`（最久未活跃优先）、`NameAsc`（项目名忽略大小写 A–Z）。
  3. 纯函数 `sort_purge_groups(groups: &mut [PurgeProjectGroup], mode: PurgeSortMode)`：
     - `SizeDesc`：按 `total_bytes` 降序，其次 `inactive_days` 降序、项目名升序；
     - `StaleDesc`：按 `inactive_days` 降序，其次 `total_bytes` 降序、项目名升序；
     - `NameAsc`：按 `project_name.to_lowercase()` 升序，其次 `total_bytes` 降序。
  4. 纯函数 `select_stale_purge_artifacts(items: &mut [PurgeArtifact], kind_filter: Option<PurgeArtifactKind>, min_stale_days: u32) -> (usize, u64)`：
     - 零磁盘重扫：仅在当前 `kind_filter` 范围内，将 `inactive_days >= min_stale_days` 的产物设为 `selected = true`，其余可见项设为 `selected = false`；返回 `(matched_count, matched_bytes)`。
  5. 纯函数 `format_purge_markdown(items: &[PurgeArtifact], roots: &[String], loc: Locale) -> String`：
     - 输出扫描根目录、产物总数、总占用体积、按生态分类汇总表与项目明细表（使用 `crate::fs_utils::escape_md_cell` 或安全转义 `|` 与换行，避免破坏 Markdown 表格）。
  6. 导出函数 `export_purge_json_to_dir(items: &[PurgeArtifact], roots: &[String], dir: &Path) -> Result<PathBuf, String>` 与 `export_purge_json_to_downloads(items: &[PurgeArtifact], roots: &[String]) -> Result<PathBuf, String>`：
     - 复用 `crate::fs_utils::unique_export_path` 防同秒覆写（文件名 `AppCycle-ProjectPurge-<timestamp>.json`），并以 `0o600` 原子写入（参考 `history.rs` / `default_apps.rs` 安全导出模式）。
- **桌面 UI 层 (`src/views/purge_view/extra.rs` + `src/views/purge_view.rs`)**：
  1. 在 `src/views/purge_view.rs` 挂载 `#[path = "purge_view/extra.rs"] mod extra;`，并将新增排序条、智选按钮与报告导出工具条全部放在 `extra.rs` 中实现（确保 `purge_view.rs <= 795` 行，不修改 `roadmap_state.rs`）。
  2. 使用模块内 `OnceLock<Mutex<PurgeSortMode>>` 持久化当前排序模式，在项目列表渲染前调用 `sort_purge_groups(&mut groups, sort_mode)`。
  3. 工具栏新增紧凑控件（均带 `whitespace_nowrap()`）：
     - 排序切换胶囊：`按体积 / Size`、`最久未动 / Stale`、`按名称 / Name`；
     - 一键安全智选按钮：`智选陈旧 ≥30天 / Select Stale ≥30d`（点击后零重扫更新勾选态并 Toast 提示「已勾选 N 项陈旧产物（共 X GB）」或「当前视图无 ≥30 天未活跃产物」）；
     - 报告操作按钮：`复制报告 / Copy Report`（写入剪贴板并 Toast）与 `导出 JSON / Export JSON`（后台写入 `~/Downloads`，记录 `HistoryKind::Config` 历史并 Toast 显示缩短路径）。

## 3. 非目标与红线
- 零新增外部 crate；不触碰 `crates/appcycle-core/src/lib.rs`、`src/views/roadmap_state.rs`。
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()`。
- `project_purge.rs`、`report.rs`、`purge_view.rs`、`extra.rs` 均严格 <= 800 行。

## 4. 验收标准
1. 单元测试完整覆盖 `sort_purge_groups` 三种模式及二级排序键、`select_stale_purge_artifacts` 跨分类过滤与零命中边界、`format_purge_markdown` 表格转义与空态、`export_purge_json_to_dir` 的 `0o600` 权限及同秒防覆写。
2. `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、定向单测与 `./scripts/verify_guards.sh` 全部通过。
3. 中英文与深浅色模式下，工具栏自动换行整洁、按钮无折行截断。
