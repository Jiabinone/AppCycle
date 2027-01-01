# launch-preference-scope-01 · 临时启动参数不随其他偏好写回

[规格](../../specs/launch-preference-scope.md)

跟踪当前窗口的启动覆盖。普通保存只写入用户实际修改的偏好，后续常规启动沿用磁盘上的原设置。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav settings`
- owned_paths:
  - `src/launch_opts.rs`
  - `src/app_view.rs`
  - `src/views/settings_profile.rs`
  - `crates/appcycle-core/src/settings.rs`

## 验收边界

- 无关偏好可保存且不落盘本次语言、主题、离线、扫描和托盘覆盖。
- 失败不错误解除覆盖，不短暂将后台联网策略切换为磁盘值。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
