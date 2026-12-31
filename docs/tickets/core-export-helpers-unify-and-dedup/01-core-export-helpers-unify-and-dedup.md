# Ticket 01: Core 层导出辅助收敛与全量防同秒覆写加固

## 目标
消化清理队列 `[42]`、`[43]`：消除 `crates/appcycle-core` 多个导出模块中重复的 `escape_md_cell` / `compact_local_timestamp` 实现，并全量接入 `fs_utils::unique_export_path` 防止同一秒内连续导出互相覆写。

## 允许修改的文件 (`owned_paths`)
- `crates/appcycle-core/src/space_lens.rs`
- `crates/appcycle-core/src/large_files/report.rs`
- `crates/appcycle-core/src/storage_trend_report.rs`
- `crates/appcycle-core/src/proc_ports.rs`
- `crates/appcycle-core/src/extensions_clean/report.rs`
- `crates/appcycle-core/src/migration/report.rs`
- `crates/appcycle-core/src/apfs_snapshots_report.rs`

## 实施步骤
1. **收敛重复辅助函数**：
   - 在 `storage_trend_report.rs`、`proc_ports.rs` 中移除私有 `escape_md_cell`，统一调用 `crate::fs_utils::escape_markdown_cell`。
   - 在 `proc_ports.rs`、`extensions_clean/report.rs`、`migration/report.rs` 中移除私有 `compact_local_timestamp`，统一调用 `crate::fs_utils::compact_local_timestamp_now`。
2. **接入 `unique_export_path`**：
   - 在 7 个模块的 `*_to_dir_at` / `*_to_dir` 导出函数中，将 `dir.join(format!("AppCycle-...-{stamp}.<ext>"))` 替换为 `crate::fs_utils::unique_export_path(dir, &format!("AppCycle-...-{stamp}"), "<ext>")`。
   - 保留所有导出目录非符号链接校验与 `write_file_atomic_nofollow(..., 0o600)` 调用。
3. **补强单元测试**：
   - 针对 `space_lens.rs`、`large_files/report.rs`、`storage_trend_report.rs`、`proc_ports.rs` 等模块补充同秒重复导出测试，断言首份文件完整保留且第二份文件名自动带 `-2` 后缀。
   - 更新 `large_files/report.rs` 中关于已有同名符号链接文件的测试断言：验证写入自动落盘到 `-2.md` 且符号链接目标 `victim` 保持 `"untouched"`，同时保持符号链接目录返回 `Err`。

## 验证命令
```bash
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked -p appcycle-core --all-targets -- -D warnings
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core space_lens
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core large_files::report
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core storage_trend_report
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core proc_ports
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core extensions_clean::report
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core migration::report
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core apfs_snapshots_report
./scripts/verify_guards.sh
```
