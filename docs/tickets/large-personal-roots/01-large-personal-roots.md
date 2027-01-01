# large-personal-roots-01 · 手选个人文稿目录可安全只读扫描

[规格](../../specs/large-personal-roots.md)

允许显式扫描当前用户默认的个人目录，沿用原有子目录、敏感数据、链接与移除保护。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `crates/appcycle-core/src/large_files.rs`
  - `crates/appcycle-core/src/trash.rs`（仅提取既有系统目录判断，保护范围不变）

## 验收边界

- 手选默认个人目录能够复用只读扫描流程。
- 不会把扫描入口的局部例外用于移除、链接、图库或敏感根目录。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
