# Spec: `storage_trend_view.rs` 模块化拆分与行数红线加固

## 1. 背景与目标
`src/views/storage_trend_view.rs` 目前已达 793 行，距离 `scripts/verify_guards.sh` 强制的 800 行单文件红线仅剩 7 行，任何微小的 UI 调整或文案修复都会触发门禁失败。

本规格对 `storage_trend_view.rs` 执行纯结构性拆分，将下半区的空间明细拆分面板（增长列表、缩减列表、新增/移除应用变更卡片及其行渲染逻辑）下沉至独立子模块 `src/views/storage_trend_view/breakdown.rs`，保持全部视觉表现、交互行为、文案与状态流转 100% 等价，同时将主文件降至约 590 行，为后续演进留出安全余量。

## 2. 拆分设计
- 保持 `src/views/mod.rs` 不变（维持 `mod storage_trend_view;`）。
- 在 `src/views/storage_trend_view.rs` 中声明 `mod breakdown;`：
  - 将共享的轻量化布局/样式辅助函数（如 `txt`、`semi`、`hstack`、`vstack`、`padded_card`、`elevated_vstack`、`bind_focus_app` 等）可见性调整为 `pub(super)` 或 `pub(self)` 供 `breakdown` 子模块直接调用，避免重复代码。
  - 将 `impl AppCycleView` 中的以下纯明细渲染方法迁移至 `src/views/storage_trend_view/breakdown.rs`：
    - `render_trend_breakdown`
    - `render_delta_row`
    - `render_changes_card`
  - 对应常量 `MAX_GROWING_ROWS`、`MAX_SHRINKING_ROWS`、`HIGH_GROWTH_BYTES` 随明细渲染逻辑一并迁入 `breakdown.rs`。
- 拆分后预估行数：
  - `src/views/storage_trend_view.rs`：约 580–610 行（≤ 650 行）
  - `src/views/storage_trend_view/breakdown.rs`：约 190–220 行（≤ 300 行）

## 3. 边界与约束
- 纯重构整理，不改变任何既有交互 ID（如 `storage-trend-scroll`、`trend-grow`、`trend-shrink`、`trend-added-chip`）、i18n 文案或主题色。
- 不触碰 `src/views/mod.rs`、`src/app_view.rs` 或任何 `crates/` 代码。
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。

## 4. 验证计划
- 运行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --bin appcycle`、`./scripts/verify_guards.sh` 确保编译与护栏全绿。
- 主控合入后通过 Zero-Hijack `--nav history`（切换至空间增长趋势）复核视觉无回归。
