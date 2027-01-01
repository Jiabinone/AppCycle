# linked-file-savings-01 · 重复文件清理排除仍被硬链接引用的文件

[规格](../../specs/linked-file-savings.md)

保留大文件清单中的所有路径，但将链接数大于一的文件排除在重复清理候选之外。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `crates/appcycle-core/src/large_files/duplicates.rs`

## 验收边界

- 任一多链接 inode 均不进入自动去重清单，原清单行保留。
- 单链接文件按原有排序、保留和统计规则处理。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
