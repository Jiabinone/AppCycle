# discover-trending-cache-01 · 发现页热搜离线可用且刷新不覆盖他人缓存

[规格](../../specs/discover-trending-cache.md)

限制本地榜单和下载响应的大小，按需复用热词。刷新失败时沿用有效旧榜，离线时只读本地。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav discover`
- owned_paths:
  - `crates/appcycle-core/src/discover_hot.rs`

## 验收边界

- 旧榜失效不影响最近搜索与内置推荐，离线不请求远端。
- 同一窗口反复渲染不重读整份文件，刷新不使用共享临时名。
- 下载异常、过大或并发冲突不破坏现有文件。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
