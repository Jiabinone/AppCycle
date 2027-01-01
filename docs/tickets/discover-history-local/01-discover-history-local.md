# discover-history-local-01 · 发现页支持移除单条最近搜索

[规格](../../specs/discover-history-local.md)

将本机搜索和热搜区分呈现，最近搜索可逐条移除。搜索历史按当前文件受保护地更新，不影响联网榜单。

- blocked_by: [doctor-history-preserve-01]
- is_cleanup: false
- touches_ui: true
- nav: `--nav discover`
- owned_paths:
  - `crates/appcycle-core/src/discover_hot.rs`
  - `src/views/discover_page.rs`
  - `src/views/discover_page/recent.rs`
  - `src/search_input.rs`（仅将发现页回车接入主动搜索）

## 验收边界

- 移除只针对指定的本地关键词，点击操作不会同时触发搜索。
- 自动刷新、切换来源和重新进入页面不会恢复刚移除的关键词。
- 落盘采用私有写入，异常时保留文件，重开不会把已移除词当作历史。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
