# doctor-storage-unknown-01 · 健康体检区分未读取磁盘和真实满盘

[规格](../../specs/doctor-storage-unknown.md)

统一体检的磁盘可用空间文本，读取失败时明确说明未知，实际满盘仍显示零并保留风险提示。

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

- 未知容量不拼接虚假百分比，无风险摘要不误报已成功检测磁盘。
- 真实零空间与正常结果仍可读，CLI、桌面和 Markdown 使用一致的判断。
- 单票静态核对代码与测试，涉及界面的任务每累计 10 项进行一次实机验收。交付与验收状态见[演化账本](../../evolution-ledger.md)。
