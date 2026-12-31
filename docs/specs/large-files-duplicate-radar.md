# 大文件雷达精确重复副本侦测与一键保留最新去重

## 1. 背景与痛点
macOS 用户的 `Downloads`、`Desktop`、`Documents` 与自定义模型/素材目录中，经常散落着完全相同的巨型副本（如重复下载的 `.dmg` / `.pkg` / `.zip`、多个版本的 `.gguf` AI 模型权重、重复导出的视频素材），动辄白白吞掉数 GB 乃至数十 GB 空间。
现有大文件雷达（`Cleanup -> 大文件雷达`）仅按体积或修改时间平铺展示，用户无法一眼识别哪些大文件是字节级完全一致的冗余副本，也无法安全地“每组保留最新一份、一键勾选其余副本”。

## 2. 目标与范围
### 2.1 Core 层（`crates/appcycle-core/src/large_files/duplicates.rs` + `large_files.rs` 最小接线）
- **零新增外部 crate、100% 零哈希碰撞的两阶段精确侦测算法**：
  1. **体积分桶**：将扫描出的 `LargeFileItem` 按 `size_bytes` 分桶（仅处理 `size_bytes > 0` 且同桶 ≥ 2 个文件，并按硬链接 `(dev, ino)` 去重，避免把同一 inode 的硬链接误判为可释放空间的重复副本！）。
  2. **首尾中采样指纹快筛**：对同体积桶内每个文件读取首 `64 KiB` + 中 `64 KiB` + 尾 `64 KiB`（不足则读全文），计算 64 位 FNV-1a 采样指纹快速排除明显不同的文件。
  3. **逐块精确字节比对（`files_byte_equal`）**：对采样指纹相同的候选对，以 `64 KiB` 缓冲区逐块流式比对直至 EOF（首个差异块立即短路退出），确保 100% 字节一致、零碰撞风险。
- 新增核心数据结构（全部 `Serialize`/`Deserialize`）：
  - `DuplicateFileGroup { group_id: usize, size_bytes: u64, paths: Vec<String>, keep_path: String, redundant_paths: Vec<String>, reclaimable_bytes: u64 }`
  - 组内排序规则：按 `modified_epoch` 降序（再按路径字典序稳定兜底），最新一份自动标记为 `keep_path`（建议保留），其余为 `redundant_paths`，`reclaimable_bytes = size_bytes * redundant_paths.len() as u64`。
- 在 `LargeFilesReport` 新增 `#[serde(default)] pub duplicate_groups: Vec<duplicates::DuplicateFileGroup>`（保持兼容，扫描结束在后台线程直接计算，耗时仅毫秒级）。
- 新增辅助函数：
  - `detect_duplicate_large_files(items: &[LargeFileItem]) -> Vec<DuplicateFileGroup>`
  - `total_duplicate_reclaimable_bytes(groups: &[DuplicateFileGroup]) -> u64`
  - `all_redundant_paths(groups: &[DuplicateFileGroup]) -> Vec<String>`
  - `format_duplicate_large_files_markdown(report: &LargeFilesReport, loc: Locale) -> String`

### 2.2 UI 层（`src/views/large_files_view.rs`、`src/views/large_files_view/actions.rs`、`src/views/large_files_view/duplicates.rs`）
- **无需修改 `roadmap_state.rs`**：完全复用已有 `self.roadmap.large_files.report` 与 `selected_paths`。
- 新增 `src/views/large_files_view/duplicates.rs` 承载重复副本 UI 与动作辅助：
  - 当 `report.duplicate_groups` 非空时，在筛选栏下方展示紧凑高质感的 **「重复大文件摘要横幅」**：
    - 展示「发现 N 组重复副本 · 共 M 个冗余文件 · 可释放 X GB」；
    - 提供 **「一键勾选冗余副本（保留最新）/ Select Redundant (Keep Newest)」** 按钮：将当前所有 `redundant_paths` 加入 `selected_paths`（并自动取消勾选对应的 `keep_path` 防止误删全部副本），弹出清晰双语 Toast 引导用户核对后点击「移除已选」安全移入废纸篓；
    - 提供 **「复制重复清单 / Copy Duplicates」** 按钮：将 `format_duplicate_large_files_markdown` 写入剪贴板并 Toast 反馈。
  - 在大文件列表每一行中：
    - 若文件属于某个重复组，在名称行展示清晰微徽章：
      - 保留项显示「重复 #N · 最新保留 / Dup #N · Keep Newest」（中性/柔绿）；
      - 冗余项显示「重复 #N · 冗余副本 / Dup #N · Redundant」（警告橙）。
- 严格遵守 `<= 800` 行红线：`crates/appcycle-core/src/large_files.rs` 仅新增 ~12 行接线（保持 ≤ 780 行），`src/views/large_files_view.rs` 将渲染委托给 `duplicates.rs` 子模块（保持 ≤ 740 行）。

## 3. 非目标与技术红线
- 不修改 `src/views/roadmap_state.rs`、`src/app_view.rs`、`crates/appcycle-core/src/lib.rs`。
- 零新增外部 crate；生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- 硬链接同 inode 文件严禁计入重复副本，防止误导释放空间。

## 4. 验证策略
- 单元测试（`crates/appcycle-core/src/large_files/duplicates.rs`）：
  1. 相同内容不同文件名正确聚为一组，且按 `modified_epoch` 选出最新一份为 `keep_path`，`reclaimable_bytes` 精确；
  2. 同体积但首/中/尾字节不同的文件被准确排除，不误报；
  3. 指向同一 inode 的硬链接不计为重复副本；
  4. `format_duplicate_large_files_markdown` 中英文输出格式与路径转义正确。
- UI 逻辑单测（`src/views/large_files_view/duplicates.rs`）：验证「一键勾选冗余副本」会自动排除 `keep_path` 并勾选所有 `redundant_paths`。
- 构建检查：`cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core large_files`、`cargo test --locked --bin appcycle`。
