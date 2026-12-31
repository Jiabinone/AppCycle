# Ticket 01: Core 红线拆分、Discover Formula 校验修复与跨 Worktree 热缓存加固

- **Ticket ID**: `core-guards-modularize-and-formula-fix-01`
- **对应 Spec**: `docs/specs/core-guards-modularize-and-formula-fix.md`
- **类型**: 整理与加固（`is_cleanup: true`）
- **复杂度**: `standard`
- **是否涉及 UI**: `false`

## Owned Paths（严禁越界修改）
- `crates/appcycle-core/src/residuals/reset.rs`
- `crates/appcycle-core/src/residuals/reset_tests.rs`（新建）
- `crates/appcycle-core/src/batch_uninstall.rs`
- `crates/appcycle-core/src/batch_uninstall_tests.rs`（新建）
- `crates/appcycle-core/src/discover.rs`
- `scripts/with-build-lock.sh`
- `docs/specs/core-guards-modularize-and-formula-fix.md`
- `docs/tickets/core-guards-modularize-and-formula-fix/01-core-guards-modularize-and-formula-fix.md`

## 实施步骤

1. **拆分 `residuals/reset.rs` 单元测试**：
   - 将 `crates/appcycle-core/src/residuals/reset.rs` 中 `#[cfg(test)] mod tests { ... }` 的主体移入 `crates/appcycle-core/src/residuals/reset_tests.rs`（使用 `use super::*;`）；
   - 在 `reset.rs` 尾部保留 `#[cfg(test)] #[path = "reset_tests.rs"] mod tests;`；
   - 核对拆分后 `reset.rs` 行数 ≤ 600 行。
2. **拆分 `batch_uninstall.rs` 单元测试**：
   - 将 `crates/appcycle-core/src/batch_uninstall.rs` 中 `#[cfg(test)] mod tests { ... }` 的主体移入 `crates/appcycle-core/src/batch_uninstall_tests.rs`（使用 `use super::*;`）；
   - 在 `batch_uninstall.rs` 尾部保留 `#[cfg(test)] #[path = "batch_uninstall_tests.rs"] mod tests;`；
   - 核对拆分后 `batch_uninstall.rs` 行数 ≤ 580 行。
3. **修复 `discover.rs` 的 Formula 校验**：
   - 新增内部辅助函数 `fn validate_formula_install_id(id: &str) -> Result<(), String>`，调用 `queue::is_valid_formula_token(id)`，失败时返回 `crate::i18n_err::err_cn_colon("非法的 Formula 名称", "Invalid Formula name", id)`；
   - 在 `install_discover_item` 的 `DiscoverSource::Formula` 分支改为 `validate_formula_install_id(&item.id)?;`；
   - 在 `discover.rs` 的 `#[cfg(test)]` 模块中新增单测，覆盖 `gtk+3`、`python@3.13`、`oven-sh/bun/bun`、`MyOrg/tap/Tool_2` 通过校验，以及 `-flag`、`foo;bar`、`a/../b`、`""` 被拦截（同时验证 `install_discover_item` 对非法 Formula 直接返回 `Err`）。
   - 注意确保 `discover.rs` 总行数保持 ≤ 800 行（当前 773 行，新增约 18–22 行，控制在 ≤ 798 行）。
4. **加固 `scripts/with-build-lock.sh` 跨 worktree 指纹刷新**：
   - 在内嵌 Python 脚本持有 `flock` 锁之后、启动子进程之前：
     - 读取 `target_dir = env.get("CARGO_TARGET_DIR")` 与 `cwd = os.getcwd()`；
     - 判断目标命令是否涉及 `cargo`（如任意参数为 `cargo` 或以 `/cargo` 结尾，或 `scripts/check.sh`）；
     - 若 `target_dir` 非空且命令涉及 cargo/check，比较 `os.path.join(target_dir, ".appcycle-last-worktree")` 内容与 `cwd`；
     - 若不同，对存在的 `crates/appcycle-core/src/lib.rs` 与 `src/main.rs` 调用 `os.utime(p, None)`，并将新 `cwd` 写入 `.appcycle-last-worktree`（均包裹 `try/except OSError` 安全降级）。

## 验证命令

```bash
bash -n scripts/with-build-lock.sh
./scripts/verify_guards.sh
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked -p appcycle-core --all-targets -- -D warnings
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core residuals::reset
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core batch_uninstall
APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core discover
```
