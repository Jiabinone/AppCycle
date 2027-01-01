# startup-label-recheck-01 · 启动项操作之前核对原始服务标签

[规格](../../specs/startup-label-recheck.md)

对单项、批量和启停入口统一验证原始服务标签。拒绝标签变化、缺失或 Apple 保护目标，保持原有系统授权边界。

- blocked_by: []
- is_cleanup: true
- touches_ui: true
- nav: `--nav startup`
- owned_paths:
  - `crates/appcycle-core/src/startup.rs`
  - `crates/appcycle-core/src/startup/identity.rs`

## 验收边界

- 用户确认的旧标签不能被磁盘上的新标签替代。原始 Unicode 标签完整匹配。
- 成功前再次检查当前文件，错误以中英文向现有调用者返回。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
