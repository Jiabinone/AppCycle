# startup-bundle-path-01 · 多语言应用路径正确识别启动项来源

[规格](../../specs/startup-bundle-path.md)

从原始路径识别最外层应用包，统一发布者推断和关联应用的大小写规则。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav startup`
- owned_paths:
  - `crates/appcycle-core/src/startup.rs`
  - `crates/appcycle-core/src/models.rs`
  - `crates/appcycle-core/src/startup/bundle_path.rs`

## 验收边界

- 发布者与关联应用使用一致的包路径，混合语言名称无越界且保留原始显示。
- 非应用路径不会被截为假包，已有 Homebrew 和标签规则不回退。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
