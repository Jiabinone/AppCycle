# cli-history-search-01 · 按应用名或操作详情查询历史

[规格](../../specs/cli-history-search.md)

为 appcycle history 增加 --search，按标题或详情做不区分大小写的字面匹配，先筛选再限量。

- blocked_by: []
- is_cleanup: false
- touches_ui: false
- nav: 无
- owned_paths:
  - `crates/appcycle-core/src/history/query.rs`
  - `src/cli_history.rs`
  - `src/i18n/cli_help.rs`

## 验收边界

- 重复、空白或缺值参数在读盘前报错。
- --kind、--reclaimed、--limit 与 --search 可组合，保持现有配置与安装分类边界。
- 两种语言的帮助均可查到用法。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
