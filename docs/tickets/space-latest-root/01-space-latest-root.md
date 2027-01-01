# space-latest-root-01 · 空间透视只显示最后请求的目录

[规格](../../specs/space-latest-root.md)

切换目录后清除失效快照，合并连续请求并只发布最后目录的结果。旧目录操作完成时不覆盖用户后续导航。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `src/views/space_lens_view.rs`
  - `src/views/roadmap_state.rs`
  - `src/views/space_lens_view/batch_bookmarks.rs`
  - `src/views/space_lens_view/breakdown_ui.rs`

## 验收边界

- 扫描中与失败时无可用的旧报告。过期任务的成功或错误均不能占用新目录结果。
- 保持单个目录扫描在途，清理完成不会倒退导航或清除其他目录的选择。
- 请求序号随窗口状态保存，同一个目录离开后再次进入也必须丢弃先前的结果。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
