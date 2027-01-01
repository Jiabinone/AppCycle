# discover-cask-dedupe-01 · 装机队列按实际 Cask 去重

[规格](../../specs/discover-cask-dedupe.md)

以实际安装的 Cask 名称共享勾选和安装状态，同名 Formula 保持独立。预检仍按原始来源区分。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav discover`
- owned_paths:
  - `crates/appcycle-core/src/discover/queue.rs`
  - `src/views/discover_page.rs`
  - `src/views/discover_page/batch_queue.rs`
  - `src/views/discover_page/preview_drawer.rs`

## 验收边界

- 队列、进度与已安装状态按目标统一，单项和批量入口一致。
- 有效别名不串用预览，未验证的自定义源不能借同名进入队列。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
