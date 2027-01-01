# home-path-boundary-01 · 主目录缩写和展开遵守路径边界

[规格](../../specs/home-path-boundary.md)

仅将实际主目录及其子路径缩写为 `~` 或 `~/…`。以 `~/` 开头的字面路径有重复分隔符时仍以主目录为起点。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `crates/appcycle-core/src/fs_utils.rs`

## 验收边界

- 文件名和路径首尾空白不丢失，主目录本身与普通子目录可往返。
- 同前缀兄弟仍为绝对路径，重复分隔符不改写成根目录路径。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
