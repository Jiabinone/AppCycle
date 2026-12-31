# Ticket 01: UI/CLI 轻量整理（瘦身确认框联动禁用、Brew AutoDeps 反查依赖、CLI `ps --markdown` 帮助补齐）

- **Spec**: `docs/specs/ui-cli-polish-slimmer-modal-brew-deps-and-help.md`
- **Owned Paths**:
  - `src/views/snapshot_prompt.rs`
  - `src/views/reset_modal.rs`
  - `src/views/brew_hub_view.rs`
  - `src/views/brew_hub_extra.rs`
  - `src/i18n/cli.rs`
  - `docs/specs/ui-cli-polish-slimmer-modal-brew-deps-and-help.md`
  - `docs/tickets/ui-cli-polish-slimmer-modal-brew-deps-and-help/01-ui-cli-polish-slimmer-modal-brew-deps-and-help.md`

## 任务清单
1. **`NativeConfirmModal` 禁用确认态**（`src/views/snapshot_prompt.rs`、`src/views/reset_modal.rs`）：
   - `NativeConfirmModal` 新增 `pub(crate) confirm_disabled: bool`（既有构造点默认 `false`）；
   - `accept_native_confirm_modal` 拦截 `confirm_disabled == true`（同时覆盖鼠标点击与 Enter 快捷键）；
   - `render_native_confirm_modal` 在 `confirm_disabled == true` 时将确认按钮渲染为置灰不可点击样式；
   - `reset_modal.rs` 新增 `should_disable_slim_confirm` 并在异步预估回写时更新 `modal.confirm_disabled`，补充对应单元测试。
2. **Homebrew `AutoDeps` 反查依赖按钮**（`src/views/brew_hub_extra.rs`、`src/views/brew_hub_view.rs`）：
   - `render_brew_uses_button` 增加 `id_prefix: &'static str` 参数并加上 `.whitespace_nowrap()`；
   - `BrewHubFilter::Leaves` 传 `"brew-pkg-uses"`，`BrewHubFilter::AutoDeps` 行尾接入只读 `"brew-dep-uses"` 按钮（不加卸载按钮）。
3. **CLI 帮助文案补齐**（`src/i18n/cli.rs`）：
   - 中英文 `help_text` 为 `appcycle ps` 补全 `[--markdown]` 参数；
   - 补充中英文 `help_text` 断言单测。

## 验收标准
- 所有改动文件严格 ≤ 800 行（重点关注 `src/views/brew_hub_view.rs` ≤ 780 行）。
- 生产代码无 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --bin appcycle` 与 `./scripts/verify_guards.sh` 全部通过。