# Spec: UI/CLI 轻量整理（瘦身确认框联动禁用、Brew AutoDeps 反查依赖、CLI `ps --markdown` 帮助补齐）

## 1. 背景与目标
本规格一次性收敛 3 项小粒度、高确定性的 UI/CLI 挂账项，提升交互防呆与文档一致性：
1. **挂账 `[4]`（瘦身确认弹窗防误点）**：当 Universal 二进制瘦身预估返回 `blocked_reason`（MAS/沙盒）或 `binary_count == 0` 时，弹窗目前仅更新描述文案，确认按钮仍可点击并触发必败执行。需在 `NativeConfirmModal` 支持禁用确认态，联动置灰确认按钮并拦截点击与 Enter 快捷键提交。
2. **挂账 `[15]`（Brew AutoDeps 只读反查依赖）**：Homebrew 控制台当前仅在 `Leaves` 列表提供「反查依赖 / Used By」，而用户排查「为什么这个自动依赖被装在机器上」时最常查看的是 `AutoDeps` 列表。需为 `AutoDeps` 行尾接入只读「反查依赖 / Used By」按钮。
3. **挂账 `[44]`（CLI 帮助补全 `--markdown`）**：`appcycle ps` 已支持 `--markdown` 导出，但 `src/i18n/cli.rs` 中英文 `help_text` 尚未列出该参数。

## 2. 功能与架构设计

### 2.1 `NativeConfirmModal` 联动禁用确认按钮
- 文件：`src/views/snapshot_prompt.rs`、`src/views/reset_modal.rs`
- 在 `NativeConfirmModal` 新增字段 `pub(crate) confirm_disabled: bool`（所有既有构造处默认初始化为 `false`）。
- 在 `reset_modal.rs` 新增纯函数 `should_disable_slim_confirm(estimate: Result<&SlimEstimate, &str>) -> bool`：
  - `Ok(est)` 且 `est.blocked_reason.is_some() || est.binary_count == 0` 时返回 `true`；
  - 其他情况（含可瘦身或预估异常）返回 `false`。
- 在 `run_universal_slim` 异步预估回写 `modal.detail` 时，同步设置 `modal.confirm_disabled = should_disable_slim_confirm(estimate_res.as_ref().map_err(|e| e.as_str()))`。
- 在 `snapshot_prompt.rs`：
  - `accept_native_confirm_modal` 开头若检测到 `self.confirm_modal.as_ref().is_some_and(|m| m.confirm_disabled)` 则直接 `return`（同时拦截按钮点击与 `search_input.rs` 的 Enter 快捷键）。
  - `render_native_confirm_modal` 中当 `modal.confirm_disabled` 为 `true` 时，确认按钮使用 `p.surface_elevated` 背景 + `p.border` 边框 + `p.text_subtle` 文字（无 `cursor_pointer` 与 hover 高亮，且不触发提交），视觉上明确传达不可执行状态。

### 2.2 Homebrew `AutoDeps` 行尾接入只读「反查依赖 / Used By」
- 文件：`src/views/brew_hub_extra.rs`、`src/views/brew_hub_view.rs`
- 为 `render_brew_uses_button` 增加 `id_prefix: &'static str` 参数（如 Leaves 传 `"brew-pkg-uses"`，AutoDeps 传 `"brew-dep-uses"`）并添加 `.whitespace_nowrap()`，避免不同标签页或窄窗下按钮折行或元素 ID 冲突。
- 在 `src/views/brew_hub_view.rs` 的 `BrewHubFilter::AutoDeps` 分支每行末尾追加 `.children(self.render_brew_uses_button("brew-dep-uses", i, pkg, false, cx))`（仅只读反查，不暴露卸载按钮）。
- 严格控制 `brew_hub_view.rs` 行数 ≤ 780 行（当前 766 行）。

### 2.3 `src/i18n/cli.rs` 补全 `appcycle ps --markdown` 帮助说明
- 文件：`src/i18n/cli.rs`
- 将中英文 `help_text` 中的 `appcycle ps` 用法行更新为：
  - `appcycle ps [--orphans] [--cpu] [--limit N] [--json] [--markdown]`
- 在 `src/i18n/cli.rs` 末尾补充轻量 `#[cfg(test)] mod tests` 校验中英文 `help_text` 均包含 `appcycle ps [--orphans] [--cpu] [--limit N] [--json] [--markdown]`。

## 3. 边界与约束
- 严禁修改 `Cargo.toml`、`Cargo.lock`、`src/search_input.rs` 或任何被在途票占用的文件。
- 生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- 所有改动文件严格 ≤ 800 行。

## 4. 验证计划
- 在 `src/views/reset_modal.rs` 补充 `should_disable_slim_confirm` 单元测试（覆盖 `blocked_reason = Some(...)`、`binary_count == 0`、正常可瘦身 `binary_count > 0` 与 `Err(...)` 四种情形）。
- 在 `src/i18n/cli.rs` 补充中英文 `help_text` 包含 `ps` `--markdown` 参数的单元测试。
- 运行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --bin appcycle` 与 `./scripts/verify_guards.sh` 全绿。
- 主控合入后按需执行 Zero-Hijack `--nav discover` 与 `--nav apps` 视觉快检。