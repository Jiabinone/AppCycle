# Spec: Core 单测稳定性修复、导出辅助函数收敛与 `doctor.rs` 模块拆分

## 1. 背景与目标
在多轮特性迭代后，`crates/appcycle-core` 积累了三类典型技术债：
1. **隔离 worktree 单测假失败**：`tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof` 硬编码断言 `cwd.contains("AppCycle")`，导致任何不在名为 `AppCycle` 的目录下（如自动演化的隔离 worktree）运行 `cargo test --locked -p appcycle-core` 时必然出现 1 项失败，反复产生挂账噪音。
2. **`doctor.rs` 逼近 800 行护栏红线**：当前 `crates/appcycle-core/src/doctor.rs` 已达 797 行，仅差 3 行触及 `scripts/verify_guards.sh` 单文件 ≤ 800 行红线，后续难以安全维护。
3. **导出辅助逻辑重复与同秒导出覆写风险**：`escape_md_cell` 与 `compact_local_timestamp` 在 `history.rs`、`space_lens.rs`、`large_files/report.rs` 等多个模块重复实现，且 `history.rs`、`default_apps.rs` 在同一秒内连续导出会直接覆写同名时间戳文件。

本规格以最小侵入、零新增依赖、零公共 API 破坏的方式一次性清理上述三类技术债。

## 2. 功能与架构设计

### 2.1 修复 `tests_runtime.rs` 目录断言
- 文件：`crates/appcycle-core/src/tests_runtime.rs`
- 在 `native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof` 中，将 `assert!(cwd.contains("AppCycle"));` 替换为与当前进程真实工作目录比对：
  - 读取 `std::env::current_dir()`；
  - 对 `Path::new(&cwd)` 与 `current_dir` 分别做 `std::fs::canonicalize`（若任一失败则退回原始路径比较），断言两者相等，从而兼容 macOS `/var` → `/private/var` 软链接及任意 worktree 目录名。

### 2.2 拆分 `doctor.rs` 单元测试至独立子模块
- 文件：`crates/appcycle-core/src/doctor.rs`、新建 `crates/appcycle-core/src/doctor/tests.rs`
- 保持 `crates/appcycle-core/src/lib.rs` 不变（维持 `pub mod doctor;`）。
- 将 `doctor.rs` 末尾的 `#[cfg(test)] mod tests { ... }` 整体迁移至 `crates/appcycle-core/src/doctor/tests.rs`，并在 `doctor.rs` 末尾保留 `#[cfg(test)] mod tests;` 声明。
- 拆分后 `doctor.rs` 降至约 645 行，`doctor/tests.rs` 约 160 行，均远低于 800 行红线；所有既有单测名称与断言保持 100% 一致。

### 2.3 在 `fs_utils.rs` 抽离共享导出与 Markdown 辅助函数
- 文件：`crates/appcycle-core/src/fs_utils.rs`
- 新增 4 个纯函数（生产代码零 `.unwrap()` / `.expect()` / `panic!()`）：
  1. `pub fn escape_markdown_cell(raw: &str) -> String`：将 `\r`/`\n` 折叠为单空格、将 `|` 转义为 `\|` 并 `trim()`。
  2. `pub fn format_compact_local_timestamp(unix_secs: i64, offset_secs: i64) -> String`：输出 `YYYYMMDD-HHMMSS` 紧凑本地时间戳（使用与现有实现一致的公历转换算法）。
  3. `pub fn compact_local_timestamp_now() -> String`：基于 `SystemTime::now()` 与 `crate::release_date::local_utc_offset_secs()` 调用 `format_compact_local_timestamp`。
  4. `pub fn unique_export_path(dir: &Path, stem: &str, ext: &str) -> PathBuf`：优先返回 `dir.join(format!("{stem}.{ext}"))`；若该路径已存在（`std::fs::symlink_metadata(&candidate).is_ok()`），按序探测 `"{stem}-2.{ext}"`、`"{stem}-3.{ext}"`…直至找到不存在的路径（上限如 `1000` 防极端死循环）。
- 复用收敛：
  - `crates/appcycle-core/src/history.rs`：删除本地重复的 `escape_md_cell` 与 `format_compact_local_timestamp`，改用 `crate::fs_utils::{escape_markdown_cell, format_compact_local_timestamp, unique_export_path}`；导出路径生成改为通过 `unique_export_path` 防同秒覆写（保持首次导出仍为 `AppCycle-History-<YYYYMMDD-HHMMSS>.json`）。
  - `crates/appcycle-core/src/default_apps.rs`：导出路径生成改用 `crate::fs_utils::{compact_local_timestamp_now, unique_export_path}`，保持首次导出仍为 `AppCycle-DefaultApps-<YYYYMMDD-HHMMSS>.json`，同秒二次导出自动追加 `-2` 后缀。
  - `crates/appcycle-core/src/space_lens.rs`：删除本地重复的 `escape_md_cell` 与 `compact_local_timestamp`，改用 `crate::fs_utils::{escape_markdown_cell, compact_local_timestamp_now}`。
  - `crates/appcycle-core/src/large_files/report.rs`：删除本地重复的 `escape_md_cell` 与 `compact_local_timestamp`，改用 `crate::fs_utils::{escape_markdown_cell, compact_local_timestamp_now}`。

## 3. 边界与约束
- 严禁修改 `Cargo.toml`、`Cargo.lock`、`crates/appcycle-core/src/lib.rs` 或任何 UI 文件。
- 所有改动文件严格 ≤ 800 行；生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- 保持所有既有公开函数签名和导出文件命名格式向后兼容（仅在同秒冲突时追加 `-2`、`-3`）。

## 4. 验证计划
- 在 `crates/appcycle-core/src/fs_utils.rs` 新增单元测试覆盖：
  - `escape_markdown_cell` 处理换行、管道符与首尾空白；
  - `format_compact_local_timestamp` 处理 UTC 与 UTC+8 偏移；
  - `unique_export_path` 在无冲突、单次冲突、多次冲突时的命名递增。
- 在 `history.rs` 与 `default_apps.rs` 验证同秒连续导出至同一临时目录不会覆盖已有文件，且首次导出文件名与既有断言完全兼容。
- 运行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked -p appcycle-core` 与 `./scripts/verify_guards.sh` 全绿（包括 `tests_runtime::native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof` 在隔离 worktree 下通过）。
