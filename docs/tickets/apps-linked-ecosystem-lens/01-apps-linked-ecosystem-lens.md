# Ticket 01: 应用详情「关联后台生态」全景卡片（启动项 + 系统扩展 + BTM 直达治理）

- **ID**: `apps-linked-ecosystem-lens-01`
- **Spec**: `docs/specs/apps-linked-ecosystem-lens.md`
- **Owned Paths**:
  - `crates/appcycle-core/src/lib.rs`
  - `crates/appcycle-core/src/app_ecosystem.rs`
  - `src/views/app_detail_extra.rs`
  - `src/views/app_detail_extra/ecosystem.rs`

## 实施清单
1. **Core 关联匹配引擎 (`crates/appcycle-core/src/app_ecosystem.rs`)**：
   - 在 `crates/appcycle-core/src/lib.rs` 仅新增 1 行 `pub mod app_ecosystem;`。
   - 实现 `AppEcosystemSnapshot`、`collect_app_ecosystem` 与 `format_app_ecosystem_markdown`。
   - 做好防误匹配护栏（跳过系统通用前缀与 `< 4` 字符裸名模糊匹配）并编写完整单元测试。
2. **UI 全景卡片 (`src/views/app_detail_extra/ecosystem.rs` & `src/views/app_detail_extra.rs`)**：
   - 在 `src/views/app_detail_extra.rs` 仅声明 `mod ecosystem;` 并插入 `.child(self.render_app_ecosystem_card(app, cx))`。
   - 在 `src/views/app_detail_extra/ecosystem.rs` 实现折叠/展开卡片、统计徽标、按需加载扩展/BTM 触发、launchd 项就地启停异步闭环、跳转至 Startup/Extensions/BTM 对应页签，以及「复制生态清单」剪贴板动作。
   - 补充 UI 模块内辅助逻辑单元测试。

## 验收与自检命令
- `./scripts/verify_guards.sh`
- `cargo test --locked -p appcycle-core app_ecosystem`
- `cargo test --locked --bin appcycle ecosystem`
- `./scripts/check.sh`
