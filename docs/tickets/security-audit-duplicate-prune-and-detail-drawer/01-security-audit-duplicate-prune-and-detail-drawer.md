# Ticket: security-audit-duplicate-prune-and-detail-drawer-01

## 目标
实现 `docs/specs/security-audit-duplicate-prune-and-detail-drawer.md`：在 `Settings → 安全审计` 中提供应用内联安全取证抽屉（签名/公证/沙盒/敏感权限双语解读 + 一键复制摘要）及重复应用副本的推荐保留标记与安全去重闭环。

## 允许修改的文件（owned_paths）
- `crates/appcycle-core/src/security_audit.rs`（仅新增 `pub mod triage;`）
- `crates/appcycle-core/src/security_audit/triage.rs`（新建）
- `src/views/security_audit_view.rs`
- `src/views/security_audit_view/triage_ui.rs`（新建）

## 实施步骤
1. **Core 层实现 (`crates/appcycle-core/src/security_audit/triage.rs`)**
   - 在 `crates/appcycle-core/src/security_audit.rs` 顶部暴露 `pub mod triage;`。
   - 实现版本号自然段比较与 `pick_recommended_keep_app_id(&DuplicateAppGroup)`（高版本优先 → `/Applications/` 优先 → `app_id` 稳定序）。
   - 实现 `prune_duplicate_app_copy(&DuplicateAppCopy, use_trash: bool)`：严格校验 `.app` 扩展名、排除 `/System/` `/usr/` 与 `is_protected_path`，仅移除 `.app` 本体不碰用户数据。
   - 实现 `describe_entitlement_risk(&str, Locale)` 与 `format_single_app_audit_summary(&SecurityAuditItem, Locale)`。
   - 编写完整单元测试（含临时 `.app` 目录安全移除测试与受保护路径拒绝测试）。
2. **UI 子模块 (`src/views/security_audit_view/triage_ui.rs`)**
   - 维护模块内 `thread_local!` 状态：`expanded_app_id: Option<usize>`、`pending_prune_copy: Option<(usize, String)>`、`pruning_copy_path: Option<String>`。
   - 实现行内取证抽屉渲染 `render_audit_detail_drawer`（路径 + Finder 按钮、签名/Team ID/公证/沙盒/HR 徽标、敏感 Entitlements 双语解读列表、复制取证摘要按钮）。
   - 实现重复副本行尾的「推荐保留 / Keep」徽标与冗余副本两步确认「移入废纸篓 / Move to Trash」交互，并在异步移除完成后同步更新 `self.apps`、`roadmap.security_audit.report`、`reclaimed_total_bytes`、`volume_space` 与 `HistoryKind::Uninstall`。
   - 为状态切换逻辑补齐单元测试。
3. **视图最小接线 (`src/views/security_audit_view.rs`)**
   - 挂载 `#[path = "security_audit_view/triage_ui.rs"] mod triage_ui;`。
   - 在 `render_sa_item_row` 接入「详情 / Inspect」切换按钮与展开时的 `render_audit_detail_drawer`。
   - 在 `render_sa_duplicates_list` / `render_dup_copy_row` 传入推荐保留 `keep_app_id` 并接入去重按钮，保持 `security_audit_view.rs` 远低于 800 行。

## 验收与自检命令
- `./scripts/verify_guards.sh`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core security_audit::triage`
- `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle security_audit_view`
