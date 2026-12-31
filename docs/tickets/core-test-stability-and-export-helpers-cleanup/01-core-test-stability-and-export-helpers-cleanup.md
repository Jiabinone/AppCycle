# Ticket 01: Core 单测稳定性修复、导出辅助函数收敛与 `doctor.rs` 拆分

- **ID**: `core-test-stability-and-export-helpers-cleanup-01`
- **Spec**: `docs/specs/core-test-stability-and-export-helpers-cleanup.md`
- **类型**: 防滚雪球技术债整理（`is_cleanup: true`）
- **改动范围（Owned Paths）**:
  - `crates/appcycle-core/src/tests_runtime.rs`
  - `crates/appcycle-core/src/doctor.rs`
  - `crates/appcycle-core/src/doctor/tests.rs`
  - `crates/appcycle-core/src/fs_utils.rs`
  - `crates/appcycle-core/src/history.rs`
  - `crates/appcycle-core/src/space_lens.rs`
  - `crates/appcycle-core/src/large_files/report.rs`
  - `crates/appcycle-core/src/default_apps.rs`

## 任务清单
1. **修复 `tests_runtime.rs` worktree 路径断言**：
   - 将 `native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof` 中的 `assert!(cwd.contains("AppCycle"))` 改为比对 `canonicalize(cwd)` 与 `canonicalize(std::env::current_dir())`（失败时回退原始路径比对）。
2. **拆分 `doctor.rs`（797 行）单元测试**：
   - 新建 `crates/appcycle-core/src/doctor/tests.rs`，移入原 `doctor.rs` 末尾 `#[cfg(test)] mod tests` 内全部单测，在 `doctor.rs` 末尾声明 `#[cfg(test)] mod tests;`。
   - 不改动 `crates/appcycle-core/src/lib.rs`。
3. **抽离 `fs_utils.rs` 共享辅助函数并消除重复**：
   - 在 `fs_utils.rs` 新增 `escape_markdown_cell`、`format_compact_local_timestamp`、`compact_local_timestamp_now`、`unique_export_path` 及单元测试。
   - 让 `history.rs`、`space_lens.rs`、`large_files/report.rs`、`default_apps.rs` 复用 `fs_utils` 辅助函数，删去各自重复的私有实现；`history.rs` 与 `default_apps.rs` 接入 `unique_export_path` 防同秒连续导出覆写，并补充同秒防覆写单测。
4. **门禁验证**：
   - 执行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core`、`./scripts/verify_guards.sh` 确保全绿。

## 验收标准
- [ ] 在隔离 worktree 路径下 `cargo test --locked -p appcycle-core` 100% 全绿，不再出现 `native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof` 失败。
- [ ] `crates/appcycle-core/src/doctor.rs` 行数显著低于 700 行，所有受触及文件均 ≤ 800 行且生产代码零 `.unwrap()` / `.expect()` / `panic!()`。
- [ ] `fs_utils.rs` 新增辅助函数被 4 个模块实际复用，且 `history.rs` / `default_apps.rs` 同秒连续导出不会覆盖既有文件。
- [ ] `./scripts/verify_guards.sh` 与 rustfmt/clippy/test 全项通过。
