# custom-source-identity-01 · 自定义源变更后拒绝按旧列表写入

[规格](../../specs/custom-source-identity.md)

用打开时的列表与来源状态约束变更，提交前在核心层复核。后台导入只更新发起它的列表，冲突时不覆盖当前表单。

- blocked_by: []
- is_cleanup: true
- touches_ui: true
- nav: `--nav discover`
- owned_paths:
  - `crates/appcycle-core/src/discover.rs`
  - `crates/appcycle-core/src/discover/source_store.rs`
  - `src/views/custom_source_modal.rs`
  - `src/views/custom_source_form.rs`

## 验收边界

- 只有来源存在性和列表内容仍匹配时才允许修改，异常或冲突不能写盘。
- 界面不会向新列表回填旧导入结果，保存冲突保留草稿，双语提示明确可执行的下一步。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
