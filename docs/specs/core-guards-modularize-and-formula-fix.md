# Core 红线拆分、Discover Formula 校验修复与跨 Worktree 热缓存加固

## 1. 背景与目标

连续功能迭代后，核心层与构建基础设施累积了三类高优先级技术债：
1. **800 行硬红线临近溢出**：`crates/appcycle-core/src/residuals/reset.rs` 已达 799 行、`crates/appcycle-core/src/batch_uninstall.rs` 已达 790 行，任何微小改动都会触发 `scripts/verify_guards.sh` 行数拦截。
2. **Discover Formula 安装校验不一致缺陷**：`crates/appcycle-core/src/discover/queue.rs` 已放行合法 Homebrew Formula 名称（如 `gtk+3`、`org/tap/tool@2`），但 `crates/appcycle-core/src/discover.rs` 的 `install_discover_item` 对 `DiscoverSource::Formula` 仍误用 `is_valid_cask_token`，导致队列中允许勾选的合法 Formula 在实际安装时被错误拦截。
3. **跨 Worktree 共享热 `CARGO_TARGET_DIR` 增量指纹错配**：`scripts/with-build-lock.sh` 让多 worktree 共享主仓 `target/` 以复用三方依赖编译缓存，但当旧基线 worktree 后于主仓构建 `appcycle-core` 时，其 `.rlib` 的 mtime 晚于主仓源码，导致主仓 `cargo test` / `cargo clippy` 误判 `appcycle-core` 为 Fresh 并链接旧版符号（虚假 `E0432`）。

本规格聚焦零外部依赖、低风险的一次性收敛加固，消除上述三类隐患。

## 2. 技术方案

### 2.1 Core 逼近红线文件单测拆分
- `crates/appcycle-core/src/residuals/reset.rs`：
  - 将自 `#[cfg(test)]` 起的全部单元测试迁移至同目录 `crates/appcycle-core/src/residuals/reset_tests.rs`；
  - 在 `reset.rs` 尾部保留：
    ```rust
    #[cfg(test)]
    #[path = "reset_tests.rs"]
    mod tests;
    ```
  - 拆分后 `reset.rs` 降至 ≤ 600 行，`reset_tests.rs` 保持 ≤ 300 行，测试行为 100% 等价。
- `crates/appcycle-core/src/batch_uninstall.rs`：
  - 将自 `#[cfg(test)]` 起的全部单元测试迁移至 `crates/appcycle-core/src/batch_uninstall_tests.rs`；
  - 在 `batch_uninstall.rs` 尾部保留：
    ```rust
    #[cfg(test)]
    #[path = "batch_uninstall_tests.rs"]
    mod tests;
    ```
  - 拆分后 `batch_uninstall.rs` 降至 ≤ 580 行，`batch_uninstall_tests.rs` 保持 ≤ 300 行，测试行为 100% 等价。

### 2.2 Discover Formula 名称校验统一
- 在 `crates/appcycle-core/src/discover.rs` 的 `install_discover_item` 中：
  - `DiscoverSource::Formula` 分支将 `!is_valid_cask_token(&item.id)` 替换为 `!queue::is_valid_formula_token(&item.id)`；
  - 保持安全护栏：`Command::new(brew).args(["install", "--", &item.id])` 仍以 `--` 隔离参数，且 `queue::is_valid_formula_token` 严格禁止前导 `-`、`..`、空白与 Shell 元字符。
- 在 `discover.rs` 补充纯函数或 `#[cfg(test)]` 单元测试（不触发真实 `brew install` 副作用）：
  - 验证 `install_discover_item` 拒绝非法 Formula（如 `-evil`、`foo;rm`、`tap/../bad`）并返回双语错误；
  - 抽出轻量纯校验函数 `validate_formula_install_id(id: &str) -> Result<(), String>`，单测覆盖 `gtk+3`、`python@3.13`、`org/tap/Tool_2` 通过校验，非法输入被拦截。

### 2.3 `scripts/with-build-lock.sh` 跨 Worktree 指纹自动刷新
- 在获取 `flock` 独占锁之后、执行目标命令之前（仅当启用了共享 `CARGO_TARGET_DIR` 且命令包含 `cargo` 时）：
  - 读取状态文件 `"$CARGO_TARGET_DIR/.appcycle-last-worktree"` 记录的上次构建 `cwd`；
  - 若当前 `cwd` 与记录值不一致：
    - 若当前 `cwd` 下存在 `crates/appcycle-core/src/lib.rs`，对其执行 `os.utime(..., None)`（等效 `touch`）；
    - 若当前 `cwd` 下存在 `src/main.rs`，一并刷新其 mtime；
    - 更新 `"$CARGO_TARGET_DIR/.appcycle-last-worktree"` 为当前 `cwd`（任何 IO 异常安全降级忽略，不阻断构建）。
  - **效果**：仅触发 workspace 自身两个本地 crate 的轻量增量重编，完全保留 `gpui` / `objc2-app-kit` 等数百个三方依赖的热缓存，彻底杜绝跨 worktree 脏 `.rlib` 误判。

## 3. 验收标准

1. `crates/appcycle-core/src/residuals/reset.rs` ≤ 600 行，`crates/appcycle-core/src/batch_uninstall.rs` ≤ 580 行，所有新增/修改 Rust 文件均 ≤ 800 行，生产代码零 `.unwrap()` / `.expect()` / `panic!()`。
2. `reset` 与 `batch_uninstall` 原有单元测试全部通过，零遗漏。
3. `discover.rs` 中 `validate_formula_install_id` 与 `install_discover_item` 对合法 Formula（含 `+`、`/`、`@`、大写字母）放行、对非法输入安全拦截，单测全绿。
4. `scripts/with-build-lock.sh` 通过 `bash -n scripts/with-build-lock.sh` 语法检查，跨目录调用时正确更新 `.appcycle-last-worktree` 并刷新 `lib.rs` mtime。
5. 通过 `./scripts/verify_guards.sh` 及定向 `cargo clippy` / `cargo test`。
