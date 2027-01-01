# adopt-progress-order-01 · 应用接管进度抵御乱序下载提示

[规格](../../specs/adopt-progress-order.md)

将接管中的下载、登记与完成进度按先后顺序推进，旧消息不能覆盖较晚的状态。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav apps`
- owned_paths:
  - `crates/appcycle-core/src/adopt.rs`
  - `crates/appcycle-core/src/adopt/progress.rs`

## 验收边界

- 进度范围始终合法，迟到消息不会使登记和完成提示回退。
- 单项及批量接管复用相同进度入口，按隔离样本复验。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
