# Ticket 01: 项目构建产物清理升级 — 现代生态识别与按类型筛选全选

## 关联规格
- Spec: `docs/specs/project-purge-modern-ecosystems-filter.md`

## 独占修改路径 (`owned_paths`)
- `crates/appcycle-core/src/project_purge.rs`
- `src/views/roadmap_state.rs`
- `src/views/purge_view.rs`

## 执行步骤
1. **核心领域引擎 (`crates/appcycle-core/src/project_purge.rs`)**
   - 在 `PurgeArtifactKind` 新增 `SwiftBuild`、`ModernWebCache`、`DartTool`、`ZigBuild` 及双语 `label()` / `dir_name()`。
   - 扩充 `ALLOWED_ARTIFACT_NAMES` 与 `classify_artifact`（校验对应 `Package.swift` / `package.json` / `turbo.json` / `pubspec.yaml` / `build.zig`）。
   - 新增 `PurgeKindSummary`、`summarize_purge_by_kind`、`filter_purge_artifacts`。
   - 补齐上述新生态识别、无清单拒绝、`is_safe_purge_target` 与聚合/筛选单元测试。
2. **UI 状态与视图 (`src/views/roadmap_state.rs`, `src/views/purge_view.rs`)**
   - 在 `PurgeUiState` 增加 `pub(crate) kind_filter: Option<PurgeArtifactKind>`。
   - 在 `purge_view.rs` 渲染按类型筛选芯片行（含每类体积摘要）与「全选当前 / 清空勾选」按钮，并过滤分组渲染；全部文案通过 `crate::i18n::pick_for` 中英双语对齐。
   - 确保 `purge_view.rs` 与 `project_purge.rs` 均严格 `<= 800` 行，生产代码零 `.unwrap()` / `.expect()` / `panic!()`。
3. **验证与验收**
   - 执行 `./scripts/verify_guards.sh` 与 `./scripts/check.sh` 确认全绿。
   - 涉及 UI 改动，按需在主仓执行 Zero-Hijack `--nav cleanup` 视觉核验。
