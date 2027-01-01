# scan-bundle-arch-01 · 首屏按实际程序头识别应用架构

[规格](../../specs/scan-bundle-arch.md)

快速与完整扫描共用包内主程序探测。无法识别时显示现有未知状态。

- blocked_by: []
- is_cleanup: false
- touches_ui: true
- nav: `--nav apps`
- owned_paths:
  - `crates/appcycle-core/src/scanner.rs`

## 验收边界

- 两个入口调用同一探测函数，缺少证据一律回退 Unknown。
- 首屏保留现有图标与残留扫描策略，架构标签和 Intel 数量延迟实机复验。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
