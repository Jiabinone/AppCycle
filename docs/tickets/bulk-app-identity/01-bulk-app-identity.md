# bulk-app-identity-01 · 批量卸载绑定应用路径和标识

[规格](../../specs/bulk-app-identity.md)

用应用包路径和 Bundle ID 绑定多选、预览与执行结果。弹窗保存当时的计划和移除模式，执行前核对是否发生变化。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav apps`
- owned_paths:
  - `src/views/apps_page/bulk_ops.rs`
  - `src/views/apps_list.rs`
  - `crates/appcycle-core/src/batch_uninstall.rs`
  - `crates/appcycle-core/src/batch_uninstall_tests.rs`

## 验收边界

- 多选和复制清单按当前匹配对象生成。已确认计划变化即中止。
- 执行前核对应用包的实际 Bundle ID，等待退出后重新核对。测试用临时应用元数据，不触及已安装程序。
- 后台完成时基于应用身份重新解析编号，未命中的应用和更新继续保留。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
