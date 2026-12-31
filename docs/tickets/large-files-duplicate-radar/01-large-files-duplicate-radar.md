# Ticket 01: 大文件雷达精确重复副本侦测与一键保留最新去重 (`large-files-duplicate-radar-01`)

## 目标
为大文件雷达增加纯 Rust 零依赖、100% 精确字节比对的重复大文件侦测能力，并在 UI 中提供重复摘要条、分组徽章、一键勾选冗余副本（保留最新）与 Markdown 重复清单复制。

## Owned Paths（严禁越界修改）
- `crates/appcycle-core/src/large_files.rs`
- `crates/appcycle-core/src/large_files/duplicates.rs`
- `src/views/large_files_view.rs`
- `src/views/large_files_view/actions.rs`
- `src/views/large_files_view/duplicates.rs`
- `docs/specs/large-files-duplicate-radar.md`
- `docs/tickets/large-files-duplicate-radar/01-large-files-duplicate-radar.md`

## 实施步骤
1. **Core 重复侦测引擎（`crates/appcycle-core/src/large_files/duplicates.rs` + `large_files.rs`）**
   - 在 `large_files.rs` 声明 `pub mod duplicates;`，为 `LargeFilesReport` 增加 `#[serde(default)] pub duplicate_groups: Vec<duplicates::DuplicateFileGroup>`，并在扫描完成构造报告时填充（保持 `large_files.rs` ≤ 785 行）。
   - 在 `large_files/duplicates.rs` 实现：
     - `DuplicateFileGroup`、`detect_duplicate_large_files`（按体积分桶 -> Unix `(dev, ino)` 硬链接去重 -> 首/中/尾 64KB 采样 FNV-1a 快筛 -> 64KB 缓冲逐块精确字节比对）；
     - 组内按 `modified_epoch` 降序选定 `keep_path`，其余归入 `redundant_paths`；
     - `total_duplicate_reclaimable_bytes`、`all_redundant_paths`、`format_duplicate_large_files_markdown`。
   - 补齐 `#[cfg(test)]` 单元测试（相同内容分组、同体积不同内容排除、硬链接不误报、Markdown 中英文导出）。
2. **UI 接入（`src/views/large_files_view/duplicates.rs` + `large_files_view.rs` + `actions.rs`）**
   - 在 `large_files_view/duplicates.rs` 实现：
     - 重复文件索引映射（`path -> (group_id, is_keep)`）；
     - 重复副本摘要横幅（含「一键勾选冗余副本（保留最新）」与「复制重复清单」按钮）；
     - 单行重复分组微徽章渲染；
     - 勾选冗余副本纯函数与单元测试（确保 `keep_path` 不被误选）。
   - 在 `large_files_view.rs` 中最小接线展示横幅与行徽章（保持文件 ≤ 760 行）。

## 验收标准
- [ ] `crates/appcycle-core/src/large_files/duplicates.rs` 单测全部通过，无新增 crate，无 `.unwrap()`/`.expect()`/`panic!()`。
- [ ] 扫描出重复大文件时自动显示重复摘要横幅与行内 `#N` 徽章；点击「一键勾选冗余副本」仅勾选冗余项并取消勾选保留项，可配合现有「移除已选」安全清理。
- [ ] 「复制重复清单」在中英文模式下均可输出清晰 Markdown 表格并弹出 Toast。
- [ ] 所有触碰文件严格 ≤ 800 行，通过 `fmt`、`clippy` 与测试门禁。
