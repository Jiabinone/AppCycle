# doctor-apfs-unavailable-01 · 体检明确标出快照列表未读取

[规格](../../specs/doctor-apfs-unavailable.md)

采集失败时记录不扣分的提示，并在体检卡片、终端与 Markdown 用未知状态替代虚假零项。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav settings`
- owned_paths:
  - `crates/appcycle-core/src/doctor.rs`
  - `src/cli_doctor.rs`
  - `src/i18n/cli.rs`
  - `src/views/doctor_view.rs`

## 验收边界

- 读取失败时人类可读输出不宣称 0 个，结构化报告有可识别的诊断项。
- 脚本退出码和已有扣分规则不变，真实空列表仍正确展示。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
