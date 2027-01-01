# brew-running-source-01 · 运行中应用不再隐藏同名 Formula 更新

[规格](../../specs/brew-running-source.md)

按来源和包类型判断桌面应用运行状态，跳过运行中应用时保留独立的 Formula 更新。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav updates`
- owned_paths:
  - `crates/appcycle-core/src/updates_report/plan.rs`
  - `src/cli_updates.rs`
  - `crates/appcycle-core/src/homebrew.rs`
  - `crates/appcycle-core/src/homebrew_upgrade.rs`

## 验收边界

- 只有与正在运行的桌面程序相关的更新受影响。
- 开启跳过后同名 Formula 仍可见且可选，原 Cask 保护继续生效。
- 单包升级参数与日志显式区分包类型，纯参数测试覆盖同名情况，不运行外部命令。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
