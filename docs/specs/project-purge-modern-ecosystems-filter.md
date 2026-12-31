# 项目构建产物清理升级：现代生态识别与按类型筛选全选规格说明

## 1. 背景与痛点
1. `crates/appcycle-core/src/project_purge.rs` 当前仅识别 8 类常见构建目录（`target`、`node_modules`、`.venv`/`.next`/`.gradle`/`Pods`/`dist`/`build`），遗漏了 macOS 开发者高频堆积体积的现代工具链产物：
   - **SwiftPM `.build`**（当前 `Package.swift` 仅匹配 `build` 而不匹配 `.build`）；
   - **现代前端/Monorepo 缓存**（`.turbo`、`.nuxt`、`.svelte-kit`、`.astro`、`.parcel-cache`）；
   - **Flutter / Dart `.dart_tool`**；
   - **Zig `.zig-cache` / `zig-cache` / `zig-out`**。
2. `src/views/purge_view.rs` 扫描出数十个仓库产物后，缺乏按产物类型汇总体积与筛选能力，也没有「全选当前视图 / 清空勾选」快捷按钮；当开发者只想清理所有 `Rust target` 或 `Swift .build` 而保留 `Python venv` 时，只能逐条手动反选。

## 2. 目标与范围
- 升级 `crates/appcycle-core/src/project_purge.rs`（严格 `<= 800` 行，零新增依赖）：
  - 扩展 `PurgeArtifactKind` 新增 4 个枚举变体：
    - `SwiftBuild`（目录名 `.build`，要求父目录存在 `Package.swift`）；
    - `ModernWebCache`（目录名 `.turbo` / `.nuxt` / `.svelte-kit` / `.astro` / `.parcel-cache`，要求父目录存在 `package.json` 或 `turbo.json`）；
    - `DartTool`（目录名 `.dart_tool`，要求父目录存在 `pubspec.yaml`）；
    - `ZigBuild`（目录名 `.zig-cache` / `zig-cache` / `zig-out`，要求父目录存在 `build.zig`）。
  - 同步更新 `ALLOWED_ARTIFACT_NAMES`、`classify_artifact`、`PurgeArtifactKind::label()`、`PurgeArtifactKind::dir_name()`，并保持 `is_safe_purge_target` 的根目录限制、非符号链接校验、受保护目录拒绝与父目录清单特征二次校验。
  - 新增结构体 `PurgeKindSummary { pub kind: PurgeArtifactKind, pub count: usize, pub total_bytes: u64 }` 与纯函数：
    - `pub fn summarize_purge_by_kind(items: &[PurgeArtifact]) -> Vec<PurgeKindSummary>`（按 `total_bytes` 降序、相同时按 `count` 降序）；
    - `pub fn filter_purge_artifacts(items: &[PurgeArtifact], kind_filter: Option<PurgeArtifactKind>) -> Vec<PurgeArtifact>`。
- 升级 `src/views/roadmap_state.rs`（仅增加 1 字段）：
  - 在 `PurgeUiState` 中新增 `pub(crate) kind_filter: Option<PurgeArtifactKind>`（默认 `None`）。
- 升级 `src/views/purge_view.rs`（严格 `<= 800` 行）：
  - 扫描完成后若当前 `kind_filter` 在新结果中已不存在，自动重置为 `None`。
  - 当 `st.items` 非空时，在顶部控制卡片中新增一行紧凑的「类型筛选 + 批量勾选」工具条：
    - 左侧渲染 `全部 (N)` 及各已发现类型的筛选芯片（展示类型名与该类总占用，如 `Rust target · 4.2 GB`），点击切换 `kind_filter`；
    - 右侧提供「全选当前」与「清空勾选」按钮，仅作用于当前筛选视图内可见条目（确保按类型精准批量勾选，不误伤其他类型）。
  - 下方项目分组列表仅渲染 `filter_purge_artifacts(&st.items, st.kind_filter)` 的分组结果；头部已选数量与清理按钮保持与实际勾选集合一致。
  - 新增文案统一在 `purge_view.rs` 中通过 `crate::i18n::pick_for(loc, ...)` 实现简体中文 / English 双语对齐，不触碰 `src/i18n/cleanup.rs`。

## 3. 安全与技术约束
- 生产代码（`#[cfg(test)]` 之前）严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- 严禁修改 `crates/appcycle-core/src/lib.rs`、`src/app_view.rs`、`src/i18n/cleanup.rs`。
- 新增的隐藏目录名（`.build`、`.turbo`、`.nuxt`、`.svelte-kit`、`.astro`、`.parcel-cache`、`.dart_tool`、`.zig-cache`）必须在 `collect_candidates_recursive` 的 `name.starts_with('.')` 跳过分支**之前**完成 `classify_artifact` 判定（当前结构已满足，须通过单测验证）。

## 4. 测试与验收标准
- `crates/appcycle-core/src/project_purge.rs` 单元测试覆盖：
  - 临时目录中构造 SwiftPM（`Package.swift` + `.build`）、Turborepo/Nuxt/SvelteKit（`package.json` + `.turbo`/`.nuxt`/`.svelte-kit`）、Flutter（`pubspec.yaml` + `.dart_tool`）、Zig（`build.zig` + `.zig-cache`/`zig-out`），验证 `scan_project_artifacts` 正确识别且 `is_safe_purge_target` 返回 `true`；
  - 缺少对应项目清单文件时的同名词目录（如孤立 `.build` 或 `.turbo`）必须被忽略且 `is_safe_purge_target` 返回 `false`；
  - `summarize_purge_by_kind` 按体积降序聚合正确、`filter_purge_artifacts` 筛选正确。
- 通过 `./scripts/verify_guards.sh` 与 `./scripts/check.sh`，并完成 Zero-Hijack 后台视觉验收 `--nav cleanup`（中英文深浅色模式）。
