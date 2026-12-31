# Core 层导出辅助函数收敛与全量防同秒覆写加固

## 1. 背景与目标
此前 `core-test-stability-and-export-helpers-cleanup-01` 已在 `crates/appcycle-core/src/fs_utils.rs` 提供公共辅助函数：
- `escape_markdown_cell(raw: &str) -> String`
- `compact_local_timestamp_now() -> String`
- `unique_export_path(dir: &Path, stem: &str, ext: &str) -> PathBuf`

但仍有多个核心导出模块保留私有重复实现或直接拼接单次时间戳路径（同一秒内连续导出会直接原子覆写前一份文件）。本规格将这批模块统一收敛至 `fs_utils`，消除重复代码并全量加固防同秒覆写能力。

## 2. 范围与模块清单
仅修改以下 7 个 `crates/appcycle-core/src/` 模块（零新增外部 crate、不改动 `lib.rs` 或公共函数签名）：
1. `crates/appcycle-core/src/space_lens.rs`
2. `crates/appcycle-core/src/large_files/report.rs`
3. `crates/appcycle-core/src/storage_trend_report.rs`
4. `crates/appcycle-core/src/proc_ports.rs`
5. `crates/appcycle-core/src/extensions_clean/report.rs`
6. `crates/appcycle-core/src/migration/report.rs`
7. `crates/appcycle-core/src/apfs_snapshots_report.rs`

## 3. 功能与技术要求
1. **收敛重复辅助实现**：
   - 删除 `storage_trend_report.rs`、`proc_ports.rs` 中的私有 `escape_md_cell`，改用 `crate::fs_utils::escape_markdown_cell`。
   - 删除 `proc_ports.rs`、`extensions_clean/report.rs`、`migration/report.rs` 中的私有 `compact_local_timestamp`，改用 `crate::fs_utils::compact_local_timestamp_now`。
2. **全量接入 `unique_export_path` 防同秒覆写**：
   - 上述 7 个模块的所有文件导出路径生成均改为调用 `crate::fs_utils::unique_export_path(dir, &format!("AppCycle-<Domain>-{stamp}"), ext)`：
     - `space_lens.rs`: `AppCycle-SpaceLens-{stamp}`, `"md"`
     - `large_files/report.rs`: `AppCycle-LargeFiles-{stamp}`, `"md"`
     - `storage_trend_report.rs`: `AppCycle-StorageTrend-{stamp}`, `"json"`
     - `proc_ports.rs`: `AppCycle-Ports-{stamp}`, `"json"`
     - `extensions_clean/report.rs`: `AppCycle-Extensions-{stamp}`, `"json"`
     - `migration/report.rs`: `AppCycle-Migration-Diff-{stamp}`, `"md"`
     - `apfs_snapshots_report.rs`: `AppCycle-APFS-Snapshots-{stamp}`, `"json"`
   - 保持现有全部安全护栏不变：拒绝符号链接导出目录、文件权限 `0o600`、调用 `write_file_atomic_nofollow` 原子防软链写入。
3. **单测同步与安全语义**：
   - 当目录中已存在同时间戳文件（或同名符号链接）时，`unique_export_path` 会跳过已有条目生成 `-2.<ext>`，不会覆写既有文件或符号链接目标；需同步调整依赖固定路径撞软链的旧断言（如 `large_files/report.rs`），明确验证 `victim` 内容未被篡改、导出返回 `-2.md` 且目录级符号链接仍被拒绝。
   - 至少在 `space_lens.rs`、`large_files/report.rs`、`storage_trend_report.rs`、`proc_ports.rs` 中补充同秒二次导出生成 `-2` 后缀且不覆写首份文件的单元测试。

## 4. 红线与验收标准
- 所有涉及文件保持严格 `<= 800` 行，生产代码零 `.unwrap()` / `.expect()` / `panic!()`。
- `cargo clippy --locked -p appcycle-core --all-targets -- -D warnings` 零警告。
- `cargo test --locked -p appcycle-core` 覆盖上述 7 个模块全部测试全绿。
