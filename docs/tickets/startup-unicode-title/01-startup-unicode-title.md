# startup-unicode-title-01 · 启动项保留多语言服务名

[规格](../../specs/startup-unicode-title.md)

识别 Homebrew 与 JetBrains 的固定前缀时只忽略 ASCII 大小写，直接从原始名称取后缀。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav startup`
- owned_paths:
  - `crates/appcycle-core/src/models.rs`
  - `crates/appcycle-core/src/tests_wonderbox.rs`

## 验收边界

- 三个前缀均保留原名后缀，空后缀回退原标签。
- 多语言服务名可用于列表、报告与排序，徽标和图标保持一致。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
