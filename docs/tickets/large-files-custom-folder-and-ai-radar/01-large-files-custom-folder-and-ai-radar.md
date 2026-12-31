# Ticket: large-files-custom-folder-and-ai-radar-01

## 目标
基于 `docs/specs/large-files-custom-folder-and-ai-radar.md` 端到端交付大文件雷达自定义目录扫描、AI 模型权重识别、180 天+陈旧大文件筛选与 Markdown 清单导出能力。

## Owned Paths（严禁越界修改其他文件）
- `crates/appcycle-core/src/large_files.rs`
- `crates/appcycle-core/src/large_files/report.rs`
- `src/views/roadmap_state.rs`
- `src/views/large_files_view.rs`
- `src/views/large_files_view/actions.rs`
- `src/i18n/large_files.rs`
- `docs/specs/large-files-custom-folder-and-ai-radar.md`
- `docs/tickets/large-files-custom-folder-and-ai-radar/01-large-files-custom-folder-and-ai-radar.md`

## 实施步骤
1. **核心层扩展**：
   - 在 `crates/appcycle-core/src/large_files.rs` 声明 `pub mod report;`，为 `LargeFileKind` 增加 `AiModel` 变体及扩展名分类与双语标签，新增 `scan_large_files_in_custom_dir(dir: &Path, min_mb: u64, limit: usize) -> Result<LargeFilesReport, String>`（严格校验受保护路径、符号链接与非目录）。
   - 新建 `crates/appcycle-core/src/large_files/report.rs`，实现 `format_large_files_markdown`、`export_large_files_markdown_to_dir`、`export_large_files_markdown_to_downloads`（使用 `write_file_atomic_nofollow` 与 `0o600` 权限）及完整单元测试。
   - 确保 `crates/appcycle-core/src/large_files.rs` 与 `report.rs` 均严格 ≤ 800 行，生产代码零 `.unwrap()` / `.expect()` / `panic!()`。
2. **状态与 UI 接线**：
   - 在 `src/views/roadmap_state.rs` 的 `LargeFilesUiState` 增加 `custom_root: Option<String>` 与 `stale_only: bool`。
   - 新建 `src/views/large_files_view/actions.rs`（由 `src/views/large_files_view.rs` 通过 `mod actions;` 引入），承载 `pick_large_files_folder_action`、`reset_large_files_roots_action`、`copy_large_files_markdown_action`、`export_large_files_markdown_action` 及可见项计算辅助函数（同步应用 `kind_filter` 与 `stale_only`）。
   - 更新 `src/views/large_files_view.rs`：支持 `LargeFileKind::AiModel` 徽章与色标，支持自定义目录扫描/删除 `allowed_roots` 联动，渲染「选择目录」「恢复默认」「仅看陈旧 (180天+)」「复制 Markdown」「导出 Markdown」交互按钮与当前目录提示。
   - 在 `src/i18n/large_files.rs` 补齐所有中英双语文案。
3. **验证**：
   - 运行定向及 crate 单测：`APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core large_files`
   - 运行格式、clippy 与护栏检查：`cargo fmt --all -- --check`、`APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`、`./scripts/verify_guards.sh`。

## 验收检查清单
- [ ] `LargeFileKind::AiModel` 正确分类 `.gguf`/`.safetensors`/`.onnx`/`.ckpt`/`.pt`/`.pth`/`.mlmodel`/`.mlx`/`.ggml`
- [ ] 自定义目录扫描拒绝受保护路径和符号链接目录，删除仅允许当前扫描根内常规文件
- [ ] 「仅看陈旧 (180天+)」同时作用于列表显示、全选当前项、删除与 Markdown 导出
- [ ] 复制/导出 Markdown 中英双语完整，导出文件落地 `~/Downloads/AppCycle-LargeFiles-<YYYYMMDD-HHMMSS>.md` 且拒绝符号链接
- [ ] 所有改动文件 ≤ 800 行，无新增外部依赖，无生产 `.unwrap()`/`.expect()`/`panic!()`
