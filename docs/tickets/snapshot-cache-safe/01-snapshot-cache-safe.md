# snapshot-cache-safe-01 · 保护桌面启动快照的读写

[规格](../../specs/snapshot-cache-safe.md)

读取缓存时只接受有界的普通文件，写入时用私有临时文件原子替换，异常缓存回退现有扫描流程。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav apps`
- owned_paths:
  - `crates/appcycle-core/src/cache.rs`

## 验收边界

- 异常缓存不参与首屏，写入不会跟随链接，并且读写上限相符。
- 缓存丢失或无法读取时保持既有无缓存启动行为。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
