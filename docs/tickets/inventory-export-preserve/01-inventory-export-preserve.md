# inventory-export-preserve-01 · 同秒导出保留应用清单、启动项和运行报告

[规格](../../specs/inventory-export-preserve.md)

接入已有独占发布工具。每次导出返回实际成功路径，冲突时保留原文件及全部新报告。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav apps`
- owned_paths:
  - `crates/appcycle-core/src/scanner/report.rs`
  - `crates/appcycle-core/src/startup/audit.rs`
  - `crates/appcycle-core/src/fs_utils.rs`
  - `crates/appcycle-core/src/runtime/report.rs`

## 验收边界

- 三个入口在同名冲突时都不会截断现有报告。
- 所有新报告仅当前用户可读写，不覆盖同名链接指向的内容。
- 将建目录、拒绝链接与并发测试集中在公共文件工具中，保留启动项原有链接拒绝测试。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
