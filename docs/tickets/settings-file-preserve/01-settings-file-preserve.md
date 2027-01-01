# settings-file-preserve-01 · 偏好文件损坏时阻止默认值覆盖

[规格](../../specs/settings-file-preserve.md)

保留已有异常偏好，安全回退离线状态并明确提示。文件缺失与可正常读取时保持原保存体验。

- blocked_by: [doctor-history-preserve-01]
- is_cleanup: false
- touches_ui: true
- nav: `--nav settings`
- owned_paths:
  - `crates/appcycle-core/src/settings.rs`
  - `src/app_view.rs`
  - `src/views/settings_profile.rs`
  - `src/views/settings_page.rs`

## 验收边界

- 只有缺失文件使用正常默认值，其他异常均保留离线回退且保护原件。
- 设置页提示可见，异常目标不应用导入设置，不写虚假成功历史。
- 窗口只保存到自己读过的版本。重新读取时不修改系统登录项，保留本次启动参数。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
