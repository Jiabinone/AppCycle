# space-bookmark-store-01 · 空间透镜收藏增删保留其他窗口的新目录

[规格](../../specs/space-bookmark-store.md)

按路径更新磁盘最新收藏，只增删当前一项。损坏或无法检查的书签文件原样保留，并提供明确反馈。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `crates/appcycle-core/src/space_lens/batch_ops.rs`
  - `src/views/space_lens_view/batch_bookmarks.rs`
  - `crates/appcycle-core/src/space_lens/bookmarks.rs`
  - `crates/appcycle-core/src/space_lens.rs`

## 验收边界

- 加载异常不会用于新建空白收藏文件，保存失败不给成功提示。
- 不会删除其他目录，保留原有最多 8 项和路径规范化。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
