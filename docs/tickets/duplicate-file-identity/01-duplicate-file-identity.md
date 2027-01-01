# duplicate-file-identity-01 · 重复文件比对跳过扫描后被替换的文件

[规格](../../specs/duplicate-file-identity.md)

对重复文件采样和逐块比较使用同一份文件身份，遇到文件替换、增长或缩短时排除该条目。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav cleanup`
- owned_paths:
  - `crates/appcycle-core/src/large_files.rs`
  - `crates/appcycle-core/src/large_files/duplicates.rs`
  - `crates/appcycle-core/src/large_files/duplicates/identity.rs`

## 验收边界

- 采样与完整比对都拒绝替换后的条目，持续增长的文件不会无限读取。
- 目录遍历时捕获初始文件身份，经过排序和截取后与条目一并传给重复检测，不写入序列化报告。
- 保留原有分组语义和接口，测试不需要用户目录。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
