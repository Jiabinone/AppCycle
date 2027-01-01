# custom-source-preserve-01 · 自定义软件源损坏时保护原文件

[规格](../../specs/custom-source-preserve.md)

只有首次使用才提供示例。现有配置异常时提示用户并拒绝覆盖，正常保存和导出使用私有原子写入。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav discover`
- owned_paths:
  - `crates/appcycle-core/src/discover.rs`
  - `crates/appcycle-core/src/discover/source_store.rs`
  - `src/views/custom_source_modal.rs`
  - `crates/appcycle-core/src/fs_utils.rs`

## 验收边界

- 现有配置读取失败时不能以模板覆盖，管理器显示双语错误。
- 正常导出和保存权限为 0600，链接目标与旧临时文件保持原状。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
