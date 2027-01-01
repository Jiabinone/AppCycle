# brew-update-identity-01 · 分离同名 Homebrew Cask 和 Formula 的更新状态

[规格](../../specs/brew-update-identity.md)

为两种包生成独立的进度和勾选标识，保留对历史忽略键的只读兼容。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav updates`
- owned_paths:
  - `crates/appcycle-core/src/models.rs`
  - `crates/appcycle-core/src/updates_report/plan.rs`
  - `crates/appcycle-core/src/settings.rs`

## 验收边界

- 两种包的稳定键与选择键均不同，选择一项只能产生一种包的执行计划。
- 旧规则可读取并照常移除，新规则互不干扰，保持版本敏感性。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
