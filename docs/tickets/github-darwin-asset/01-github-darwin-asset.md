# github-darwin-asset-01 · 发现页正确识别 Darwin 和本机架构安装包

[规格](../../specs/github-darwin-asset.md)

复用现有 macOS 安装包选择逻辑，区分 Darwin 与 Windows，按当前运行架构选择可用安装包。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav discover`
- owned_paths:
  - `crates/appcycle-core/src/discover.rs`
  - `crates/appcycle-core/src/discover/custom_health.rs`
  - `crates/appcycle-core/src/tests_wonderbox.rs`

## 验收边界

- 不因 Darwin 含 win 误过滤，扩展名与来源过滤保持有效。
- 本机与自定义源使用一致的架构排序，明确排除的资源无匹配时不直开。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
