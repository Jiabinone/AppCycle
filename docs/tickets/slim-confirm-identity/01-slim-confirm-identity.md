# slim-confirm-identity-01 · 瘦身确认绑定当前预估和应用身份

[规格](../../specs/slim-confirm-identity.md)

仅在当前请求预估成功且存在可瘦身文件时允许确认。按应用路径与 Bundle ID 核对目标，旧请求或重用编号不影响新应用。

- blocked_by: []
- is_cleanup: true
- touches_ui: true
- nav: `--nav apps`
- owned_paths:
  - `src/views/reset_modal.rs`
  - `src/views/snapshot_prompt.rs`

## 验收边界

- 待估、估算失败、被拦截或无可处理文件时禁止确认，取消始终可用。
- 回写前验证请求身份和应用归属，静态复核中英文提示与事件入口。
- 仅静态核对代码与测试，交付状态见[演化账本](../../evolution-ledger.md)。
